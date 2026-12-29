use super::widgets::{empty, heading, icon, quiet_button, small_icon, tip, title};
use super::{Said, Speaks};
use crate::days::{SHORT, clock, long, month};
use crate::theme::{Colors, colors, ink};
use crate::work::{Load, fetch};
use gpui::{Context, Div, EventEmitter, FontWeight, Hsla, Stateful, Window, div, prelude::*, px};
use jiff::ToSpan;
use jiff::civil::Date;
use vibesert_core::calendar::Event;
use vibesert_core::day::now;
use vibesert_lang::t;

pub struct Calendar {
    first: Date,
    day: Date,
    events: Load<Vec<Event>>,
}

impl EventEmitter<Said> for Calendar {}

fn color(event: &Event, c: &Colors) -> Hsla {
    let read = |text: &String| {
        let text = text.trim_start_matches('#');
        let value = u32::from_str_radix(text, 16).ok().filter(|_| text.len() == 6)?;
        Some(Hsla::from(gpui::rgb(value)))
    };
    event.color.as_ref().and_then(read).unwrap_or(c.main.into())
}

impl Calendar {
    pub fn new(_: &mut Context<Self>) -> Self {
        let today = now().date();
        Self { first: today.first_of_month(), day: today, events: Load::default() }
    }

    fn start(&self) -> Date {
        let back = i64::from(self.first.weekday().to_monday_zero_offset());
        self.first.checked_sub(back.days()).unwrap_or(self.first)
    }

    pub fn show(&mut self, cx: &mut Context<Self>) {
        if self.events.data.is_none() {
            self.refresh(cx);
        }
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let Some(site) = Self::working(cx) else { return };
        let start = self.start();
        self.events.task = Some(fetch(
            cx,
            move || site.events(start, 42),
            move |calendar, result, _| {
                if calendar.start() == start {
                    calendar.events.end(result);
                }
            },
        ));
        cx.notify();
    }

    fn turn(&mut self, months: i32, cx: &mut Context<Self>) {
        let today = now().date();
        self.first = if months == 0 { today.first_of_month() } else { self.first.checked_add(months.months()).unwrap_or(self.first) };
        self.day = if self.first == today.first_of_month() { today } else { self.first };
        self.events = Load::default();
        self.refresh(cx);
    }

    fn cell(&self, index: usize, date: Date, events: &[Event], c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let (today, on, own) = (date == now().date(), date == self.day, date.month() == self.first.month());
        let here: Vec<_> = events.iter().filter(|event| event.covers(date)).collect();
        let hover = c.hover;
        let number = div().size(px(24.)).flex().items_center().justify_center().rounded_full().text_size(px(12.5)).child(date.day().to_string());
        let number = if today { number.bg(c.main).text_color(c.on_main).font_weight(FontWeight::SEMIBOLD) } else { number };
        let line = |event: &&Event| {
            let color = color(event, c);
            div()
                .px(px(5.))
                .rounded(px(4.))
                .bg(color.opacity(if c.dark { 0.25 } else { 0.14 }))
                .text_color(ink(color, c))
                .text_size(px(11.5))
                .line_height(px(17.))
                .truncate()
                .child(event.title.clone())
        };
        div()
            .id(("day", index))
            .flex_1()
            .min_w_0()
            .p(px(4.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .overflow_hidden()
            .border_l_1()
            .border_color(c.line)
            .cursor_pointer()
            .when(on, |cell| cell.bg(c.soft))
            .when(!own, |cell| cell.opacity(0.5))
            .hover(move |style| if on { style } else { style.bg(hover) })
            .child(number)
            .children(here.iter().take(2).map(line))
            .when(here.len() > 2, |cell| cell.child(div().px(px(5.)).text_size(px(11.)).text_color(c.low).child(format!("+{}", here.len() - 2))))
            .on_click(cx.listener(move |calendar, _, _, cx| {
                calendar.day = date;
                cx.notify();
            }))
    }

    fn agenda(&self, events: &[Event], c: &Colors) -> Div {
        let row = |event: &Event| {
            let time = match event.end {
                _ if event.whole => t("All day").to_string(),
                Some(end) if end.date() == event.start.date() => format!("{} – {}", clock(event.start), clock(end)),
                _ => clock(event.start),
            };
            div().flex().gap(px(11.)).child(div().w(px(4.)).rounded_full().flex_none().bg(color(event, c))).child(
                div()
                    .flex_1()
                    .min_w_0()
                    .py(px(2.))
                    .child(div().font_weight(FontWeight::MEDIUM).child(event.title.clone()))
                    .child(div().text_size(px(13.)).text_color(c.mid).child(time))
                    .when(!event.place.is_empty(), |lines| lines.child(div().text_size(px(13.)).text_color(c.mid).child(event.place.clone())))
                    .when(!event.about.is_empty(), |lines| lines.child(div().pt(px(4.)).text_size(px(13.)).child(event.about.clone())))
                    .when(!event.calendar.is_empty(), |lines| lines.child(div().text_size(px(12.)).text_color(c.low).child(event.calendar.clone()))),
            )
        };
        let here: Vec<_> = events.iter().filter(|event| event.covers(self.day)).map(row).collect();
        let quiet = here.is_empty();
        div()
            .w(px(280.))
            .h_full()
            .flex_none()
            .border_l_1()
            .border_color(c.line)
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(div().font_weight(FontWeight::SEMIBOLD).child(long(self.day)))
            .child(
                div()
                    .id("agenda")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .children(here)
                    .when(quiet, |list| list.child(div().text_size(px(13.)).text_color(c.low).child(t("Nothing planned.")))),
            )
    }
}

impl Render for Calendar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        if let (Some(trouble), None) = (&self.events.trouble, &self.events.data) {
            return empty("calendar", trouble.to_string(), &c);
        }
        let events = self.events.data.clone().unwrap_or_default();
        let start = self.start();
        let weeks: Vec<_> = (0..6)
            .map(|week| {
                let days: Vec<_> = (0..7usize)
                    .filter_map(|day| Some((week * 7 + day, start.checked_add(((week * 7 + day) as i64).days()).ok()?)))
                    .map(|(index, date)| self.cell(index, date, &events, &c, cx))
                    .collect();
                div().flex_1().min_h_0().flex().border_t_1().border_color(c.line).children(days)
            })
            .collect();
        let head = div()
            .px(px(20.))
            .py(px(14.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .child(title(format!("{} {}", month(self.first), self.first.year())).flex_1())
            .when(self.events.is_busy(), |head| head.child(icon("sync", 15., c.low).mr(px(8.))))
            .child(
                quiet_button("today", t("Today"), &c)
                    .h(px(32.))
                    .px(px(12.))
                    .mr(px(4.))
                    .on_click(cx.listener(|calendar, _, _, cx| calendar.turn(0, cx))),
            )
            .child(
                small_icon("before", "left", &c)
                    .tooltip(tip(t("Previous month"), ""))
                    .on_click(cx.listener(|calendar, _, _, cx| calendar.turn(-1, cx))),
            )
            .child(
                small_icon("after", "right", &c).tooltip(tip(t("Next month"), "")).on_click(cx.listener(|calendar, _, _, cx| calendar.turn(1, cx))),
            );
        let names = div().flex().flex_none().pb(px(5.)).children(SHORT.iter().map(|name| div().flex_1().pl(px(10.)).child(heading(t(name), &c))));
        div()
            .size_full()
            .flex()
            .child(div().flex_1().min_w_0().h_full().flex().flex_col().child(head).child(names).children(weeks))
            .child(self.agenda(&events, &c))
    }
}
