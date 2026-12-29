use crate::theme::Colors;
use gpui::{Div, FontStyle, FontWeight, HighlightStyle, InteractiveText, StyledText, UnderlineStyle, div, prelude::*, px};
use vibesert_core::rich::{Kind, Para};

fn words(id: (&'static str, usize), para: &Para, c: &Colors, open: impl Fn(&str, &mut gpui::App) + Clone + 'static) -> InteractiveText {
    let (mut marks, mut links, mut at) = (Vec::new(), Vec::new(), 0);
    for run in &para.runs {
        let span = at..at + run.text.len();
        at = span.end;
        let mut style = HighlightStyle::default();
        if run.bold {
            style.font_weight = Some(FontWeight::SEMIBOLD);
        }
        if run.italic {
            style.font_style = Some(FontStyle::Italic);
        }
        if let Some(link) = &run.link {
            style.color = Some(c.accent.into());
            style.underline = Some(UnderlineStyle { thickness: px(1.), color: Some(c.accent.into()), wavy: false });
            links.push((span.clone(), link.clone()));
        }
        marks.push((span, style));
    }
    let (spans, targets): (Vec<_>, Vec<_>) = links.into_iter().unzip();
    InteractiveText::new(id, StyledText::new(para.text()).with_highlights(marks)).on_click(spans, move |index, _, cx| open(&targets[index], cx))
}

pub fn text(id: &'static str, paras: &[Para], c: &Colors, open: impl Fn(&str, &mut gpui::App) + Clone + 'static) -> Div {
    let line = |(index, para): (usize, &Para)| {
        let words = || words((id, index), para, c, open.clone());
        let body = match para.kind {
            Kind::Rule => div().my(px(6.)).h(px(1.)).bg(c.line),
            Kind::Head => div().pt(px(6.)).text_size(px(17.)).line_height(px(24.)).font_weight(FontWeight::SEMIBOLD).child(words()),
            Kind::Item => div()
                .pl(px(6. + para.deep as f32 * 20.))
                .flex()
                .gap(px(9.))
                .child(div().min_w(px(12.)).flex_none().text_color(c.low).child(para.mark.clone()))
                .child(div().flex_1().min_w_0().child(words())),
            Kind::Code => div().p(px(12.)).rounded(px(8.)).bg(c.hover).text_size(px(13.)).child(words()),
            Kind::Text | Kind::Row => div().child(words()),
        };
        (0..para.quote.min(4)).fold(body, |body, _| div().pl(px(12.)).border_l_2().border_color(c.line).text_color(c.mid).child(body))
    };
    div().flex().flex_col().gap(px(10.)).text_size(px(14.5)).line_height(px(23.)).children(paras.iter().enumerate().map(line))
}
