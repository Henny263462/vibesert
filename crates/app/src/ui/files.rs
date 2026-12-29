use super::covers::{Menu, Question, Row};
use super::widgets::{empty, icon, link, main_button, quiet_button, small_icon};
use super::{Said, Speaks};
use crate::days::near;
use crate::hub::site;
use crate::theme::{Colors, colors};
use crate::work::{Load, fetch};
use gpui::{App, Context, Div, Entity, EventEmitter, ExternalPaths, FontWeight, MouseButton, MouseDownEvent, PathPromptOptions, SharedString};
use gpui::{Stateful, Subscription, Window, div, prelude::*, px};
use gpui_component::input::{Input, InputEvent, InputState};
use std::path::PathBuf;
use std::rc::Rc;
use vibesert_core::files::Item;
use vibesert_core::{Result, Site};
use vibesert_lang::{code, many, t, tf};

pub struct Files {
    path: Vec<(String, String)>,
    items: Load<Vec<Item>>,
    name: Entity<InputState>,
    naming: bool,
    working: Option<gpui::Task<()>>,
    _watch: Subscription,
}

impl EventEmitter<Said> for Files {}

pub fn size(bytes: u64) -> String {
    let (value, unit) = match bytes {
        0..1_000 => return format!("{bytes} B"),
        1_000..1_000_000 => (bytes as f64 / 1e3, "KB"),
        1_000_000..1_000_000_000 => (bytes as f64 / 1e6, "MB"),
        _ => (bytes as f64 / 1e9, "GB"),
    };
    let text = if value < 10. { format!("{value:.1} {unit}") } else { format!("{value:.0} {unit}") };
    if code() == "de" { text.replace('.', ",") } else { text }
}

fn sign(item: &Item) -> &'static str {
    let end = item.name.rsplit('.').next().unwrap_or_default().to_lowercase();
    match end.as_str() {
        _ if item.folder => "folder",
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" => "image",
        "ppt" | "pptx" | "odp" => "present",
        "xls" | "xlsx" | "ods" | "csv" => "table",
        _ => "file",
    }
}

impl Files {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder(t("Name of the folder")));
        let watch = cx.subscribe(&name, |files, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                files.make(cx);
            }
        });
        Self { path: Vec::new(), items: Load::default(), name, naming: false, working: None, _watch: watch }
    }

    pub fn show(&mut self, cx: &mut Context<Self>) {
        if self.items.data.is_none() {
            self.refresh(cx);
        }
    }

    fn here(&self, home: &str) -> String {
        self.path.last().map_or(home.to_string(), |(_, path)| path.clone())
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let Some(site) = Self::working(cx) else { return };
        let path = self.here(site.files_home());
        self.items.task = Some(fetch(cx, move || site.folder(&path), |files, result, _| files.items.end(result)));
        cx.notify();
    }

    fn enter(&mut self, depth: usize, into: Option<&Item>, cx: &mut Context<Self>) {
        self.path.truncate(depth);
        self.path.extend(into.map(|item| (item.name.clone(), item.path.clone())));
        (self.items, self.naming) = (Load::default(), false);
        self.refresh(cx);
    }

    fn run(&mut self, note: Option<String>, work: impl FnOnce(&Site, &str) -> Result<()> + Send + 'static, cx: &mut Context<Self>) {
        let Some(site) = Self::working(cx) else { return };
        let path = self.here(site.files_home());
        self.working = Some(fetch(
            cx,
            move || work(&site, &path),
            |files, result, cx| {
                files.working = None;
                match result {
                    Ok(()) => note.into_iter().for_each(|note| Self::note(cx, note)),
                    Err(trouble) => Self::bad(cx, &trouble),
                }
                files.refresh(cx);
            },
        ));
        cx.notify();
    }

    fn make(&mut self, cx: &mut Context<Self>) {
        let name = self.name.read(cx).value().trim().to_string();
        self.naming = false;
        if !name.is_empty() {
            self.run(None, move |site, path| site.make_folder(path, &name), cx);
        }
        cx.notify();
    }

    fn put(&mut self, files: Vec<PathBuf>, cx: &mut Context<Self>) {
        let files: Vec<_> = files.into_iter().filter(|path| path.is_file()).collect();
        if files.is_empty() || self.path.is_empty() {
            return Self::note(cx, t("Open a folder first, then add files to it."));
        }
        let note = many(files.len(), "1 file uploaded.", "{} files uploaded.");
        self.run(Some(note), move |site, path| files.iter().try_for_each(|file| site.put(path, file)), cx);
    }

    fn ask_files(&mut self, cx: &mut Context<Self>) {
        let asked = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some(t("Upload").into()) });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = asked.await else { return };
            let _ = this.update(cx, |files, cx| files.put(paths, cx));
        })
        .detach();
    }

    fn item_menu(&mut self, item: Item, event: &MouseDownEvent, cx: &mut Context<Self>) {
        let (weak, get) = (cx.weak_entity(), item.clone());
        let mut rows = Vec::new();
        if !item.folder {
            let weak = weak.clone();
            rows.push(Row::new("download", t("Download"), move |_, cx| {
                let _ = weak.update(cx, |_, cx| Self::get(&get, cx));
            }));
        }
        if !self.path.is_empty() {
            let delete = move |_: &mut Window, cx: &mut App| {
                let item = item.clone();
                let _ = weak.update(cx, |_, cx| Self::ask_delete(item, cx));
            };
            rows.push(Row::new("trash", t("Delete"), delete).bad());
        }
        if !rows.is_empty() {
            cx.emit(Said::Menu(Menu { at: event.position, rows }));
        }
    }

    fn ask_delete(item: Item, cx: &mut Context<Self>) {
        let weak = cx.weak_entity();
        let title = tf("Delete “{}”?", &[&item.name]);
        let text = if item.folder { t("The folder and everything in it will be deleted on IServ.") } else { t("The file will be deleted on IServ.") };
        let act = Rc::new(move |_: &mut Window, cx: &mut App| {
            let item = item.clone();
            let _ = weak.update(cx, |files, cx| files.run(None, move |site, _| site.delete(&item), cx));
        });
        cx.emit(Said::Ask(Question { title, text: text.into(), yes: t("Delete").into(), act }));
    }

    fn get(item: &Item, cx: &mut Context<Self>) {
        let path = item.path.clone();
        Self::note(cx, tf("Loading “{}”…", &[&item.name]));
        Self::download(cx, &item.name, move |site, to| site.fetch(&path, to)).detach();
    }

    fn row(&self, item: &Item, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let (hover, open, right) = (c.hover, item.clone(), item.clone());
        let cell = |wide: f32, text: String| div().w(px(wide)).flex_none().text_size(px(13.)).text_color(c.low).child(text);
        div()
            .id(SharedString::from(item.path.clone()))
            .h(px(42.))
            .px(px(12.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .rounded(px(8.))
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .child(icon(sign(item), 18., if item.folder { c.accent } else { c.low }))
            .child(div().flex_1().min_w_0().truncate().child(item.name.clone()))
            .child(cell(110., item.changed.map(|day| near(day.date())).unwrap_or_default()))
            .child(cell(70., if item.folder { String::new() } else { size(item.size) }))
            .on_click(cx.listener(
                move |files, _, _, cx| {
                    if open.folder { files.enter(files.path.len(), Some(&open), cx) } else { Self::get(&open, cx) }
                },
            ))
            .on_mouse_down(MouseButton::Right, cx.listener(move |files, event, _, cx| files.item_menu(right.clone(), event, cx)))
    }
}

impl Render for Files {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let mut crumbs =
            vec![div().child(link("root", t("Files"), &c).text_size(px(20.)).on_click(cx.listener(|files, _, _, cx| files.enter(0, None, cx))))];
        for (index, (name, _)) in self.path.iter().enumerate() {
            let last = index + 1 == self.path.len();
            let step = link(("crumb", index), name.clone(), &c).text_size(px(20.)).when(last, |step| step.text_color(c.text));
            let step = step.on_click(cx.listener(move |files, _, _, cx| files.enter(index + 1, None, cx)));
            crumbs.push(div().flex().items_center().gap(px(6.)).child(icon("right", 16., c.low)).child(step));
        }
        let items = self.items.data.clone().unwrap_or_default();
        let inside = !self.path.is_empty() && site(cx).is_some();
        let rows: Vec<_> = items.iter().map(|item| self.row(item, &c, cx)).collect();
        let list = match (&self.items.trouble, &self.items.data) {
            (Some(trouble), None) => empty("folder", trouble.to_string(), &c),
            (_, None) => empty("folder", t("Loading…"), &c),
            _ if rows.is_empty() => empty("folder", t("This folder is empty. Drop files here to upload them."), &c),
            _ => div().flex().flex_col().children(rows),
        };
        let busy = self.working.is_some();
        let head = div()
            .px(px(24.))
            .py(px(16.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .child(div().flex_1().min_w_0().flex().flex_wrap().items_center().gap(px(6.)).font_weight(FontWeight::BOLD).children(crumbs))
            .when(inside, |head| {
                let folder = quiet_button("folder", t("New folder"), &c).h(px(34.)).on_click(cx.listener(|files, _, window, cx| {
                    files.naming = true;
                    files.name.update(cx, |name, cx| {
                        name.set_value("", window, cx);
                        name.focus(window, cx);
                    });
                    cx.notify();
                }));
                let upload = main_button("upload", if busy { t("Working…") } else { t("Upload") }, &c).h(px(34.));
                head.child(folder).child(upload.on_click(cx.listener(|files, _, _, cx| files.ask_files(cx))))
            });
        let naming = self.naming.then(|| {
            div()
                .mx(px(24.))
                .mb(px(8.))
                .h(px(42.))
                .px(px(12.))
                .flex()
                .flex_none()
                .items_center()
                .rounded(px(8.))
                .border_1()
                .border_color(c.main)
                .child(icon("folder", 18., c.accent))
                .child(Input::new(&self.name).appearance(false).bordered(false).focus_bordered(false))
                .child(small_icon("make", "check", &c).on_click(cx.listener(|files, _, _, cx| files.make(cx))))
                .child(small_icon("unmake", "x", &c).on_click(cx.listener(|files, _, _, cx| {
                    files.naming = false;
                    cx.notify();
                })))
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .on_drop(cx.listener(|files, paths: &ExternalPaths, _, cx| files.put(paths.paths().to_vec(), cx)))
            .child(head)
            .children(naming)
            .child(div().id("items").flex_1().min_h_0().px(px(12.)).pb(px(12.)).overflow_y_scroll().child(list))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn writes_sizes() {
        assert_eq!([812, 91_200, 3_204_551].map(super::size), ["812 B", "91 KB", "3.2 MB"]);
    }
}
