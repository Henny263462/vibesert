use crate::page::{content, first, inner, pick, text};
use crate::rich::{self, Para};
use crate::site::Site;
use crate::trouble::{Result, Trouble};
use crate::wire::decoded;
use crate::{day, page};
use jiff::civil::DateTime;
use scraper::{ElementRef, Html};
use std::collections::HashMap;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub path: String,
    pub start: Option<DateTime>,
    pub due: Option<DateTime>,
    pub tags: String,
    pub done: bool,
    pub past: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Attached {
    pub name: String,
    pub path: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    pub title: String,
    pub teacher: Option<String>,
    pub start: Option<DateTime>,
    pub due: Option<DateTime>,
    pub body: Vec<Para>,
    pub files: Vec<Attached>,
}

const HEADS: &[(&str, &[&str])] = &[
    ("start", &["start"]),
    ("due", &["abgabe", "ende", "frist", "due", "deadline"]),
    ("title", &["aufgabe", "titel", "title", "name", "exercise"]),
    ("tags", &["tag"]),
    ("done", &["erledigt", "status", "done", "abgegeben"]),
];

fn head(text: &str) -> &'static str {
    let text = text.to_lowercase();
    HEADS.iter().find(|(_, words)| words.iter().any(|word| text.contains(word))).map_or("", |(name, _)| name)
}

pub fn list(html: &Html, past: bool) -> Vec<Task> {
    let Some(table) = first(html, "#crud-table").or_else(|| first(html, "table")) else { return Vec::new() };
    let heads: Vec<_> = table.select(&pick("thead th")).map(|cell| head(&text(cell))).collect();
    let (link, cells) = (pick("a[href*='/exercise/show/']"), pick("td"));
    let mark = pick("[class*='check'], [class*='ok'], [class*='success'], [title*='abgegeben' i], [title*='erledigt' i]");
    let row = |row: ElementRef| {
        let link = row.select(&link).next()?;
        let path = inner(link.attr("href")?);
        let id = path.split(['?', '#']).next()?.trim_end_matches('/').rsplit('/').next()?.to_string();
        let mut task = Task { id, title: text(link), path, past, ..Task::default() };
        let cells: Vec<_> = row.select(&cells).collect();
        let gap = heads.len().saturating_sub(cells.len());
        for (index, cell) in cells.iter().enumerate() {
            let words = text(*cell);
            match heads.get(index + gap).copied().unwrap_or("") {
                "start" => task.start = day::german(&words),
                "due" => task.due = day::german(&words),
                "tags" => task.tags = words,
                "done" => {
                    task.done = cell.select(&mark).next().is_some() || ["ja", "yes", "erledigt", "abgegeben"].contains(&words.to_lowercase().as_str())
                }
                _ => {}
            }
        }
        Some(task)
    };
    table.select(&pick("tbody tr")).filter_map(row).collect()
}

fn labels(content: ElementRef) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for table in content.select(&pick("table")) {
        let rows: Vec<Vec<String>> = table.select(&pick("tr")).map(|row| row.select(&pick("th, td")).map(text).collect()).collect();
        for (index, cells) in rows.iter().enumerate() {
            if let [name, value] = cells.as_slice()
                && !name.contains(|letter: char| letter.is_ascii_digit())
            {
                out.entry(name.trim_end_matches(':').trim().to_string()).or_insert(value.clone());
            }
            if let Some(next) = rows.get(index + 1).filter(|_| cells.iter().any(|cell| is_label(cell))) {
                for (name, value) in cells.iter().zip(next) {
                    out.insert(name.trim_end_matches(':').trim().to_string(), value.clone());
                }
            }
        }
    }
    for name in content.select(&pick("dt")) {
        let value = name.next_siblings().filter_map(ElementRef::wrap).next().map(text).unwrap_or_default();
        out.entry(text(name).trim_end_matches(':').to_string()).or_insert(value);
    }
    out
}

fn is_label(text: &str) -> bool {
    ["Starttermin", "Abgabetermin", "Erstellt von"].contains(&text.trim_end_matches(':').trim())
}

fn is_file(href: &str) -> bool {
    let path = href.split(['?', '#']).next().unwrap_or(href).to_lowercase();
    let ends =
        [".pdf", ".doc", ".docx", ".ppt", ".pptx", ".xls", ".xlsx", ".odt", ".ods", ".odp", ".png", ".jpg", ".jpeg", ".zip", ".txt", ".mp3", ".mp4"];
    ["/fs/file/", "/fs/download/", "/attachment"].iter().any(|part| path.contains(part)) || ends.iter().any(|end| path.ends_with(end))
}

pub fn files(content: ElementRef, own: &str) -> Vec<Attached> {
    let mut found: Vec<(String, Attached)> = Vec::new();
    for link in content.select(&pick("a[href]")) {
        let href = link.attr("href").unwrap_or_default();
        if !is_file(href) || (href.contains("://") && !href.starts_with(own)) {
            continue;
        }
        let path = inner(href);
        let key = path.replace("/fs/download/", "/fs/file/");
        let key = key.split('?').next().unwrap_or(&key).to_string();
        let index = found.iter().position(|(old, _)| *old == key).unwrap_or_else(|| {
            found.push((key, Attached { name: String::new(), path: path.clone() }));
            found.len() - 1
        });
        let (name, entry) = (text(link), &mut found[index].1);
        if entry.name.is_empty() && !["", "herunterladen", "download", "öffnen", "anzeigen", "vorschau"].contains(&name.to_lowercase().as_str()) {
            entry.name = name;
        }
        if path.contains("/fs/download/") {
            entry.path = path;
        }
    }
    let named = |(_, mut file): (String, Attached)| {
        if file.name.is_empty() {
            let end = file.path.split('?').next().unwrap_or_default().trim_end_matches('/').rsplit('/').next().unwrap_or_default();
            file.name = decoded(end);
        }
        file
    };
    found.into_iter().map(named).collect()
}

pub fn sheet(html: &Html, own: &str) -> Sheet {
    let content = content(html);
    let heading = content.select(&pick("h1, h2, h3")).map(|head| (head.id(), text(head))).find(|(_, text)| !text.is_empty());
    let (head_id, title) = heading.map_or((None, String::new()), |(id, text)| (Some(id), text));
    let title = title.strip_prefix("Aufgabe").map_or(title.as_str(), |rest| rest.trim_start().trim_start_matches(['-', '–', ':']).trim_start());
    let (labels, files) = (labels(content), files(content, own));
    let cells = pick("th, td, dt");
    let skip = |element: ElementRef| {
        let kind = element.value().name();
        let classes: Vec<_> = element.value().classes().collect();
        Some(element.id()) == head_id
            || classes.iter().any(|class| ["breadcrumb", "sr-only", "navbar", "btn", "modal"].contains(class))
            || (["table", "dl"].contains(&kind) && element.select(&cells).any(|cell| is_label(&page::text(cell))))
            || (kind == "a" && element.attr("href").is_some_and(is_file))
    };
    Sheet {
        title: title.to_string(),
        teacher: labels.get("Erstellt von").filter(|name| !name.is_empty()).cloned(),
        start: labels.get("Starttermin").and_then(|text| day::german(text)),
        due: labels.get("Abgabetermin").and_then(|text| day::german(text)),
        body: rich::read(content, &skip),
        files,
    }
}

impl Site {
    pub fn tasks(&self, past: bool) -> Result<Vec<Task>> {
        if !past {
            return Ok(list(&self.html("/iserv/exercise")?, false));
        }
        let page = match self.html("/iserv/exercise/past/exercise") {
            Err(Trouble::Missing) => self.html("/iserv/exercise?filter[status]=past"),
            other => other,
        };
        Ok(list(&page?, true))
    }

    pub fn task(&self, path: &str) -> Result<Sheet> {
        Ok(sheet(&self.html(path)?, self.base.as_str()))
    }
}
