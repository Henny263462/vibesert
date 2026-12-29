use super::bar::control;
use super::widgets::{heading, icon, quiet_button};
use super::window::Main;
use crate::hub::{hub, shown_host};
use crate::renew::{VERSION, renew};
use crate::shelf::shelf;
use crate::theme::{Colors, FONT, colors};
use gpui::{Context, Div, FocusHandle, FontWeight, SharedString, Subscription, WeakEntity, Window, WindowControlArea, div, prelude::*, px};
use vibesert_core::modules::Module;
use vibesert_lang::t;

const PARTS: &[(&str, &str)] = &[("gear", "General"), ("list", "Modules"), ("person", "Account"), ("sync", "Updates"), ("info", "About Vibesert")];
pub const MODULES: usize = 1;
pub const UPDATES: usize = 3;

pub struct Settings {
    pub(super) part: usize,
    pub(super) focus: FocusHandle,
    pub(super) main: WeakEntity<Main>,
    _watch: [Subscription; 3],
}

impl Settings {
    pub fn new(part: usize, main: WeakEntity<Main>, cx: &mut Context<Self>) -> Self {
        let watch = [
            cx.observe(&hub(cx), |_, _, cx| cx.notify()),
            cx.observe(&shelf(cx), |_, _, cx| cx.notify()),
            cx.observe(&renew(cx), |_, _, cx| cx.notify()),
        ];
        Self { part, main, focus: cx.focus_handle(), _watch: watch }
    }

    pub(super) fn line(&self, title: impl Into<SharedString>, note: impl Into<SharedString>, c: &Colors, control: impl IntoElement) -> Div {
        let (title, note) = (title.into(), note.into());
        div()
            .py(px(13.))
            .flex()
            .items_center()
            .gap(px(20.))
            .border_b_1()
            .border_color(c.line)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().font_weight(FontWeight::MEDIUM).child(title))
                    .when(!note.is_empty(), |text| text.child(div().text_size(px(12.5)).line_height(px(18.)).text_color(c.low).child(note))),
            )
            .child(control)
    }

    fn text(&self, lines: &[&str], c: &Colors) -> Div {
        div()
            .pt(px(6.))
            .flex()
            .flex_col()
            .gap(px(11.))
            .text_size(px(13.5))
            .line_height(px(21.))
            .text_color(c.mid)
            .children(lines.iter().map(|line| div().child(line.to_string())))
    }

    fn modules(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let hidden = shelf(cx).read(cx).saved.hidden.clone();
        let all: Vec<Module> = hub(cx).read(cx).home.data.as_ref().map(|home| home.modules.clone()).unwrap_or_default();
        let rows = all.into_iter().enumerate().map(|(index, module)| {
            let own = super::Place::of(&module.path).is_some();
            let key = if own { module.key().trim_end_matches('s').replace("new", "news") } else { module.path.clone() };
            let on = !hidden.contains(&key);
            let note = if own { t("Shown in Vibesert") } else { t("Opens in your browser") };
            let switch =
                div().w(px(38.)).h(px(22.)).p(px(3.)).flex().rounded_full().bg(if on { c.main } else { c.low }).when(on, |bar| bar.justify_end());
            let switch = switch.child(div().size(px(16.)).rounded_full().bg(gpui::white())).id(("module", index)).cursor_pointer();
            let switch = switch.on_click(cx.listener(move |_, _, _, cx| {
                let key = key.clone();
                shelf(cx).update(cx, |shelf, cx| {
                    shelf.set(cx, |saved| if on { saved.hidden.push(key) } else { saved.hidden.retain(|path| *path != key) });
                });
            }));
            self.line(module.title, note, c, switch)
        });
        let rows: Vec<_> = rows.collect();
        div().child(self.text(&[t("These modules appear in the sidebar. Your school decides which ones there are.")], c).pb(px(6.))).children(rows)
    }

    fn account(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let state = hub(cx).read(cx);
        let Some(site) = state.site.clone() else { return self.text(&[t("You are not signed in.")], c) };
        let out = quiet_button("out", t("Sign out"), c).on_click(cx.listener(|_, _, _, cx| hub(cx).update(cx, |hub, cx| hub.sign_out(cx))));
        div()
            .child(self.line(state.name(), site.address(), c, out))
            .child(self.line(t("Server"), "", c, div().text_color(c.mid).child(shown_host(site.host()))))
            .child(self.text(&[t("Signing out also deletes the saved password from this computer.")], c).pt(px(14.)))
    }

    fn part(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        match self.part {
            0 => self.general(c, cx),
            MODULES => self.modules(c, cx),
            2 => self.account(c, cx),
            UPDATES => self.updates(c, cx),
            _ => self.text(
                &[
                    &format!("Vibesert {VERSION}"),
                    t("Free software under the AGPL 3.0, written entirely in Rust."),
                    t("Vibesert is not made by IServ GmbH. It talks to your school's server and asks GitHub for new versions. You can turn that off under Updates."),
                    t("Font: Inter (SIL Open Font License). Icons: Lucide (ISC)."),
                ],
                c,
            ),
        }
    }
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let hover = c.hover;
        let parts: Vec<_> = PARTS
            .iter()
            .enumerate()
            .map(|(index, (name, label))| {
                let on = index == self.part;
                div()
                    .id(("part", index))
                    .h(px(34.))
                    .px(px(11.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .text_size(px(13.5))
                    .text_color(if on { c.text } else { c.mid })
                    .when(on, |row| row.bg(c.hover))
                    .hover(move |style| style.bg(hover))
                    .child(icon(name, 16., if on { c.accent } else { c.low }))
                    .child(t(label))
                    .on_click(cx.listener(move |settings, _, _, cx| {
                        settings.part = index;
                        cx.notify();
                    }))
            })
            .collect();
        div()
            .size_full()
            .flex()
            .bg(c.bg)
            .text_color(c.text)
            .font_family(FONT)
            .text_size(px(14.))
            .line_height(px(20.))
            .track_focus(&self.focus)
            .child(
                div()
                    .w(px(205.))
                    .h_full()
                    .flex_none()
                    .p(px(12.))
                    .child(
                        div()
                            .h(px(38.))
                            .px(px(11.))
                            .flex()
                            .items_center()
                            .window_control_area(WindowControlArea::Drag)
                            .child(heading(t("Settings"), &c)),
                    )
                    .children(parts),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .bg(c.panel)
                    .border_l_1()
                    .border_color(c.line)
                    .child(
                        div()
                            .h(px(46.))
                            .flex()
                            .flex_none()
                            .child(
                                div()
                                    .flex_1()
                                    .pl(px(26.))
                                    .flex()
                                    .items_center()
                                    .window_control_area(WindowControlArea::Drag)
                                    .text_size(px(16.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(t(PARTS[self.part].1)),
                            )
                            .child(control("min", WindowControlArea::Min, &c))
                            .child(control("x", WindowControlArea::Close, &c)),
                    )
                    .child(div().id(("body", self.part)).flex_1().min_h_0().px(px(26.)).pb(px(20.)).overflow_y_scroll().child(self.part(&c, cx))),
            )
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn parts_are_translated() {
        assert!(super::PARTS.iter().all(|(_, name)| vibesert_lang::known(name)));
    }
}
