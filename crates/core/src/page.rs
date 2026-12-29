use scraper::{ElementRef, Html, Selector};

pub fn pick(rule: &str) -> Selector {
    Selector::parse(rule).expect("selector")
}

pub fn text(element: ElementRef) -> String {
    tidy(&element.text().collect::<Vec<_>>().join(" "))
}

pub fn tidy(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn first<'a>(page: &'a Html, rule: &str) -> Option<ElementRef<'a>> {
    page.select(&pick(rule)).next()
}

pub fn first_text(page: &Html, rule: &str) -> Option<String> {
    page.select(&pick(rule)).map(text).find(|text| !text.is_empty())
}

pub fn content(page: &Html) -> ElementRef<'_> {
    ["#content", "main", "[role='main']", ".content", "body"].iter().find_map(|rule| first(page, rule)).unwrap_or(page.root_element())
}

pub fn plain(html: &str) -> String {
    if html.contains(['<', '&']) { text(Html::parse_fragment(html).root_element()) } else { tidy(html) }
}

pub fn inner(href: &str) -> String {
    match url::Url::parse(href) {
        Ok(url) => url[url::Position::BeforePath..].to_string(),
        Err(_) => href.to_string(),
    }
}
