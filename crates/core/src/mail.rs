use crate::page::inner;
use crate::rich::{self, Para};
use crate::site::Site;
use crate::tasks::Attached;
use crate::trouble::{Result, Trouble};
use crate::wire::Ask;
use crate::{day, value};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD};
use jiff::civil::DateTime;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde_json::{Value, json};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Contact {
    pub name: String,
    pub mail: String,
}

impl Contact {
    pub fn shown(&self) -> &str {
        if self.name.is_empty() { &self.mail } else { &self.name }
    }

    pub fn whole(&self) -> String {
        if self.name.is_empty() || self.name == self.mail { self.mail.clone() } else { format!("\"{}\" <{}>", self.name.replace('"', ""), self.mail) }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Letter {
    pub uid: i64,
    pub from: Vec<Contact>,
    pub to: Vec<Contact>,
    pub cc: Vec<Contact>,
    pub reply: Vec<Contact>,
    pub subject: String,
    pub when: Option<DateTime>,
    pub read: bool,
    pub star: bool,
    pub answered: bool,
    pub files: i64,
    pub id: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Letters {
    pub items: Vec<Letter>,
    pub total: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Opened {
    pub letter: Letter,
    pub body: Vec<Para>,
    pub files: Vec<Attached>,
}

fn contacts(value: &Value, name: &str) -> Vec<Contact> {
    let contact = |value: &Value| {
        let split = || Some(format!("{}@{}", value::text(value, &["mailbox"])?, value::text(value, &["host"])?));
        let mail = value::text(value, &["bare_address", "address", "email"]).or_else(split)?;
        Some(Contact { name: value::text(value, &["personal", "name"]).unwrap_or_default(), mail })
    };
    value.get(name).map_or(Vec::new(), |list| value::list(list, &[]).iter().filter_map(contact).collect())
}

fn letter(value: &Value) -> Option<Letter> {
    let uid = value.get("id").and_then(|id| value::number(id, &["uid"]).or_else(|| value::whole(id))).or_else(|| value::number(value, &["uid"]))?;
    Some(Letter {
        uid,
        from: contacts(value, "from"),
        to: contacts(value, "to"),
        cc: contacts(value, "cc"),
        reply: contacts(value, "replyTo"),
        subject: value::text(value, &["subject"]).unwrap_or_default(),
        when: day::of(value, &["date"]),
        read: value::yes(value, &["read", "seen"]),
        star: value::yes(value, &["flagged"]),
        answered: value::yes(value, &["answered"]),
        files: value::number(value, &["attachmentCount"]).unwrap_or(0),
        id: value::text(value, &["messageId"]),
    })
}

pub fn unpacked(text: &str) -> String {
    let bare: String = text.split_whitespace().collect();
    if text.trim().len() < 8 || text.contains(['<', ' ']) || bare.len() % 4 != 0 {
        return text.into();
    }
    match STANDARD.decode(&bare) {
        Ok(data) => String::from_utf8(data).unwrap_or_else(|error| error.into_bytes().iter().map(|byte| *byte as char).collect()),
        Err(_) => text.into(),
    }
}

pub fn opened(value: &Value) -> Option<Opened> {
    let letter = letter(value.get("envelope")?)?;
    let part = |name: &str| {
        let parts = value.get("content").and_then(|content| content.get(name)).map_or(&[][..], |list| value::list(list, &[]));
        parts.iter().filter_map(|part| part.get("content").and_then(Value::as_str).or(part.as_str())).map(unpacked).collect::<Vec<_>>()
    };
    let body: Vec<Para> = part("rich").iter().flat_map(|text| rich::html(text)).collect();
    let body = if body.is_empty() { part("plain").iter().flat_map(|text| rich::plain(text)).collect() } else { body };
    let file = |value: &Value| {
        let data = value.get("data").unwrap_or(value);
        Some(Attached { name: value::text(data, &["filename", "name"])?, path: inner(&value::text(value, &["attachmentUrl", "url"])?) })
    };
    let files = value.get("attachments").map_or(&[][..], |list| value::list(list, &[])).iter().filter_map(file).collect();
    Some(Opened { letter, body, files })
}

fn part(text: &str) -> String {
    utf8_percent_encode(text, NON_ALPHANUMERIC).to_string()
}

impl Site {
    pub fn address(&self) -> String {
        self.mailbox.get().cloned().unwrap_or_else(|| format!("{}@{}", self.keys.user, self.host()))
    }

    fn mail(&self, rest: &str) -> Result<Ask> {
        let url = self.url(&format!("/iserv/mail/api/v2/account/{}/{rest}", part(&self.address())))?;
        Ok(Ask::get(url).json().head("X-ISERV-CSRF-PROTECTION", "yes pls"))
    }

    fn one(&self, folder: &str, uid: i64) -> Result<Ask> {
        self.mail(&format!("mailbox/{}/message/{uid}", part(&STANDARD_NO_PAD.encode(folder))))
    }

    pub fn letters(&self, folder: &str, from: usize, count: usize) -> Result<Letters> {
        let rest = format!("message?mailbox%5B%5D={}&limit={count}&offset={from}&sort=date&order=desc", part(&STANDARD_NO_PAD.encode(folder)));
        let value = match self.ask_json(self.mail(&rest)?) {
            Err(trouble @ (Trouble::Forbidden | Trouble::Missing | Trouble::Status(400))) if self.mailbox.get().is_none() => {
                let own = self.me().ok().and_then(|me| me.mail).filter(|mail| *mail != self.address()).ok_or(trouble)?;
                let _ = self.mailbox.set(own);
                self.ask_json(self.mail(&rest)?)?
            }
            other => other?,
        };
        let items: Vec<_> = value.get("items").and_then(Value::as_array).ok_or_else(Trouble::odd)?.iter().filter_map(letter).collect();
        let total = value::number(&value, &["total", "all"]).unwrap_or(items.len() as i64);
        Ok(Letters { items, total })
    }

    pub fn letter(&self, folder: &str, uid: i64) -> Result<Opened> {
        opened(&self.ask_json(self.one(folder, uid)?)?).ok_or_else(Trouble::odd)
    }

    fn flag(&self, folder: &str, uid: i64, flag: &str, on: bool) -> Result<()> {
        let mut ask = self.one(folder, uid)?;
        let change = json!({ "flags": { if on { "add" } else { "remove" }: [flag] } });
        (ask.method, ask.body) = ("PATCH", Some(("application/json", change.to_string().into_bytes())));
        self.send(ask).map(|_| ())
    }

    pub fn mark_read(&self, folder: &str, uid: i64, on: bool) -> Result<()> {
        self.flag(folder, uid, "\\Seen", on)
    }

    pub fn mark_star(&self, folder: &str, uid: i64, on: bool) -> Result<()> {
        self.flag(folder, uid, "\\Flagged", on)
    }
}
