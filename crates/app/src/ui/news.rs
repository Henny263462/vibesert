use super::widgets::{empty, title};
use super::{Said, Speaks, rich};
use crate::days::near;
use crate::hub::hub;
use crate::theme::{Colors, colors};
use crate::work::{Load, fetch};
use gpui::{Context, Div, EventEmitter, FontWeight, SharedString, Subscription, Window, div, prelude::*, px};
use vibesert_core::tasks::Sheet;
use vibesert_lang::t;

pub struct Newspaper {
    path: Option<String>,
    story: Load<Sheet>,
    _watch: Subscription,
}

impl EventEmitter<Said> for Newspaper {}

impl Newspaper {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self { path: None, story: Load::default(), _watch: cx.observe(&hub(cx), |_, _, cx| cx.notify()) }
    }

    pub fn show(&mut self, path: Option<&str>, cx: &mut Context<Self>) {
        let first = || hub(cx).read(cx).news.data.as_ref()?.first().map(|news| news.path.clone());
        if let Some(path) = path.map(str::to_string).or_else(|| if self.path.is_none() { first() } else { None }) {
            self.open(path, cx);
        }
    }

    fn open(&mut self, path: String, cx: &mut Context<Self>) {
        let Some(site) = Self::working(cx) else { return };
        (self.path, self.story) = (Some(path.clone()), Load::default());
        self.story.task = Some(fetch(cx, move || site.story(&path), |news, result, _| news.story.end(result)));
        cx.notify();
    }

    fn list(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let state = hub(cx);
        let state = state.read(cx);
        let news = state.news.data.clone().unwrap_or_default();
        let quiet = match (&state.news.trouble, &state.news.data) {
            (Some(trouble), None) => trouble.to_string(),
            (_, None) => t("Loading…").into(),
            _ => t("No news.").into(),
        };
        let rows: Vec<_> = news
            .iter()
            .map(|news| {
                let (hover, path, on) = (c.hover, news.path.clone(), self.path.as_ref() == Some(&news.path));
                div()
                    .id(SharedString::from(news.path.clone()))
                    .px(px(11.))
                    .py(px(10.))
                    .rounded(px(9.))
                    .cursor_pointer()
                    .when(on, |row| row.bg(c.soft))
                    .hover(move |style| if on { style } else { style.bg(hover) })
                    .child(div().font_weight(FontWeight::MEDIUM).child(news.title.clone()))
                    .child(div().text_size(px(12.5)).text_color(c.low).children(news.when.map(|when| near(when.date()))))
                    .on_click(cx.listener(move |news, _, _, cx| news.open(path.clone(), cx)))
            })
            .collect();
        div()
            .w(px(320.))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(c.line)
            .child(div().p(px(16.)).pb(px(10.)).child(title(t("News"))))
            .child(
                div()
                    .id("news")
                    .flex_1()
                    .min_h_0()
                    .px(px(8.))
                    .overflow_y_scroll()
                    .when(rows.is_empty(), |list| list.child(div().p(px(10.)).text_size(px(13.)).text_color(c.low).child(quiet)))
                    .children(rows),
            )
    }
}

impl Render for Newspaper {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let page = cx.weak_entity();
        let open = move |link: &str, cx: &mut gpui::App| {
            let _ = page.update(cx, |_, cx| cx.emit(Said::Web(link.to_string())));
        };
        let story = match &self.story.data {
            Some(story) => div().size_full().child(
                div().id("story").size_full().overflow_y_scroll().child(
                    div()
                        .max_w(px(760.))
                        .p(px(32.))
                        .flex()
                        .flex_col()
                        .gap(px(18.))
                        .child(div().text_size(px(24.)).line_height(px(32.)).font_weight(FontWeight::BOLD).child(story.title.clone()))
                        .child(rich::text("story", &story.body, &c, open)),
                ),
            ),
            None => {
                let text = match (&self.story.trouble, &self.path) {
                    (Some(trouble), _) => trouble.to_string(),
                    (_, Some(_)) => t("Loading…").into(),
                    _ => t("Choose something to read.").into(),
                };
                empty("page", text, &c)
            }
        };
        div().size_full().flex().child(self.list(&c, cx)).child(div().flex_1().min_w_0().h_full().child(story))
    }
}
