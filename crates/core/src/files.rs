use crate::address::is_loop;
use crate::day;
use crate::site::Site;
use crate::trouble::{Result, Trouble};
use crate::wire::{Answer, Ask, decoded};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::civil::DateTime;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use std::path::Path;
use url::Url;
use vibesert_lang::t;

const KEEP: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'_').remove(b'.').remove(b'~');
const WANTED: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?><d:propfind xmlns:d=\"DAV:\"><d:prop><d:displayname/><d:getcontentlength/>\
    <d:getlastmodified/><d:resourcetype/></d:prop></d:propfind>";

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub name: String,
    pub path: String,
    pub folder: bool,
    pub size: u64,
    pub changed: Option<DateTime>,
}

pub fn read(xml: &str, asked: &Url) -> Result<Vec<Item>> {
    let tree = roxmltree::Document::parse(xml).map_err(|_| Trouble::odd())?;
    let own = decoded(asked.path());
    let item = |answer: roxmltree::Node| {
        let find = |name: &str| answer.descendants().find(|node| node.tag_name().name() == name);
        let text = |name: &str| find(name).and_then(|node| node.text()).map(str::trim).filter(|text| !text.is_empty());
        let url = asked.join(text("href")?).ok()?;
        if url.origin() != asked.origin() || decoded(url.path()).trim_end_matches('/') == own.trim_end_matches('/') {
            return None;
        }
        Some(Item {
            name: decoded(url.path().trim_end_matches('/').rsplit('/').next()?),
            path: url.path().to_string(),
            folder: find("collection").is_some(),
            size: text("getcontentlength").and_then(|size| size.parse().ok()).unwrap_or(0),
            changed: text("getlastmodified").and_then(day::any),
        })
    };
    let mut items: Vec<_> = tree.descendants().filter(|node| node.tag_name().name() == "response").filter_map(item).collect();
    items.sort_by_key(|item| (!item.folder, item.name.to_lowercase()));
    Ok(items)
}

fn folder(path: &str) -> String {
    format!("{}/", path.trim_end_matches('/'))
}

impl Site {
    pub fn files_home(&self) -> &'static str {
        if is_loop(&self.base) { "/webdav/" } else { "/" }
    }

    fn dav(&self, method: &'static str, path: &str) -> Result<Ask> {
        if self.keys.password.is_empty() {
            return Err(Trouble::Password);
        }
        let mut base = self.base.clone();
        if !is_loop(&base) {
            base.set_host(Some(&format!("webdav.{}", self.host()))).map_err(|_| Trouble::odd())?;
            let _ = base.set_port(None);
        }
        let url = base.join(path).map_err(|_| Trouble::odd())?;
        if url.origin() != base.origin() {
            return Err(Trouble::odd());
        }
        let keys = STANDARD.encode(format!("{}:{}", self.keys.user, self.keys.password));
        let mut ask = Ask::get(url).head("Accept", "*/*").head("Authorization", format!("Basic {keys}"));
        ask.method = method;
        Ok(ask)
    }

    fn run(&self, ask: Ask) -> Result<Answer> {
        let answer = self.wire.send(ask)?;
        match answer.status {
            401 => Err(Trouble::said(t("IServ did not accept your password for the files."))),
            405 | 412 => Err(Trouble::said(t("Something with this name is already there."))),
            507 => Err(Trouble::said(t("Your storage on IServ is full."))),
            _ => answer.checked(),
        }
    }

    pub fn folder(&self, path: &str) -> Result<Vec<Item>> {
        let mut ask = self.dav("PROPFIND", &folder(path))?.head("Depth", "1");
        ask.body = Some(("application/xml; charset=utf-8", WANTED.into()));
        let answer = self.run(ask)?;
        read(&answer.text(), &answer.url)
    }

    pub fn fetch(&self, path: &str, to: &Path) -> Result<()> {
        let fetched = self.wire.save(self.dav("GET", path)?, to)?;
        if fetched { Ok(()) } else { Err(Trouble::said(t("IServ did not accept your password for the files."))) }
    }

    fn named(&self, into: &str, name: &str) -> String {
        folder(into) + &utf8_percent_encode(name, KEEP).to_string()
    }

    pub fn put(&self, into: &str, file: &Path) -> Result<()> {
        let name = file.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let mut ask = self.dav("PUT", &self.named(into, &name))?.head("If-None-Match", "*");
        ask.body = Some(("application/octet-stream", std::fs::read(file)?));
        self.run(ask).map(|_| ())
    }

    pub fn make_folder(&self, into: &str, name: &str) -> Result<()> {
        self.run(self.dav("MKCOL", &folder(&self.named(into, name)))?).map(|_| ())
    }

    pub fn delete(&self, item: &Item) -> Result<()> {
        if item.path.trim_end_matches('/').len() <= self.files_home().trim_end_matches('/').len() {
            return Err(Trouble::Forbidden);
        }
        self.run(self.dav("DELETE", &item.path)?).map(|_| ())
    }
}
