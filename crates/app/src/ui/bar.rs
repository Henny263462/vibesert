use super::widgets::{count, icon, logo, small_icon, tip};
use super::window::Main;
use super::{Place, widgets::card};
use crate::days::whole;
use crate::hub::hub;
use crate::saved::Look;
use crate::shelf::shelf;
use crate::theme::{self, Colors, colors};
use gpui::{Context, Div, FontWeight, Stateful, Window, WindowControlArea, div, prelude::*, px};
use vibesert_core::notes::Note;
use vibesert_lang::t;

struct Bar;

impl Render for Bar {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

pub fn control(name: &'static str, area: WindowControlArea, c: &Colors) -> Stateful<Div> {
    let closes = matches!(area, WindowControlArea::Close);
    let hover = if closes { gpui::rgb(0xc42b1c) } else { c.hover };
    div()
        .id(name)
        .w(px(46.))
        .h_full()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .window_control_area(area)
        .hover(move |style| style.bg(hover))
        .child(icon(name, 15., c.mid))
}

impl Main {
    pub(super) fn header(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let c = colors(cx);
        let inside = self.pages.is_some();
        let state = hub(cx).read(cx);
        let (busy, fresh) = (state.is_busy(), state.notes.data.as_ref().map_or(0, Vec::len) as i64);
        let left = [
            small_icon("side", "side", &c)
                .tooltip(tip(t("Show or hide the sidebar"), t("Ctrl B")))
                .on_click(cx.listener(|_, _, _, cx| shelf(cx).update(cx, |shelf, cx| shelf.set(cx, |saved| saved.side ^= true)))),
            small_icon("back", "back", &c)
                .when(self.back.is_empty(), |button| button.opacity(0.4))
                .tooltip(tip(t("Back"), t("Alt Left")))
                .on_click(cx.listener(|main, _, window, cx| main.step_back(window, cx))),
        ];
        let right = [
            small_icon("sync", "sync", &c)
                .when(busy, |button| button.opacity(0.4))
                .tooltip(tip(if busy { t("Updating…") } else { t("Refresh") }, "F5"))
                .on_click(cx.listener(|main, _, _, cx| main.refresh(cx))),
            small_icon("bell", "bell", &c)
                .relative()
                .when(fresh > 0, |bell| bell.child(div().absolute().top(px(-2.)).right(px(-3.)).child(count(fresh, &c).h(px(16.)).min_w(px(16.)))))
                .tooltip(tip(t("Notifications"), ""))
                .on_click(cx.listener(|main, _, _, cx| {
                    main.bell ^= true;
                    cx.notify();
                })),
        ];
        div()
            .h(px(46.))
            .flex_none()
            .flex()
            .items_center()
            .child(div().pl(px(16.)).pr(px(10.)).h_full().flex().items_center().window_control_area(WindowControlArea::Drag).child(logo(20., cx)))
            .when(inside, |bar| bar.children(left))
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .min_w(px(40.))
                    .pl(px(8.))
                    .flex()
                    .items_center()
                    .window_control_area(WindowControlArea::Drag)
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(if inside { self.place.name() } else { "Vibesert" }),
            )
            .children(self.update_chip(&c, cx))
            .when(inside, |bar| bar.child(div().pr(px(2.)).flex().flex_none().children(right)))
            .child(small_icon("look", if c.dark { "moon" } else { "sun" }, &c).tooltip(tip(t("Switch between light and dark"), "")).on_click(
                cx.listener(|_, _, window, cx| {
                    let look = if colors(cx).dark { Look::Light } else { Look::Dark };
                    shelf(cx).update(cx, |shelf, cx| shelf.set(cx, |saved| saved.look = look));
                    theme::apply(window, cx);
                }),
            ))
            .child(
                small_icon("settings", "gear", &c)
                    .mr(px(6.))
                    .tooltip(tip(t("Settings"), t("Ctrl ,")))
                    .on_click(cx.listener(|main, _, window, cx| main.settings(0, window, cx))),
            )
            .child(control("min", WindowControlArea::Min, &c))
            .child(control(if window.is_maximized() { "restore" } else { "max" }, WindowControlArea::Max, &c))
            .child(control("x", WindowControlArea::Close, &c))
    }

    pub(super) fn grip(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        struct Pull;
        let line = colors(cx).main;
        div()
            .id("grip")
            .w(px(8.))
            .h_full()
            .flex_none()
            .flex()
            .justify_center()
            .cursor_col_resize()
            .group("grip")
            .child(div().w(px(2.)).h_full().rounded_full().group_hover("grip", move |style| style.bg(line)))
            .on_drag(Pull, |_, _, _, cx| cx.new(|_| Bar))
            .on_drag_move(cx.listener(|_, event: &gpui::DragMoveEvent<Pull>, _, cx| {
                let wide = event.event.position.x.as_f32().clamp(180., 400.);
                shelf(cx).update(cx, |shelf, cx| shelf.set(cx, |saved| saved.side_width = wide));
            }))
    }

    pub(super) fn draw_notes(&self, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let state = hub(cx).read(cx);
        let (notes, trouble) = (state.notes.data.clone().unwrap_or_default(), state.notes.trouble.as_ref().map(ToString::to_string));
        let quiet = notes.is_empty();
        let rows: Vec<_> = notes.into_iter().enumerate().map(|(index, note)| self.note_row(index, note, c, cx)).collect();
        card(c)
            .id("notes")
            .occlude()
            .absolute()
            .top(px(44.))
            .right(px(150.))
            .w(px(370.))
            .max_h(px(520.))
            .overflow_y_scroll()
            .p(px(6.))
            .child(
                div()
                    .h(px(36.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .child(div().flex_1().font_weight(FontWeight::SEMIBOLD).child(t("Notifications")))
                    .when(!quiet, |head| {
                        head.child(
                            super::widgets::link("read-all", t("Mark all as read"), c)
                                .on_click(cx.listener(|main, _, _, cx| main.read_note(None, cx))),
                        )
                    }),
            )
            .when(quiet, |list| {
                let text = trouble.unwrap_or_else(|| t("Nothing new.").into());
                list.child(div().px(px(10.)).pb(px(10.)).text_size(px(13.)).text_color(c.low).child(text))
            })
            .children(rows)
            .on_mouse_down_out(cx.listener(|main, _, _, cx| {
                main.bell = false;
                cx.notify();
            }))
    }

    fn note_row(&self, index: usize, note: Note, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let hover = c.hover;
        let sign = note.path.as_deref().map_or("bell", |path| super::side::sign(path));
        div()
            .id(("note", index))
            .p(px(10.))
            .flex()
            .gap(px(11.))
            .rounded(px(8.))
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .child(icon(sign, 16., c.accent).mt(px(2.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(13.))
                    .child(div().font_weight(FontWeight::MEDIUM).child(note.title.clone()))
                    .when(!note.text.is_empty(), |text| text.child(div().text_color(c.mid).child(note.text.clone())))
                    .children(note.when.map(|when| div().text_size(px(12.)).text_color(c.low).child(whole(when)))),
            )
            .on_click(cx.listener(move |main, _, window, cx| {
                main.bell = false;
                main.read_note(Some(note.id.clone()), cx);
                if let Some(path) = &note.path {
                    main.follow(path, window, cx);
                }
            }))
    }

    fn read_note(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        let state = hub(cx);
        state.update(cx, |hub, cx| {
            let Some(site) = hub.site.clone() else { return };
            if let Some(notes) = &mut hub.notes.data {
                notes.retain(|note| id.as_ref().is_some_and(|id| note.id != *id));
            }
            crate::work::fetch(cx, move || site.note_read(id.as_deref()), |hub, _, cx| hub.look_notes(cx)).detach();
            cx.notify();
        });
    }

    pub(super) fn follow(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        match path {
            _ if path.starts_with("/iserv/exercise/show/") => self.go(Place::Tasks, Some(path), window, cx),
            _ if path.starts_with("/iserv/news/show/") => self.go(Place::News, Some(path), window, cx),
            _ => match Place::of(path) {
                Some(place) => self.go(place, None, window, cx),
                None => self.web(path, cx),
            },
        }
    }
}
