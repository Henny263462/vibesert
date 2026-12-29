use super::tasks::due_label;
use super::widgets::{chip, count, icon, link, person};
use super::{Place, Said};
use crate::days::{away, clock, long, near, stamp};
use crate::hub::hub;
use crate::theme::{Colors, colors};
use crate::work::Load;
use gpui::{AnyElement, Context, Div, EventEmitter, FontWeight, SharedString, Stateful, Subscription, Window, div, prelude::*, px};
use vibesert_core::day::now;
use vibesert_core::tasks::Task;
use vibesert_lang::{many, t, tf};

pub struct Start {
    _watch: Subscription,
}

impl EventEmitter<Said> for Start {}

impl Start {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self { _watch: cx.observe(&hub(cx), |_, _, cx| cx.notify()) }
    }

    fn row(&self, id: SharedString, c: &Colors) -> Stateful<Div> {
        let hover = c.hover;
        div().id(id).px(px(10.)).py(px(8.)).flex().items_center().gap(px(11.)).rounded(px(8.)).cursor_pointer().hover(move |style| style.bg(hover))
    }

    fn lines(top: impl Into<SharedString>, below: impl Into<SharedString>, bold: bool, c: &Colors) -> Div {
        let below = below.into();
        div()
            .flex_1()
            .min_w_0()
            .child(div().truncate().font_weight(if bold { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM }).child(top.into()))
            .when(!below.is_empty(), |lines| lines.child(div().truncate().text_size(px(12.5)).text_color(c.low).child(below)))
    }

    fn block<T>(
        &self,
        place: Place,
        sign: &str,
        badge: i64,
        load: &Load<T>,
        nothing: &'static str,
        rows: Vec<AnyElement>,
        c: &Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let quiet = match (&load.trouble, &load.data) {
            (Some(trouble), None) => Some(trouble.to_string()),
            (_, None) => Some(t("Loading…").into()),
            _ if rows.is_empty() => Some(nothing.into()),
            _ => None,
        };
        div()
            .p(px(8.))
            .rounded(px(12.))
            .border_1()
            .border_color(c.line)
            .child(
                div()
                    .h(px(36.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(9.))
                    .child(icon(sign, 16., c.accent))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(place.name()))
                    .when(badge > 0, |head| head.child(count(badge, c)))
                    .child(div().flex_1())
                    .child(
                        link(SharedString::from(format!("all-{sign}")), t("Show all"), c)
                            .on_click(cx.listener(move |_, _, _, cx| cx.emit(Said::Go(place, None)))),
                    ),
            )
            .children(quiet.map(|text| div().px(px(10.)).pt(px(2.)).pb(px(10.)).text_size(px(13.)).text_color(c.low).child(text)))
            .children(rows)
    }

    fn tasks(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let state = hub(cx);
        let state = state.read(cx);
        let mut open: Vec<Task> = state.tasks.data.iter().flatten().filter(|task| !task.done).cloned().collect();
        open.sort_by_key(|task| (task.due.is_none(), task.due));
        let badge = open.len() as i64;
        let load = Load { data: state.tasks.data.as_ref().map(|_| ()), trouble: state.tasks.trouble.clone(), task: None };
        let rows = open.into_iter().take(5).map(|task| {
            let path = task.path.clone();
            self.row(format!("task-{}", task.id).into(), c)
                .child(icon("circle", 16., c.low))
                .child(div().flex_1().min_w_0().truncate().font_weight(FontWeight::MEDIUM).child(task.title.clone()))
                .when(!task.tags.is_empty(), |row| row.child(chip(&task.tags, c)))
                .children(due_label(&task, c))
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(Said::Go(Place::Tasks, Some(path.clone())))))
                .into_any_element()
        });
        let rows = rows.collect();
        self.block(Place::Tasks, "task", badge, &load, t("Nothing to do. Enjoy!"), rows, c, cx)
    }

    fn mail(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let state = hub(cx);
        let state = state.read(cx);
        let letters: Vec<_> = state.inbox.data.iter().flat_map(|list| list.items.iter().take(5)).cloned().collect();
        let badge = state.badge("mail");
        let load = Load { data: state.inbox.data.as_ref().map(|_| ()), trouble: state.inbox.trouble.clone(), task: None };
        let rows = letters.into_iter().map(|letter| {
            let (uid, name) = (letter.uid.to_string(), letter.from.first().map(|from| from.shown().to_string()).unwrap_or_default());
            self.row(format!("mail-{uid}").into(), c)
                .child(person(&name, 30., c))
                .child(Self::lines(name, letter.subject.clone(), !letter.read, c))
                .when(!letter.read, |row| row.child(div().size(px(8.)).flex_none().rounded_full().bg(c.main)))
                .children(letter.when.map(|when| div().flex_none().text_size(px(12.)).text_color(c.low).child(stamp(when))))
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(Said::Go(Place::Mail, Some(uid.clone())))))
                .into_any_element()
        });
        let rows = rows.collect();
        self.block(Place::Mail, "mail", badge, &load, t("Your inbox is empty."), rows, c, cx)
    }

    fn dates(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let state = hub(cx);
        let state = state.read(cx);
        let events: Vec<_> = state.events.data.iter().flatten().filter(|event| away(event.start.date()) >= 0).take(6).cloned().collect();
        let load = Load { data: state.events.data.as_ref().map(|_| ()), trouble: state.events.trouble.clone(), task: None };
        let rows = events.into_iter().enumerate().map(|(index, event)| {
            let date = event.start.date();
            let time = match event.end.filter(|_| !event.whole) {
                Some(end) => format!("{} – {}", clock(event.start), clock(end)),
                None if event.whole => t("All day").into(),
                None => clock(event.start),
            };
            let below = [near(date), time, event.place.clone()].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join("  ·  ");
            let day = div()
                .size(px(38.))
                .flex()
                .flex_col()
                .flex_none()
                .items_center()
                .justify_center()
                .rounded(px(9.))
                .bg(c.soft)
                .text_color(c.accent)
                .line_height(px(14.))
                .child(div().text_size(px(15.)).font_weight(FontWeight::BOLD).child(date.day().to_string()))
                .child(div().text_size(px(10.)).child(crate::days::month(date).chars().take(3).collect::<String>()));
            self.row(format!("event-{index}").into(), c)
                .child(day)
                .child(Self::lines(event.title.clone(), below, false, c))
                .on_click(cx.listener(|_, _, _, cx| cx.emit(Said::Go(Place::Calendar, None))))
                .into_any_element()
        });
        let rows = rows.collect();
        self.block(Place::Calendar, "calendar", 0, &load, t("Nothing planned."), rows, c, cx)
    }

    fn news(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let state = hub(cx);
        let state = state.read(cx);
        let news: Vec<_> = state.news.data.iter().flatten().take(3).cloned().collect();
        let load = Load { data: state.news.data.as_ref().map(|_| ()), trouble: state.news.trouble.clone(), task: None };
        let rows = news.into_iter().map(|news| {
            let path = news.path.clone();
            self.row(format!("news-{path}").into(), c)
                .child(Self::lines(news.title.clone(), news.when.map(|when| near(when.date())).unwrap_or_default(), false, c))
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(Said::Go(Place::News, Some(path.clone())))))
                .into_any_element()
        });
        let rows = rows.collect();
        self.block(Place::News, "page", 0, &load, t("No news."), rows, c, cx)
    }

    fn sum(&self, cx: &Context<Self>) -> String {
        let state = hub(cx);
        let state = state.read(cx);
        let Some(tasks) = &state.tasks.data else { return long(now().date()) };
        let open = tasks.iter().filter(|task| !task.done).count();
        let work = if open == 0 { t("no open tasks").to_string() } else { many(open, "1 open task", "{} open tasks") };
        tf("{} – {}", &[&long(now().date()), &work])
    }
}

impl Render for Start {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let hello = match now().hour() {
            4..=10 => t("Good morning, {}"),
            11..=17 => t("Hello, {}"),
            _ => t("Good evening, {}"),
        };
        let name = hub(cx).read(cx).name();
        let hello = hello.replace("{}", name.split(' ').next().unwrap_or(&name));
        let narrow = window.viewport_size().width < px(1060.);
        let left = div().flex_1().min_w_0().flex().flex_col().gap(px(16.)).child(self.tasks(&c, cx)).child(self.mail(&c, cx));
        let right = div().flex_1().min_w_0().flex().flex_col().gap(px(16.)).child(self.dates(&c, cx)).child(self.news(&c, cx));
        let grid = div().flex().gap(px(16.)).when(narrow, |grid| grid.flex_col()).when(!narrow, |grid| grid.items_start());
        div().id("start").size_full().overflow_y_scroll().child(
            div()
                .max_w(px(1100.))
                .mx_auto()
                .p(px(32.))
                .flex()
                .flex_col()
                .gap(px(22.))
                .child(
                    div()
                        .child(div().text_size(px(27.)).line_height(px(36.)).font_weight(FontWeight::BOLD).child(hello))
                        .child(div().text_color(c.mid).child(self.sum(cx))),
                )
                .child(grid.child(left).child(right)),
        )
    }
}
