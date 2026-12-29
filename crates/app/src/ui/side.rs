use super::Place;
use super::covers::{Menu, Row};
use super::widgets::{count, heading, icon, person, small_icon, tip};
use super::window::Main;
use crate::hub::{hub, shown_host};
use crate::shelf::shelf;
use crate::theme::Colors;
use gpui::{ClickEvent, Context, Div, FontWeight, MouseButton, MouseDownEvent, Stateful, div, prelude::*, px};
use gpui_component::input::Input;
use vibesert_core::modules::Module;
use vibesert_lang::t;

const PLACES: &[(Place, &str, &str, &str)] = &[
    (Place::Start, "", "Start", "home"),
    (Place::Mail, "mail", "E-mail", "mail"),
    (Place::Tasks, "exercise", "Tasks", "task"),
    (Place::Calendar, "calendar", "Calendar", "calendar"),
    (Place::Files, "file", "Files", "folder"),
    (Place::News, "news", "News", "page"),
];

const SIGNS: &[(&str, &str)] = &[
    ("messenger", "chat"),
    ("forum", "quote"),
    ("addressbook", "person"),
    ("timetable", "table"),
    ("dieschulapp", "table"),
    ("plan", "table"),
    ("video", "present"),
    ("office", "edit"),
    ("print", "print"),
    ("infodisplay", "present"),
    ("coursechoice", "checks"),
    ("course", "checks"),
    ("bibox", "book"),
    ("media", "book"),
    ("help", "help"),
    ("poll", "checks"),
    ("room", "school"),
    ("exercise", "task"),
    ("mail", "mail"),
    ("calendar", "calendar"),
    ("file", "folder"),
    ("news", "page"),
];

fn key(path: &str) -> String {
    Module { title: String::new(), path: path.into() }.key().to_lowercase()
}

pub fn sign(path: &str) -> &'static str {
    let key = key(path);
    SIGNS.iter().find(|(part, _)| key.contains(part)).map_or("globe", |(_, sign)| sign)
}

impl Place {
    pub fn of(path: &str) -> Option<Self> {
        let key = key(path);
        let same = |own: &str| !own.is_empty() && (key == own || key == format!("{own}s"));
        PLACES.iter().find(|(_, own, _, _)| same(own)).map(|(place, ..)| *place)
    }

    pub fn name(self) -> &'static str {
        PLACES.iter().find(|(place, ..)| *place == self).map_or("", |(_, _, name, _)| t(name))
    }
}

impl Main {
    fn side_row(&self, id: String, sign: &str, title: String, on: bool, badge: i64, c: &Colors) -> Stateful<Div> {
        let hover = c.hover;
        div()
            .id(gpui::SharedString::from(id))
            .group("row")
            .h(px(32.))
            .px(px(9.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .rounded(px(8.))
            .cursor_pointer()
            .text_size(px(13.5))
            .text_color(if on { c.text } else { c.mid })
            .when(on, |row| row.bg(c.hover).font_weight(FontWeight::MEDIUM))
            .hover(move |style| style.bg(hover))
            .child(icon(sign, 16., if on { c.accent } else { c.low }))
            .child(div().flex_1().min_w_0().truncate().child(title))
            .when(badge > 0, |row| row.child(count(badge, c)))
    }

    pub(super) fn side(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let state = hub(cx).read(cx);
        let hidden = shelf(cx).read(cx).saved.hidden.clone();
        let modules = state.home.data.as_ref().map(|home| home.modules.clone()).unwrap_or_default();
        let (name, host) = (state.name(), state.site.as_ref().map(|site| shown_host(site.host())).unwrap_or_default());
        let badges: Vec<i64> = PLACES.iter().map(|(_, key, _, _)| state.badge(key)).collect();
        let seek = self.search.read(cx).value().trim().to_lowercase();
        let fits = |title: &str| seek.is_empty() || title.to_lowercase().contains(&seek);
        let there = |place: Place| modules.is_empty() || modules.iter().any(|module| Place::of(&module.path) == Some(place));
        let own: Vec<_> = PLACES
            .iter()
            .zip(badges)
            .filter(|((place, key, name, _), _)| (*place == Place::Start || there(*place)) && !hidden.iter().any(|path| path == key) && fits(t(name)))
            .map(|((place, key, name, sign), badge)| {
                let place = *place;
                self.side_row(format!("place-{key}"), sign, t(name).into(), self.place == place, badge, c)
                    .on_click(cx.listener(move |main, _, window, cx| main.go(place, None, window, cx)))
                    .when(place != Place::Start, |row| {
                        row.on_mouse_down(MouseButton::Right, cx.listener(move |main, event: &MouseDownEvent, _, cx| main.hide_menu(key, event, cx)))
                    })
            })
            .collect();
        let others: Vec<_> = modules
            .iter()
            .filter(|module| Place::of(&module.path).is_none() && (!hidden.contains(&module.path) || !seek.is_empty()) && fits(&module.title))
            .map(|module| {
                let (path, right) = (module.path.clone(), module.path.clone());
                self.side_row(format!("web-{path}"), sign(&path), module.title.clone(), false, hub(cx).read(cx).badge(module.key()), c)
                    .child(div().opacity(0.).group_hover("row", |style| style.opacity(1.)).child(icon("arrow", 13., c.low)))
                    .tooltip(tip(t("Opens in your browser"), ""))
                    .on_click(cx.listener(move |main, _: &ClickEvent, _, cx| main.web(&path, cx)))
                    .on_mouse_down(MouseButton::Right, cx.listener(move |main, event: &MouseDownEvent, _, cx| main.hide_menu(&right, event, cx)))
            })
            .collect();
        let nothing = own.is_empty() && others.is_empty();
        let field = div()
            .h(px(32.))
            .mb(px(8.))
            .pl(px(9.))
            .pr(px(3.))
            .flex()
            .flex_none()
            .items_center()
            .rounded(px(8.))
            .border_1()
            .border_color(c.line)
            .bg(c.panel)
            .text_size(px(13.))
            .child(icon("search", 14., c.low))
            .child(Input::new(&self.search).appearance(false).bordered(false).focus_bordered(false))
            .when(!seek.is_empty(), |field| {
                field.child(small_icon("search-x", "x", c).size(px(24.)).on_click(cx.listener(|main, _, window, cx| {
                    main.search.update(cx, |search, cx| search.set_value("", window, cx));
                })))
            });
        let hover = c.hover;
        let foot = div()
            .id("me")
            .h(px(44.))
            .mt(px(6.))
            .px(px(8.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .rounded(px(9.))
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .child(person(&name, 28., c))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(13.))
                    .line_height(px(17.))
                    .child(div().truncate().font_weight(FontWeight::MEDIUM).child(name))
                    .child(div().truncate().text_size(px(11.5)).text_color(c.low).child(host)),
            )
            .on_click(cx.listener(|main, event: &ClickEvent, _, cx| main.me_menu(event.position(), cx)));
        let list = div()
            .id("modules")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(1.))
            .overflow_y_scroll()
            .children(own)
            .when(!others.is_empty(), |list| list.child(div().px(px(9.)).pt(px(14.)).pb(px(4.)).child(heading(t("In your browser"), c))))
            .children(others)
            .when(nothing, |list| list.child(div().px(px(9.)).text_size(px(13.)).text_color(c.low).child(t("Nothing found."))));
        div().size_full().flex().flex_col().pl(px(8.)).child(field).child(list).child(foot)
    }

    fn hide_menu(&mut self, path: &str, event: &MouseDownEvent, cx: &mut Context<Self>) {
        let path = path.to_string();
        let hide = Row::new("x", t("Hide from the sidebar"), move |_, cx| {
            shelf(cx).update(cx, |shelf, cx| shelf.set(cx, |saved| saved.hidden.push(path.clone())));
        });
        let main = cx.weak_entity();
        let all = Row::new("gear", t("Choose modules"), move |window, cx| {
            let _ = main.update(cx, |main, cx| main.settings(super::settings::MODULES, window, cx));
        });
        self.menu = Some(Menu { at: event.position, rows: vec![hide, all] });
        cx.notify();
    }

    fn me_menu(&mut self, at: gpui::Point<gpui::Pixels>, cx: &mut Context<Self>) {
        let (web, settings) = (cx.weak_entity(), cx.weak_entity());
        let rows = vec![
            Row::new("person", t("My profile on IServ"), move |_, cx| {
                let _ = web.update(cx, |main, cx| main.web("/iserv/account/my", cx));
            }),
            Row::new("gear", t("Settings"), move |window, cx| {
                let _ = settings.update(cx, |main, cx| main.settings(0, window, cx));
            }),
            Row::new("lock", t("Sign out"), |_, cx| hub(cx).update(cx, |hub, cx| hub.sign_out(cx))).bad(),
        ];
        self.menu = Some(Menu { at, rows });
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_which_modules_it_shows_itself() {
        assert!(PLACES.iter().all(|(_, _, name, _)| vibesert_lang::known(name)));
        assert_eq!(Place::of("/iserv/mail"), Some(Place::Mail));
        assert_eq!(Place::of("/iserv/files/"), Some(Place::Files));
        assert_eq!(Place::of("/iserv/exercise?x=1"), Some(Place::Tasks));
        assert_eq!(Place::of("/iserv/messenger"), None);
        assert_eq!((sign("/iserv/videoconference"), sign("/iserv/unknown")), ("present", "globe"));
    }
}
