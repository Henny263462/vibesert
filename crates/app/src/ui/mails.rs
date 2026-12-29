use super::covers::{Menu, Row};
use super::mail::{Post, folder_name, folder_sign};
use super::tasks::file_row;
use super::widgets::{count, empty, icon, person, quiet_button, small_icon, tip};
use super::{Said, Speaks, rich};
use crate::days::{stamp, whole};
use crate::hub::hub;
use crate::theme::Colors;
use gpui::{ClickEvent, Context, Div, FontWeight, MouseButton, MouseDownEvent, SharedString, Stateful, div, point, prelude::*, px};
use vibesert_core::mail::{Contact, Letter};
use vibesert_core::post::Role;
use vibesert_lang::{t, tf};

fn names(list: &[Contact]) -> String {
    list.iter().map(Contact::shown).collect::<Vec<_>>().join(", ")
}

fn subject(letter: &Letter) -> String {
    if letter.subject.is_empty() { t("(no subject)").into() } else { letter.subject.clone() }
}

impl Post {
    fn role(&self) -> Role {
        self.all_folders().iter().find(|folder| folder.path == self.folder).map_or(Role::Other, |folder| folder.role)
    }

    fn row(&self, letter: &Letter, sent: bool, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let (hover, uid, on) = (c.hover, letter.uid, self.uid == Some(letter.uid));
        let who = names(if sent { &letter.to } else { &letter.from });
        let strong = if letter.read { FontWeight::NORMAL } else { FontWeight::SEMIBOLD };
        div()
            .id(("letter", uid as usize))
            .group("letter")
            .relative()
            .px(px(11.))
            .py(px(9.))
            .flex()
            .gap(px(11.))
            .rounded(px(9.))
            .cursor_pointer()
            .when(on, |row| row.bg(c.soft))
            .hover(move |style| if on { style } else { style.bg(hover) })
            .child(person(&who, 34., c))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .child(div().flex_1().min_w_0().truncate().font_weight(strong).child(who))
                            .children(letter.when.map(|when| div().flex_none().text_size(px(12.)).text_color(c.low).child(stamp(when)))),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(13.))
                            .child(div().flex_1().min_w_0().truncate().text_color(if letter.read { c.mid } else { c.text }).child(subject(letter)))
                            .when(letter.files > 0, |line| line.child(icon("clip", 13., c.low)))
                            .when(letter.star, |line| line.child(icon("starred", 13., gpui::rgb(0xe0a01a))))
                            .when(!letter.read, |line| line.child(div().size(px(8.)).flex_none().rounded_full().bg(c.main))),
                    ),
            )
            .on_click(cx.listener(move |post, _, _, cx| post.open(uid, cx)))
            .on_mouse_down(MouseButton::Right, cx.listener(move |post, event: &MouseDownEvent, _, cx| post.letter_menu(uid, event.position, cx)))
    }

    fn folder_menu(&self, event: &ClickEvent, cx: &mut Context<Self>) {
        let row = |folder: vibesert_core::post::Folder| {
            let (weak, path) = (cx.weak_entity(), folder.path.clone());
            let title = if folder.unread > 0 { format!("{} ({})", folder_name(&folder), folder.unread) } else { folder_name(&folder) };
            Row::new(folder_sign(folder.role), title, move |_, cx| {
                let _ = weak.update(cx, |post, cx| post.pick(path.clone(), cx));
            })
            .on(folder.path == self.folder)
        };
        let rows = self.all_folders().into_iter().map(row).collect();
        cx.emit(Said::Menu(Menu { at: event.position() + point(px(0.), px(18.)), rows }));
    }

    pub(super) fn letters(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let folders = self.all_folders();
        let name = folders.iter().find(|folder| folder.path == self.folder).map_or(self.folder.clone(), folder_name);
        let unread = if self.folder == "INBOX" { hub(cx).read(cx).badge("mail") } else { 0 };
        let sent = [Role::Sent, Role::Drafts].contains(&self.role());
        let letters = self.list.data.clone().unwrap_or_default();
        let quiet = match (&self.list.trouble, &self.list.data) {
            (Some(trouble), None) => trouble.to_string(),
            (_, None) => t("Loading…").into(),
            _ => t("This folder is empty.").into(),
        };
        let rows: Vec<_> = letters.items.iter().map(|letter| self.row(letter, sent, c, cx)).collect();
        let rest = (letters.total > letters.items.len() as i64 && !rows.is_empty()).then(|| {
            let label = if self.more.is_some() { t("Loading…") } else { t("Show older e-mails") };
            quiet_button("more", label, c).mx(px(8.)).my(px(8.)).on_click(cx.listener(|post, _, _, cx| post.look_more(cx)))
        });
        let hover = c.hover;
        let head = div()
            .p(px(12.))
            .pb(px(8.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .id("folder")
                    .h(px(34.))
                    .px(px(8.))
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .child(div().min_w_0().truncate().text_size(px(20.)).line_height(px(27.)).font_weight(FontWeight::BOLD).child(name))
                    .child(icon("down", 16., c.low))
                    .on_click(cx.listener(|post, event, _, cx| post.folder_menu(event, cx))),
            )
            .when(unread > 0, |head| head.child(count(unread, c)))
            .child(div().flex_1())
            .child(
                super::widgets::main_button("compose", t("Write"), c)
                    .h(px(34.))
                    .px(px(13.))
                    .tooltip(tip(t("Write an e-mail"), t("Ctrl N")))
                    .on_click(cx.listener(|post, _, window, cx| post.compose(Default::default(), window, cx))),
            );
        div().w(px(350.)).h_full().flex_none().flex().flex_col().border_r_1().border_color(c.line).child(head).child(
            div()
                .id(SharedString::from(format!("letters-{}", self.folder)))
                .flex_1()
                .min_h_0()
                .px(px(8.))
                .pb(px(8.))
                .flex()
                .flex_col()
                .overflow_y_scroll()
                .when(rows.is_empty(), |list| list.child(div().p(px(10.)).text_size(px(13.)).text_color(c.low).child(quiet)))
                .children(rows)
                .children(rest),
        )
    }

    pub(super) fn reader(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let Some(uid) = self.uid else { return empty("mail", t("Choose an e-mail to read it."), c) };
        let Some(opened) = &self.opened.data else {
            return empty("mail", self.opened.trouble.as_ref().map_or_else(|| t("Loading…").to_string(), ToString::to_string), c);
        };
        let letter = &opened.letter;
        let (from, page) = (letter.from.first().cloned().unwrap_or_default(), cx.weak_entity());
        let star = self.list.data.iter().flat_map(|list| &list.items).any(|letter| letter.uid == uid && letter.star);
        let open = move |link: &str, cx: &mut gpui::App| {
            let _ = page.update(cx, |_, cx| cx.emit(Said::Web(link.to_string())));
        };
        let files: Vec<_> = opened
            .files
            .iter()
            .enumerate()
            .map(|(index, file)| {
                let file = file.clone();
                file_row(index, &file, c).on_click(cx.listener(move |_, _, _, cx| {
                    let path = file.path.clone();
                    Self::download(cx, &file.name, move |site, to| site.download(&path, to)).detach();
                }))
            })
            .collect();
        let trash = self.all_folders().into_iter().find(|folder| folder.role == Role::Trash && folder.path != self.folder);
        let bar = div()
            .h(px(50.))
            .px(px(20.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .border_b_1()
            .border_color(c.line)
            .child(
                quiet_button("answer", t("Reply"), c)
                    .h(px(32.))
                    .px(px(12.))
                    .mr(px(4.))
                    .on_click(cx.listener(|post, _, window, cx| post.answer(false, window, cx))),
            )
            .when(letter.to.len() + letter.cc.len() > 1, |bar| {
                let all = quiet_button("answer-all", t("Reply to all"), c).h(px(32.)).px(px(12.));
                bar.child(all.on_click(cx.listener(|post, _, window, cx| post.answer(true, window, cx))))
            })
            .child(div().flex_1())
            .child(
                small_icon("star", if star { "starred" } else { "star" }, c)
                    .tooltip(tip(if star { t("Remove star") } else { t("Add star") }, ""))
                    .on_click(cx.listener(move |post, _, _, cx| post.star(uid, cx))),
            )
            .children(trash.map(|trash| {
                small_icon("bin", "trash", c)
                    .tooltip(tip(t("Move to trash"), ""))
                    .on_click(cx.listener(move |post, _, _, cx| post.put_into(uid, trash.clone(), cx)))
            }))
            .child(small_icon("letter-more", "more", c).tooltip(tip(t("More"), "")).on_click(cx.listener(move |post, event: &ClickEvent, _, cx| {
                post.letter_menu(uid, event.position(), cx);
            })));
        let head = div()
            .flex()
            .gap(px(13.))
            .child(person(from.shown(), 40., c))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_x(px(8.))
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(from.shown().to_string()))
                            .when(!from.name.is_empty(), |line| line.child(div().text_size(px(13.)).text_color(c.low).child(from.mail.clone()))),
                    )
                    .child(div().text_size(px(13.)).text_color(c.mid).child(tf("To: {}", &[&names(&letter.to)])))
                    .when(!letter.cc.is_empty(), |head| {
                        head.child(div().text_size(px(13.)).text_color(c.mid).child(tf("Cc: {}", &[&names(&letter.cc)])))
                    }),
            )
            .children(letter.when.map(|when| div().flex_none().text_size(px(13.)).text_color(c.low).child(whole(when))));
        let body = div()
            .max_w(px(800.))
            .p(px(28.))
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(div().text_size(px(22.)).line_height(px(30.)).font_weight(FontWeight::BOLD).child(subject(letter)))
            .child(head)
            .when(!files.is_empty(), |page| page.child(div().flex().flex_wrap().gap(px(8.)).children(files)))
            .child(rich::text("letter", &opened.body, c, open));
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(bar)
            .child(div().id(("letter-body", uid as usize)).flex_1().min_h_0().overflow_y_scroll().child(body))
    }
}
