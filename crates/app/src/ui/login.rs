use super::widgets::{card, field, icon, link, logo, main_button};
use crate::hub::hub;
use crate::saved::session;
use crate::shelf::shelf;
use crate::theme::{Colors, colors};
use crate::work::fetch;
use gpui::{AnyWindowHandle, Context, Div, Entity, FontWeight, SharedString, Subscription, Task, Window, div, prelude::*, px};
use gpui_component::input::{InputEvent, InputState};
use vibesert_core::login::{Step, Wait, sign_in};
use vibesert_core::{Result, Trouble, address};
use vibesert_lang::t;

pub struct Login {
    server: Entity<InputState>,
    user: Entity<InputState>,
    password: Entity<InputState>,
    code: Entity<InputState>,
    wait: Option<Box<Wait>>,
    asks: bool,
    trouble: Option<SharedString>,
    note: Option<SharedString>,
    busy: Option<Task<()>>,
    _watch: Vec<Subscription>,
}

fn clear(state: Entity<InputState>, window: AnyWindowHandle, cx: &mut Context<Login>) {
    cx.defer(move |cx| {
        let _ = window.update(cx, |_, window, cx| {
            state.update(cx, |state, cx| {
                state.set_value("", window, cx);
                state.focus(window, cx);
            })
        });
    });
}

impl Login {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (server, user) = {
            let saved = &shelf(cx).read(cx).saved;
            (saved.server.clone(), saved.user.clone())
        };
        let server = cx.new(|cx| InputState::new(window, cx).placeholder(t("my-school.de")).default_value(server));
        let user = cx.new(|cx| InputState::new(window, cx).placeholder(t("first.last")).default_value(user));
        let password = cx.new(|cx| InputState::new(window, cx).masked(true));
        let code = cx.new(|cx| InputState::new(window, cx).placeholder("123456"));
        let watch = [&server, &user, &password, &code].map(|state| {
            cx.subscribe_in(state, window, |login, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => login.enter(window, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            })
        });
        Self { server, user, password, code, wait: None, asks: false, trouble: None, note: None, busy: None, _watch: watch.into() }
    }

    #[cfg(feature = "drive")]
    pub fn fill(&self, server: String, user: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.server.update(cx, |state, cx| state.set_value(server, window, cx));
        self.user.update(cx, |state, cx| state.set_value(user, window, cx));
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        let all = [&self.server, &self.user, &self.password];
        let first = if self.asks { &self.code } else { all.into_iter().find(|state| state.read(cx).value().is_empty()).unwrap_or(&self.password) };
        first.update(cx, |state, cx| state.focus(window, cx));
    }

    pub fn again(&mut self, note: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        (self.wait, self.asks, self.trouble, self.busy, self.note) = (None, false, None, None, note.map(Into::into));
        for state in [&self.password, &self.code] {
            state.update(cx, |state, cx| state.set_value("", window, cx));
        }
        self.focus(window, cx);
        cx.notify();
    }

    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        let text = |state: &Entity<InputState>| state.read(cx).value().trim().to_string();
        let (server, user, code) = (text(&self.server), text(&self.user), text(&self.code));
        let password = self.password.read(cx).value().to_string();
        let work: Box<dyn FnOnce() -> Result<Step> + Send> = if self.asks {
            let Some(wait) = self.wait.take().filter(|_| !code.is_empty()) else { return self.again(None, window, cx) };
            Box::new(move || wait.answer(&code))
        } else {
            if let Some(state) = [&self.server, &self.user, &self.password].into_iter().find(|state| state.read(cx).value().trim().is_empty()) {
                return state.update(cx, |state, cx| state.focus(window, cx));
            }
            let base = match address::clean(&server) {
                Ok(base) => base,
                Err(trouble) => {
                    self.trouble = Some(trouble.to_string().into());
                    return cx.notify();
                }
            };
            shelf(cx).update(cx, |shelf, cx| shelf.set(cx, |saved| (saved.server, saved.user) = (server, user.clone())));
            Box::new(move || sign_in(base, &user, &password))
        };
        self.trouble = None;
        let window = window.window_handle();
        self.busy = Some(fetch(cx, work, move |login, result, cx| {
            login.busy = None;
            match result {
                Ok(Step::Done(site)) => {
                    login.asks = false;
                    let stay = shelf(cx).read(cx).saved.stay;
                    hub(cx).update(cx, |hub, cx| {
                        hub.enter(site, cx);
                        if stay {
                            hub.keep();
                        } else {
                            let _ = std::fs::remove_file(session());
                        }
                    });
                }
                Ok(Step::Code(wait)) => {
                    login.trouble = wait.note.clone().map(Into::into);
                    (login.wait, login.asks) = (Some(wait), true);
                    clear(login.code.clone(), window, cx);
                }
                Err(trouble) => {
                    (login.trouble, login.asks) = (Some(trouble.to_string().into()), false);
                    if !matches!(trouble, Trouble::Offline(_)) {
                        clear(login.password.clone(), window, cx);
                    }
                }
            }
        }));
        cx.notify();
    }

    fn line(label: &'static str, state: &Entity<InputState>, c: &Colors) -> Div {
        div().flex().flex_col().gap(px(5.)).child(div().text_size(px(13.)).font_weight(FontWeight::MEDIUM).child(label)).child(field(state, c))
    }

    fn stay(&self, c: &Colors, cx: &mut Context<Self>) -> impl IntoElement {
        let on = shelf(cx).read(cx).saved.stay;
        let square = div().size(px(18.)).flex().flex_none().items_center().justify_center().rounded(px(5.)).border_1();
        div()
            .id("stay")
            .flex()
            .items_center()
            .gap(px(9.))
            .cursor_pointer()
            .text_size(px(13.))
            .child(if on { square.border_color(c.main).bg(c.main).child(icon("check", 13., c.on_main)) } else { square.border_color(c.low) })
            .child(t("Stay signed in"))
            .on_click(cx.listener(|_, _, _, cx| {
                shelf(cx).update(cx, |shelf, cx| shelf.set(cx, |saved| saved.stay ^= true));
                cx.notify();
            }))
    }
}

impl Render for Login {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let busy = self.busy.is_some();
        let label = match (busy, self.asks) {
            (true, _) => t("One moment…"),
            (_, true) => t("Continue"),
            _ => t("Sign in"),
        };
        let button = main_button("enter", label, &c)
            .w_full()
            .mt(px(4.))
            .when(busy, |button| button.opacity(0.6))
            .on_click(cx.listener(|login, _, window, cx| login.enter(window, cx)));
        let head = if self.asks { t("Confirm it is you") } else { t("Sign in to IServ") };
        let below =
            if self.asks { t("Enter the code from your authenticator app.") } else { t("Use the same user name and password as on the website.") };
        let fields = if self.asks {
            div().child(Self::line(t("Code"), &self.code, &c))
        } else {
            let lines = [(t("School address"), &self.server), (t("User name"), &self.user), (t("Password"), &self.password)];
            div().flex().flex_col().gap(px(13.)).children(lines.map(|(label, state)| Self::line(label, state, &c))).child(self.stay(&c, cx))
        };
        let hint = |text: SharedString, sign: &str, color: gpui::Rgba| {
            div()
                .flex()
                .gap(px(8.))
                .text_size(px(13.))
                .text_color(color)
                .child(icon(sign, 15., color).mt(px(2.)))
                .child(div().flex_1().min_w_0().child(text))
        };
        let form = card(&c)
            .w(px(390.))
            .p(px(28.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(4.))
                    .child(logo(52., cx).mb(px(8.)))
                    .child(div().text_size(px(20.)).line_height(px(28.)).font_weight(FontWeight::BOLD).child(head))
                    .child(div().text_center().text_size(px(13.)).text_color(c.mid).child(below)),
            )
            .children(self.note.clone().filter(|_| self.trouble.is_none()).map(|note| hint(note, "info", c.mid)))
            .child(fields)
            .children(self.trouble.clone().map(|trouble| hint(trouble, "warn", c.danger)))
            .child(button)
            .when(self.asks && !busy, |form| {
                form.child(
                    div()
                        .flex()
                        .justify_center()
                        .child(link("again", t("Back"), &c).on_click(cx.listener(|login, _, window, cx| login.again(None, window, cx)))),
                )
            });
        let safe = t("Your password only goes to your school's server. If you stay signed in, Windows keeps it encrypted on this computer.");
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(16.))
            .pb(px(46.))
            .child(form)
            .child(div().max_w(px(380.)).text_center().text_size(px(12.)).line_height(px(17.)).text_color(c.low).child(safe))
    }
}
