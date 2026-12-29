use super::widgets::{chip, choice, choices, empty, heading, icon, quiet_button, title};
use super::{Said, Speaks, rich};
use crate::days::{away, near, whole};
use crate::hub::hub;
use crate::theme::{Colors, colors};
use crate::work::{Load, fetch};
use gpui::{Context, Div, EventEmitter, FontWeight, SharedString, Stateful, Subscription, Window, div, prelude::*, px};
use vibesert_core::day::now;
use vibesert_core::tasks::{Attached, Sheet, Task};
use vibesert_lang::{t, tf};

pub struct Tasks {
    past: Load<Vec<Task>>,
    is_past: bool,
    path: Option<String>,
    sheet: Load<Sheet>,
    _watch: Subscription,
}

impl EventEmitter<Said> for Tasks {}

pub fn due_label(task: &Task, c: &Colors) -> Option<Div> {
    let due = task.due?;
    let (late, soon) = (due < now(), away(due.date()) <= 1);
    let color = if (late || soon) && !task.done && !task.past { c.danger } else { c.low };
    Some(div().flex_none().text_size(px(12.5)).text_color(color).child(near(due.date())))
}

pub fn file_row(index: usize, file: &Attached, c: &Colors) -> Stateful<Div> {
    let hover = c.hover;
    div()
        .id(("file", index))
        .h(px(40.))
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(9.))
        .border_1()
        .border_color(c.line)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .child(icon("clip", 15., c.accent))
        .child(div().max_w(px(280.)).min_w_0().truncate().text_size(px(13.5)).child(file.name.clone()))
        .child(icon("download", 14., c.low))
}

impl Tasks {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let watch = cx.observe(&hub(cx), |_, _, cx| cx.notify());
        Self { past: Load::default(), is_past: false, path: None, sheet: Load::default(), _watch: watch }
    }

    pub fn show(&mut self, path: Option<&str>, cx: &mut Context<Self>) {
        if let Some(path) = path {
            self.open(path.to_string(), cx);
        }
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.is_past {
            self.look_past(cx);
        }
        if let Some(path) = self.path.clone() {
            self.open(path, cx);
        }
    }

    fn look_past(&mut self, cx: &mut Context<Self>) {
        let Some(site) = Self::working(cx) else { return };
        self.past.task = Some(fetch(cx, move || site.tasks(true), |tasks, result, _| tasks.past.end(result)));
    }

    fn open(&mut self, path: String, cx: &mut Context<Self>) {
        let Some(site) = Self::working(cx) else { return };
        if self.path.as_ref() != Some(&path) {
            self.sheet = Load::default();
        }
        self.path = Some(path.clone());
        self.sheet.task = Some(fetch(cx, move || site.task(&path), |tasks, result, _| tasks.sheet.end(result)));
        cx.notify();
    }

    fn row(&self, task: &Task, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let (hover, path, on) = (c.hover, task.path.clone(), self.path.as_ref() == Some(&task.path));
        let sign = if task.done { icon("done", 17., c.good) } else { icon("circle", 17., c.low) };
        div()
            .id(SharedString::from(format!("task-{}", task.id)))
            .px(px(11.))
            .py(px(9.))
            .flex()
            .gap(px(11.))
            .rounded(px(9.))
            .cursor_pointer()
            .when(on, |row| row.bg(c.soft))
            .hover(move |style| if on { style } else { style.bg(hover) })
            .child(sign.mt(px(1.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .child(div().font_weight(FontWeight::MEDIUM).when(task.done, |name| name.text_color(c.mid)).child(task.title.clone()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(9.))
                            .when(!task.tags.is_empty(), |line| line.child(chip(&task.tags, c)))
                            .children(due_label(task, c)),
                    ),
            )
            .on_click(cx.listener(move |tasks, _, _, cx| tasks.open(path.clone(), cx)))
    }

    fn list(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let state = hub(cx);
        let state = state.read(cx);
        let load = if self.is_past { &self.past } else { &state.tasks };
        let trouble = load.trouble.as_ref().map(ToString::to_string).filter(|_| load.data.is_none());
        let waits = load.data.is_none() && trouble.is_none();
        let mut tasks = load.data.clone().unwrap_or_default();
        tasks.sort_by_key(|task| (task.done && !self.is_past, task.due.is_none(), task.due));
        if self.is_past {
            tasks.reverse();
        }
        let (open, done): (Vec<_>, Vec<_>) = tasks.iter().partition(|task| self.is_past || !task.done);
        let quiet = trouble.unwrap_or_else(|| if waits { t("Loading…") } else { t("No tasks here.") }.to_string());
        let part = |past: bool, label: &'static str, tasks: &Self, cx: &mut Context<Self>| {
            choice(label, tasks.is_past == past, c).on_click(cx.listener(move |tasks, _, _, cx| {
                tasks.is_past = past;
                if past && tasks.past.data.is_none() {
                    tasks.look_past(cx);
                }
                cx.notify();
            }))
        };
        let (now_part, past_part) = (part(false, t("Current"), self, cx), part(true, t("Past"), self, cx));
        let open: Vec<_> = open.into_iter().map(|task| self.row(task, c, cx)).collect();
        let done: Vec<_> = done.into_iter().map(|task| self.row(task, c, cx)).collect();
        div()
            .w(px(350.))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(c.line)
            .child(
                div()
                    .p(px(16.))
                    .pb(px(10.))
                    .flex()
                    .items_center()
                    .child(title(t("Tasks")).flex_1())
                    .child(choices(c).child(now_part).child(past_part)),
            )
            .child(
                div()
                    .id("tasks")
                    .flex_1()
                    .min_h_0()
                    .px(px(8.))
                    .pb(px(12.))
                    .overflow_y_scroll()
                    .when(tasks.is_empty(), |list| list.child(div().p(px(10.)).text_size(px(13.)).text_color(c.low).child(quiet)))
                    .children(open)
                    .when(!done.is_empty(), |list| list.child(div().px(px(11.)).pt(px(16.)).pb(px(5.)).child(heading(t("Done"), c))))
                    .children(done),
            )
    }

    fn detail(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let Some(path) = self.path.clone() else { return empty("task", t("Choose a task to read it."), c) };
        let Some(sheet) = &self.sheet.data else {
            let text = self.sheet.trouble.as_ref().map_or_else(|| t("Loading…").to_string(), ToString::to_string);
            return empty("task", text, c);
        };
        let (web, page) = (path.clone(), cx.weak_entity());
        let open = move |link: &str, cx: &mut gpui::App| {
            let _ = page.update(cx, |_, cx| cx.emit(Said::Web(link.to_string())));
        };
        let mut facts = Vec::new();
        facts.extend(sheet.teacher.as_ref().map(|name| ("person", name.clone())));
        facts.extend(sheet.due.map(|due| ("clock", tf("Due: {}", &[&whole(due)]))));
        facts.extend(sheet.start.map(|start| ("calendar", tf("Since: {}", &[&whole(start)]))));
        let fact = |(sign, text): (&str, String)| div().flex().items_center().gap(px(7.)).child(icon(sign, 14., c.low)).child(text);
        let files: Vec<_> = sheet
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
        let body = div()
            .max_w(px(760.))
            .p(px(32.))
            .pt(px(26.))
            .flex()
            .flex_col()
            .gap(px(18.))
            .child(div().text_size(px(24.)).line_height(px(32.)).font_weight(FontWeight::BOLD).child(sheet.title.clone()))
            .child(div().flex().flex_wrap().gap_x(px(20.)).gap_y(px(6.)).text_size(px(13.)).text_color(c.mid).children(facts.into_iter().map(fact)))
            .child(div().h(px(1.)).bg(c.line))
            .child(rich::text("sheet", &sheet.body, c, open))
            .when(!files.is_empty(), |page| {
                page.child(
                    div().flex().flex_col().gap(px(8.)).child(heading(t("Files"), c)).child(div().flex().flex_wrap().gap(px(8.)).children(files)),
                )
            })
            .child(
                div()
                    .pt(px(6.))
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(7.))
                    .child(quiet_button("hand-in", t("Hand in on IServ"), c).gap(px(8.)).child(icon("arrow", 14., c.low)).on_click(cx.listener(
                        move |_, _, _, cx| {
                            cx.emit(Said::Web(web.clone()));
                        },
                    )))
                    .child(div().text_size(px(12.)).text_color(c.low).child(t("Handing in opens your browser for now."))),
            );
        div().flex_1().min_w_0().h_full().child(div().id(SharedString::from(path)).size_full().overflow_y_scroll().child(body))
    }
}

impl Render for Tasks {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        div().size_full().flex().child(self.list(&c, cx)).child(self.detail(&c, cx))
    }
}
