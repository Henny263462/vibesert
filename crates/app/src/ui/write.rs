use super::widgets::{card, icon, main_button, small_icon, tip};
use crate::hub::{hub, site};
use crate::theme::{Colors, colors};
use crate::work::fetch;
use gpui::{
    Context, Div, Entity, EventEmitter, FontWeight, PathPromptOptions, SharedString, Subscription, Task, Window, deferred, div, prelude::*, px,
};
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use std::path::PathBuf;
use std::time::Duration;
use vibesert_core::Trouble;
use vibesert_core::person::Person;
use vibesert_core::post::Draft;
use vibesert_lang::t;

pub enum Done {
    Sent(bool),
    Trouble(Trouble),
    Close,
}

pub struct Write {
    to: Entity<InputState>,
    cc: Entity<InputState>,
    bcc: Entity<InputState>,
    subject: Entity<InputState>,
    body: Entity<TextareaState>,
    copies: bool,
    files: Vec<PathBuf>,
    answers: Option<String>,
    first: String,
    people: Vec<Person>,
    seeking: Option<Task<()>>,
    sending: Option<Task<()>>,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Done> for Write {}

impl Write {
    pub fn new(draft: Draft, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut line = |text: &str| {
            let text = text.to_string();
            cx.new(|cx| InputState::new(window, cx).default_value(text))
        };
        let (to, cc, bcc, subject) = (line(&draft.to), line(&draft.cc), line(&draft.bcc), line(&draft.subject));
        let body = cx.new(|cx| TextareaState::new(window, cx).default_value(draft.body.clone()));
        let watch = vec![cx.subscribe(&to, |write, _, event: &InputEvent, cx| match event {
            InputEvent::Change => write.seek(cx),
            InputEvent::Blur => {
                write.seeking = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(Duration::from_millis(200)).await;
                    let _ = this.update(cx, |write, cx| {
                        write.people.clear();
                        cx.notify();
                    });
                }));
            }
            _ => {}
        })];
        if draft.to.is_empty() {
            to.update(cx, |to, cx| to.focus(window, cx));
        } else {
            body.update(cx, |body, cx| body.focus(window, cx));
        }
        Self {
            to,
            cc,
            bcc,
            subject,
            body,
            copies: !draft.cc.is_empty(),
            files: Vec::new(),
            answers: draft.answers,
            first: draft.body,
            people: Vec::new(),
            seeking: None,
            sending: None,
            _watch: watch,
        }
    }

    pub fn is_touched(&self, cx: &gpui::App) -> bool {
        let filled = self.answers.is_none() && [&self.to, &self.subject].iter().any(|state| !state.read(cx).value().trim().is_empty());
        filled || !self.files.is_empty() || self.body.read(cx).value().trim() != self.first.trim()
    }

    fn seek(&mut self, cx: &mut Context<Self>) {
        let text = self.to.read(cx).value().to_string();
        let last = text.rsplit([',', ';']).next().unwrap_or_default().trim().to_string();
        self.people.clear();
        cx.notify();
        let Some(site) = site(cx).filter(|_| last.chars().count() >= 2 && !last.contains('@')) else { return self.seeking = None };
        self.seeking = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(250)).await;
            let _ = this.update(cx, |write, cx| {
                write.seeking = Some(fetch(cx, move || site.people(&last), |write, result, _| write.people = result.unwrap_or_default()));
            });
        }));
    }

    fn choose(&mut self, person: &Person, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.to.read(cx).value().to_string();
        let start = text.rfind([',', ';']).map_or(String::new(), |at| format!("{} ", &text[..=at]));
        let one = vibesert_core::mail::Contact { name: person.name.clone(), mail: person.mail.clone() };
        self.people.clear();
        self.to.update(cx, |to, cx| {
            to.set_value(format!("{start}{}, ", one.whole()), window, cx);
            to.focus(window, cx);
        });
        self.seeking = None;
        cx.notify();
    }

    fn attach(&mut self, cx: &mut Context<Self>) {
        let asked = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some(t("Attach").into()) });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = asked.await else { return };
            let _ = this.update(cx, |write, cx| {
                write.files.extend(paths);
                cx.notify();
            });
        })
        .detach();
    }

    fn send(&mut self, cx: &mut Context<Self>) {
        let Some(site) = site(cx).filter(|_| self.sending.is_none()) else { return };
        let text = |state: &Entity<InputState>| state.read(cx).value().to_string();
        let draft = Draft {
            name: hub(cx).read(cx).name(),
            to: text(&self.to),
            cc: text(&self.cc),
            bcc: text(&self.bcc),
            subject: text(&self.subject),
            body: self.body.read(cx).value().to_string(),
            files: self.files.clone(),
            answers: self.answers.clone(),
        };
        self.sending = Some(fetch(
            cx,
            move || site.post(&draft),
            |write, result, cx| {
                write.sending = None;
                cx.emit(match result {
                    Ok(copied) => Done::Sent(copied),
                    Err(trouble) => Done::Trouble(trouble),
                });
            },
        ));
        cx.notify();
    }

    fn line(&self, label: &'static str, state: &Entity<InputState>, c: &Colors) -> Div {
        div()
            .h(px(42.))
            .flex()
            .flex_none()
            .items_center()
            .border_b_1()
            .border_color(c.line)
            .child(div().w(px(70.)).flex_none().text_size(px(13.)).text_color(c.low).child(label))
            .child(Input::new(state).appearance(false).bordered(false).focus_bordered(false))
    }

    fn found(&self, c: &Colors, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        if self.people.is_empty() {
            return None;
        }
        let rows: Vec<_> = self
            .people
            .iter()
            .enumerate()
            .map(|(index, person)| {
                let (hover, person) = (c.hover, person.clone());
                div()
                    .id(("person", index))
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .text_size(px(13.))
                    .child(div().font_weight(FontWeight::MEDIUM).child(person.name.clone()))
                    .child(div().text_size(px(12.)).text_color(c.low).child(person.mail.clone()))
                    .on_click(cx.listener(move |write, _, window, cx| write.choose(&person, window, cx)))
            })
            .collect();
        Some(deferred(card(c).absolute().top(px(92.)).left(px(92.)).w(px(360.)).p(px(5.)).occlude().children(rows)))
    }
}

impl Render for Write {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let busy = self.sending.is_some();
        let files: Vec<_> = self
            .files
            .iter()
            .enumerate()
            .map(|(index, path)| {
                let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                div()
                    .h(px(32.))
                    .pl(px(10.))
                    .pr(px(3.))
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(c.line)
                    .text_size(px(13.))
                    .child(icon("clip", 13., c.accent))
                    .child(name)
                    .child(small_icon(SharedString::from(format!("drop-{index}")), "x", &c).size(px(24.)).on_click(cx.listener(
                        move |write, _, _, cx| {
                            write.files.remove(index);
                            cx.notify();
                        },
                    )))
            })
            .collect();
        let head = div()
            .h(px(50.))
            .px(px(20.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .border_b_1()
            .border_color(c.line)
            .child(div().flex_1().font_weight(FontWeight::SEMIBOLD).child(if self.answers.is_some() { t("Reply") } else { t("New e-mail") }))
            .child(small_icon("attach", "clip", &c).tooltip(tip(t("Attach files"), "")).on_click(cx.listener(|write, _, _, cx| write.attach(cx))))
            .child(small_icon("discard", "trash", &c).tooltip(tip(t("Discard"), "")).on_click(cx.listener(|_, _, _, cx| cx.emit(Done::Close))))
            .child(
                main_button("send", if busy { t("Sending…") } else { t("Send") }, &c)
                    .h(px(34.))
                    .when(busy, |button| button.opacity(0.6))
                    .on_click(cx.listener(|write, _, _, cx| write.send(cx))),
            );
        let copies = super::widgets::link("copies", t("Cc and Bcc"), &c).on_click(cx.listener(|write, _, _, cx| {
            write.copies = true;
            cx.notify();
        }));
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .child(head)
            .child(
                div()
                    .px(px(20.))
                    .flex_none()
                    .child(self.line(t("To"), &self.to, &c).when(!self.copies, |line| line.child(copies)))
                    .when(self.copies, |lines| lines.child(self.line("Cc", &self.cc, &c)).child(self.line("Bcc", &self.bcc, &c)))
                    .child(self.line(t("Subject"), &self.subject, &c)),
            )
            .when(!files.is_empty(), |page| page.child(div().px(px(20.)).pt(px(10.)).flex().flex_none().flex_wrap().gap(px(8.)).children(files)))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .px(px(10.))
                    .py(px(10.))
                    .child(Textarea::new(&self.body).appearance(false).bordered(false).h(gpui::relative(1.))),
            )
            .children(self.found(&c, cx))
    }
}
