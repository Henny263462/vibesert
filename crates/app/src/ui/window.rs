use super::calendar::Calendar;
use super::covers::{Menu, Question};
use super::desk::Desk;
use super::draft::discard;
use super::files::Files;
use super::login::Login;
use super::mail::Post;
use super::news::Newspaper;
use super::start::Start;
use super::tasks::Tasks;
use super::{Place, Said};
use crate::hub::{Turn, hub};
use crate::renew::renew;
use crate::shelf::shelf;
use crate::theme::{self, FONT, colors};
use gpui::{AnyElement, App, Context, Entity, FocusHandle, KeyDownEvent, SharedString, Subscription, Task, Window, div, prelude::*, px};
use gpui_component::input::InputState;
use std::time::Duration;
use vibesert_lang::t;

pub struct Pages {
    pub start: Entity<Start>,
    pub tasks: Entity<Tasks>,
    pub post: Entity<Post>,
    pub files: Entity<Files>,
    pub calendar: Entity<Calendar>,
    pub news: Entity<Newspaper>,
    _watch: Vec<Subscription>,
}

pub struct Main {
    pub(super) focus: FocusHandle,
    pub(super) place: Place,
    pub(super) back: Vec<Place>,
    pub(super) pages: Option<Pages>,
    pub(crate) login: Entity<Login>,
    pub(super) search: Entity<InputState>,
    pub(super) menu: Option<Menu>,
    pub(super) question: Option<Question>,
    pub(super) desk: Option<Desk>,
    pub(super) bell: bool,
    pub(super) toast: Option<(SharedString, bool, Task<()>)>,
    _watch: Vec<Subscription>,
}

impl Main {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let login = cx.new(|cx| Login::new(window, cx));
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(t("Search modules")));
        let watch = vec![
            cx.observe(&shelf(cx), |_, _, cx| cx.notify()),
            cx.observe(&hub(cx), |_, _, cx| cx.notify()),
            cx.observe(&search, |_, _, cx| cx.notify()),
            cx.subscribe(&renew(cx), |_, _, _: &crate::renew::Ready, cx| cx.notify()),
            cx.subscribe_in(&hub(cx), window, |main, _, turn, window, cx| main.turned(turn, window, cx)),
            cx.observe_window_appearance(window, |_, window, cx| theme::apply(window, cx)),
        ];
        let focus = cx.focus_handle();
        let mut main = Self {
            focus,
            place: Place::Start,
            back: Vec::new(),
            pages: None,
            login,
            search,
            menu: None,
            question: None,
            desk: None,
            bell: false,
            toast: None,
            _watch: watch,
        };
        match hub(cx).read(cx).site.is_some() {
            true => main.turned(&Turn::In, window, cx),
            false => main.login.update(cx, |login, cx| login.focus(window, cx)),
        }
        main
    }

    fn turned(&mut self, turn: &Turn, window: &mut Window, cx: &mut Context<Self>) {
        (self.menu, self.question, self.bell, self.place) = (None, None, false, Place::Start);
        self.back.clear();
        match turn {
            Turn::In => {
                let pages = Pages {
                    start: cx.new(Start::new),
                    tasks: cx.new(Tasks::new),
                    post: cx.new(|cx| Post::new(window, cx)),
                    files: cx.new(|cx| Files::new(window, cx)),
                    calendar: cx.new(Calendar::new),
                    news: cx.new(Newspaper::new),
                    _watch: Vec::new(),
                };
                let watch = vec![
                    cx.subscribe_in(&pages.start, window, Self::said),
                    cx.subscribe_in(&pages.tasks, window, Self::said),
                    cx.subscribe_in(&pages.post, window, Self::said),
                    cx.subscribe_in(&pages.files, window, Self::said),
                    cx.subscribe_in(&pages.calendar, window, Self::said),
                    cx.subscribe_in(&pages.news, window, Self::said),
                ];
                self.pages = Some(Pages { _watch: watch, ..pages });
                window.focus(&self.focus, cx);
            }
            Turn::Out(note) => {
                self.pages = None;
                self.shut_desk(cx);
                self.login.update(cx, |login, cx| login.again(note.clone(), window, cx));
            }
        }
        cx.notify();
    }

    fn said<V>(&mut self, _: &Entity<V>, said: &Said, window: &mut Window, cx: &mut Context<Self>) {
        match said {
            Said::Note(text) => self.say(text.clone(), false, cx),
            Said::Bad(text) => self.say(text.clone(), true, cx),
            Said::Go(place, path) => self.go(*place, path.as_deref(), window, cx),
            Said::Web(path) => self.web(path, cx),
            Said::Menu(menu) => {
                let rows = menu.rows.iter().map(|row| super::covers::Row { title: row.title.clone(), act: row.act.clone(), ..*row }).collect();
                self.menu = Some(Menu { at: menu.at, rows });
            }
            Said::Ask(ask) => {
                self.question = Some(Question { title: ask.title.clone(), text: ask.text.clone(), yes: ask.yes.clone(), act: ask.act.clone() });
            }
        }
        cx.notify();
    }

    pub fn web(&mut self, path: &str, cx: &mut Context<Self>) {
        let Some(site) = crate::hub::site(cx) else { return };
        let address =
            if path.contains("://") || path.starts_with("mailto:") { path.to_string() } else { site.url(path).map(String::from).unwrap_or_default() };
        if ["https://", "http://", "mailto:"].iter().any(|kind| address.starts_with(kind)) {
            cx.open_url(&address);
        }
    }

    pub fn go(&mut self, place: Place, path: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        if self.place != place {
            self.back.push(self.place);
        }
        (self.place, self.bell, self.menu) = (place, false, None);
        if let Some(pages) = &self.pages {
            match place {
                Place::Start => {}
                Place::Tasks => pages.tasks.update(cx, |tasks, cx| tasks.show(path, cx)),
                Place::Mail => pages.post.update(cx, |post, cx| post.show(path.and_then(|uid| uid.parse().ok()), cx)),
                Place::Files => pages.files.update(cx, |files, cx| files.show(cx)),
                Place::Calendar => pages.calendar.update(cx, |calendar, cx| calendar.show(cx)),
                Place::News => pages.news.update(cx, |news, cx| news.show(path, cx)),
            }
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub fn say(&mut self, text: impl Into<SharedString>, bad: bool, cx: &mut Context<Self>) {
        let fade = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(if bad { 8 } else { 4 })).await;
            let _ = this.update(cx, |main: &mut Self, cx| {
                main.toast = None;
                cx.notify();
            });
        });
        self.toast = Some((text.into(), bad, fade));
        cx.notify();
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        hub(cx).update(cx, |hub, cx| hub.refresh(cx));
        if let Some(pages) = &self.pages {
            match self.place {
                Place::Start | Place::News => {}
                Place::Tasks => pages.tasks.update(cx, |tasks, cx| tasks.refresh(cx)),
                Place::Mail => pages.post.update(cx, |post, cx| post.refresh(cx)),
                Place::Files => pages.files.update(cx, |files, cx| files.refresh(cx)),
                Place::Calendar => pages.calendar.update(cx, |calendar, cx| calendar.refresh(cx)),
            }
        }
    }

    pub(super) fn step_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(place) = self.back.pop() {
            self.go(place, None, window, cx);
            self.back.pop();
        }
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (key, held) = (event.keystroke.key.as_str(), event.keystroke.modifiers);
        let places = [Place::Start, Place::Mail, Place::Tasks, Place::Calendar, Place::Files, Place::News];
        match key {
            "enter" if self.question.is_some() => self.agree(window, cx),
            "escape" if self.menu.is_some() || self.question.is_some() || self.bell => {
                (self.menu, self.question, self.bell) = (None, None, false);
            }
            _ if self.question.is_some() || self.pages.is_none() => return,
            "f5" => self.refresh(cx),
            "r" if held.control => self.refresh(cx),
            "b" if held.control => shelf(cx).update(cx, |shelf, cx| shelf.set(cx, |saved| saved.side ^= true)),
            "," if held.control => self.settings(0, window, cx),
            "n" if held.control => self.write(window, cx),
            "left" if held.alt => self.step_back(window, cx),
            digit if held.control && !held.alt => match digit.parse::<usize>().ok().and_then(|digit| places.get(digit.checked_sub(1)?)) {
                Some(place) => self.go(*place, None, window, cx),
                None => return,
            },
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn is_writing(&self, cx: &App) -> bool {
        self.pages.as_ref().is_some_and(|pages| pages.post.read(cx).is_writing(cx))
    }

    pub fn may_close(&mut self, cx: &mut Context<Self>) -> bool {
        let writes = self.is_writing(cx);
        if writes {
            let weak = cx.weak_entity();
            self.question = Some(discard(move |window, cx| {
                let _ = weak.update(cx, |main, cx| main.shut_desk(cx));
                window.remove_window();
            }));
            cx.notify();
        } else {
            self.shut_desk(cx);
        }
        !writes
    }

    pub(super) fn write(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Place::Mail, None, window, cx);
        if let Some(pages) = &self.pages {
            pages.post.update(cx, |post, cx| post.compose(Default::default(), window, cx));
        }
    }
}

impl Render for Main {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let saved = &shelf(cx).read(cx).saved;
        let (side, wide) = (saved.side && self.pages.is_some(), saved.side_width);
        let body: AnyElement = match &self.pages {
            None => div().flex_1().min_h_0().child(self.login.clone()).into_any_element(),
            Some(pages) => {
                let content = match self.place {
                    Place::Start => pages.start.clone().into_any_element(),
                    Place::Tasks => pages.tasks.clone().into_any_element(),
                    Place::Mail => pages.post.clone().into_any_element(),
                    Place::Files => pages.files.clone().into_any_element(),
                    Place::Calendar => pages.calendar.clone().into_any_element(),
                    Place::News => pages.news.clone().into_any_element(),
                };
                let middle = div().flex_1().min_w_0().h_full().overflow_hidden().bg(c.panel).rounded(px(10.)).border_1().border_color(c.line);
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .pb(px(8.))
                    .pr(px(8.))
                    .when(!side, |body| body.pl(px(8.)))
                    .when(side, |body| body.child(div().w(px(wide)).h_full().flex_none().child(self.side(&c, cx))).child(self.grip(cx)))
                    .child(middle.child(content))
                    .into_any_element()
            }
        };
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(c.bg)
            .text_color(c.text)
            .font_family(FONT)
            .text_size(px(14.))
            .line_height(px(20.))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .child(self.header(window, cx))
            .child(body)
            .children(self.covers(&c, cx))
    }
}
