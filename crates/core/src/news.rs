use crate::day;
use crate::page::{content, inner, pick, text};
use crate::site::Site;
use crate::tasks::{Sheet, sheet};
use crate::trouble::Result;
use jiff::civil::DateTime;
use scraper::{ElementRef, Html};

#[derive(Clone, Debug, PartialEq)]
pub struct News {
    pub title: String,
    pub path: String,
    pub when: Option<DateTime>,
    pub teaser: String,
}

const NOT: &[&str] = &["add", "manage", "archive", "admin", "create", "edit", "settings", "category", "categories"];

pub fn list(html: &Html) -> Vec<News> {
    let mut out: Vec<News> = Vec::new();
    for link in content(html).select(&pick("a[href]")) {
        let path = inner(link.attr("href").unwrap_or_default());
        let rest = path.strip_prefix("/iserv/news/").unwrap_or_default().split(['/', '?', '#']).next().unwrap_or_default();
        if rest.is_empty() || NOT.contains(&rest) || path.contains('#') || out.iter().any(|news| news.path == path) {
            continue;
        }
        let around = link.ancestors().filter_map(ElementRef::wrap).find(|element| {
            let class = |name: &str| element.value().classes().any(|class| class == name);
            ["tr", "li", "article"].contains(&element.value().name()) || class("card") || class("panel") || class("list-group-item")
        });
        let whole = around.map(text).unwrap_or_default();
        let head = around.and_then(|around| around.select(&pick("h1, h2, h3, h4, .card-title")).map(text).find(|text| !text.is_empty()));
        let title = text(link);
        let title = if title.is_empty() || title.chars().count() > 160 || title.to_lowercase().starts_with("weiter") { head } else { Some(title) };
        let Some(title) = title else { continue };
        let teaser: String = whole.replacen(&title, "", 1).trim().chars().take(260).collect();
        out.push(News { title, path, when: day::german(&whole), teaser });
    }
    out
}

impl Site {
    pub fn news(&self) -> Result<Vec<News>> {
        Ok(list(&self.html("/iserv/news")?))
    }

    pub fn story(&self, path: &str) -> Result<Sheet> {
        Ok(sheet(&self.html(path)?, self.base.as_str()))
    }
}
