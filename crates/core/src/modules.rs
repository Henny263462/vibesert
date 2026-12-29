use crate::page::{first_text, inner, pick, plain, text};
use crate::site::Site;
use crate::trouble::Result;
use crate::value;
use scraper::{ElementRef, Html};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Module {
    pub title: String,
    pub path: String,
}

impl Module {
    pub fn key(&self) -> &str {
        let rest = self.path.strip_prefix("/iserv/").unwrap_or(&self.path);
        let rest = rest.strip_prefix("app/").unwrap_or(rest);
        rest.split(['/', '?']).next().unwrap_or(rest)
    }
}

const OWN: &[(&str, &str)] = &[("E-Mail", "mail"), ("Aufgaben", "exercise"), ("Kalender", "calendar"), ("Dateien", "file"), ("News", "news")];
const NOT: &[&str] = &["auth", "account", "user", "logout", "legal", "admin", "notification", "core", "static", "css", "js", "search", "profile"];

#[derive(Debug, Default, PartialEq)]
pub struct Home {
    pub name: Option<String>,
    pub modules: Vec<Module>,
}

fn fits(href: &str) -> Option<String> {
    let href = inner(href);
    let rest = href.strip_prefix("/iserv/")?.trim_end_matches('/');
    let first = rest.split(['/', '?']).next()?;
    (!rest.is_empty() && rest != "app" && !href.contains('#') && !NOT.contains(&first)).then(|| href.clone())
}

fn label(link: ElementRef) -> String {
    let badge = link.select(&pick(".badge, .nav-badge")).map(text).find(|text| !text.is_empty()).unwrap_or_default();
    let own = link.select(&pick(".nav-label, .item-label, span:not(.badge):not(.nav-badge)")).map(text).find(|text| !text.is_empty());
    let title = own.unwrap_or_else(|| text(link));
    let title = title.strip_suffix(&badge).unwrap_or(&title).trim();
    if title.is_empty() { link.attr("title").or(link.attr("aria-label")).unwrap_or_default().trim().into() } else { title.into() }
}

fn add(out: &mut Vec<Module>, title: String, href: &str) {
    let Some(path) = fits(href) else { return };
    let module = Module { title, path };
    let new = !module.title.is_empty() && module.title.chars().count() < 60;
    if new && !out.iter().any(|old| old.path == module.path || (old.title == module.title && old.key() == module.key())) {
        out.push(module);
    }
}

fn walk(value: &Value, out: &mut Vec<Module>) {
    match value {
        Value::Array(list) => list.iter().for_each(|value| walk(value, out)),
        Value::Object(map) => {
            let link = value::text(value, &["url", "href", "link", "path"]);
            if let (Some(link), Some(title)) = (link, value::text(value, &["title", "label", "name", "text"])) {
                add(out, plain(&title), &link);
            }
            map.values().for_each(|value| walk(value, out));
        }
        _ => {}
    }
}

pub fn read(html: &Html) -> Home {
    let mut modules = Vec::new();
    for link in html.select(&pick("nav a[href], aside a[href], #idesk-sidebar a[href], .sidebar a[href], .nav a[href]")) {
        add(&mut modules, label(link), link.attr("href").unwrap_or_default());
    }
    if modules.len() < 3 {
        for script in html.select(&pick("script[type*='json']")) {
            let _ = serde_json::from_str::<Value>(&script.text().collect::<String>()).map(|value| walk(&value, &mut modules));
        }
        for element in html.select(&pick("body *")) {
            for (_, text) in element.value().attrs().filter(|(_, text)| text.starts_with(['{', '[']) && text.contains("iserv")) {
                let _ = serde_json::from_str::<Value>(text).map(|value| walk(&value, &mut modules));
            }
        }
    }
    if modules.is_empty() {
        modules = OWN.iter().map(|(title, key)| Module { title: title.to_string(), path: format!("/iserv/{key}") }).collect();
    }
    modules.sort_by_key(|module| module.title.to_lowercase());
    Home { name: first_text(html, ".user-name, .username, .account-name, #user-menu .name, .profile-name"), modules }
}

pub fn badges(value: &Value) -> HashMap<String, i64> {
    let count = |value: &Value| value::whole(value).or_else(|| value::number(value, &["count", "value", "badge"]));
    value.as_object().into_iter().flatten().filter_map(|(key, value)| Some((key.clone(), count(value)?))).collect()
}

impl Site {
    pub fn home(&self) -> Result<Home> {
        Ok(read(&self.html("/iserv/")?))
    }

    pub fn badges(&self) -> Result<HashMap<String, i64>> {
        Ok(badges(&self.json("/iserv/app/navigation/badges")?))
    }
}
