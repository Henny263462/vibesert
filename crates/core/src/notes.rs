use crate::page::{inner, plain};
use crate::site::Site;
use crate::trouble::{Result, Trouble};
use crate::wire::Ask;
use crate::{day, value};
use jiff::civil::DateTime;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub id: String,
    pub title: String,
    pub text: String,
    pub path: Option<String>,
    pub when: Option<DateTime>,
}

pub fn read(value: &Value) -> Vec<Note> {
    let data = value.get("data").unwrap_or(value);
    let all = value::list(data, &["notifications", "items"]).iter().filter(|note| !value::yes(note, &["read", "isRead"]));
    let notes = all.filter_map(|note| {
        let own = |names: &[&str]| value::text(note, names).map(|text| plain(&text)).unwrap_or_default();
        let (title, text) = (own(&["title", "groupTitle"]), own(&["message", "content", "text", "groupMessage"]));
        let (title, text) = if title.is_empty() { (text, String::new()) } else { (title, text) };
        (!title.is_empty()).then(|| Note {
            id: value::text(note, &["id"]).unwrap_or_default(),
            text: if text == title { String::new() } else { text },
            title,
            path: value::text(note, &["url", "link"]).map(|url| inner(&url)).filter(|path| path.starts_with('/')),
            when: day::of(note, &["date", "publishAt", "createdAt", "created"]),
        })
    });
    notes.collect()
}

impl Site {
    pub fn notes(&self) -> Result<Vec<Note>> {
        let value = self.json("/iserv/user/api/notifications")?;
        match value::text(&value, &["status"]).as_deref() {
            None | Some("success") => Ok(read(&value)),
            _ => Err(Trouble::odd()),
        }
    }

    pub fn note_read(&self, id: Option<&str>) -> Result<()> {
        let path = match id {
            Some(id) if id.chars().all(|letter| letter.is_ascii_alphanumeric() || letter == '-') => format!("{id}/read"),
            Some(_) => return Err(Trouble::odd()),
            None => "readall".into(),
        };
        let mut ask = Ask::get(self.url(&format!("/iserv/notification/api/v1/notifications/{path}"))?).json();
        (ask.method, ask.body) = ("POST", Some(("application/json", Vec::new())));
        self.send(ask).map(|_| ())
    }
}
