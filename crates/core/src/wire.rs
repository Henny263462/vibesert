use crate::address::is_loop;
use crate::trouble::{Result, Trouble};
use percent_encoding::percent_decode_str;
use std::io::{BufReader, Read};
use std::path::Path;
use std::time::Duration;
use ureq::Agent;
use ureq::http::{Method, Request, Response};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use url::Url;
use vibesert_lang::t;

const HOPS: usize = 15;
const LARGEST: u64 = 60 * 1024 * 1024;
const NAME: &str = concat!("Mozilla/5.0 (Windows NT 10.0; Win64; x64) Vibesert/", env!("CARGO_PKG_VERSION"));
pub const PAGE: &str = "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8";
pub const JSON: &str = "application/json";

#[derive(Clone)]
pub struct Ask {
    pub method: &'static str,
    pub url: Url,
    pub heads: Vec<(&'static str, String)>,
    pub body: Option<(&'static str, Vec<u8>)>,
}

impl Ask {
    pub fn get(url: Url) -> Self {
        Self { method: "GET", url, heads: Vec::new(), body: None }
    }

    pub fn head(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.heads.push((name, value.into()));
        self
    }

    pub fn json(self) -> Self {
        self.head("Accept", JSON).head("X-Requested-With", "XMLHttpRequest")
    }

    pub fn form(mut self, fields: &[(String, String)]) -> Self {
        let body = url::form_urlencoded::Serializer::new(String::new()).extend_pairs(fields).finish();
        (self.method, self.body) = ("POST", Some(("application/x-www-form-urlencoded", body.into_bytes())));
        self
    }
}

pub struct Answer {
    pub url: Url,
    pub status: u16,
    pub name: Option<String>,
    pub body: Vec<u8>,
}

impl Answer {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    pub fn is_bounced(&self) -> bool {
        self.status == 401 || bounced(&self.url)
    }

    pub fn checked(self) -> Result<Self> {
        check(self.status)?;
        Ok(self)
    }
}

pub fn bounced(url: &Url) -> bool {
    ["/iserv/auth/login", "/iserv/auth/auth", "/iserv/login"].iter().any(|path| url.path().starts_with(path))
}

pub fn check(status: u16) -> Result<()> {
    match status {
        200..=299 => Ok(()),
        401 => Err(Trouble::SignIn),
        403 => Err(Trouble::Forbidden),
        404 => Err(Trouble::Missing),
        code => Err(Trouble::Status(code)),
    }
}

pub struct Wire {
    agent: Agent,
}

type Reply = Response<ureq::Body>;

impl Wire {
    pub fn new() -> Self {
        let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
        let config = Agent::config_builder()
            .tls_config(tls)
            .user_agent(NAME)
            .http_status_as_error(false)
            .allow_non_standard_methods(true)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_recv_response(Some(Duration::from_secs(40)))
            .timeout_per_read(Some(Duration::from_secs(40)))
            .build();
        Self { agent: config.into() }
    }

    fn once(&self, ask: &Ask) -> Result<Reply> {
        let method = Method::from_bytes(ask.method.as_bytes()).map_err(|_| Trouble::odd())?;
        let mut build = Request::builder().method(method).uri(ask.url.as_str()).header("Accept-Language", "de-DE,de;q=0.9,en;q=0.5");
        for (name, value) in &ask.heads {
            build = build.header(*name, value);
        }
        if !ask.heads.iter().any(|(name, _)| *name == "Accept") {
            build = build.header("Accept", PAGE);
        }
        let bad = |_| Trouble::odd();
        Ok(match &ask.body {
            Some((kind, body)) => self.agent.run(build.header("Content-Type", *kind).body(body.as_slice()).map_err(bad)?)?,
            None => self.agent.run(build.body(()).map_err(bad)?)?,
        })
    }

    fn follow(&self, mut ask: Ask) -> Result<(Url, Reply)> {
        let home = ask.url.clone();
        for _ in 0..HOPS {
            let reply = self.once(&ask)?;
            let status = reply.status().as_u16();
            let place = reply.headers().get("location").and_then(|place| place.to_str().ok());
            let Some(place) = place.filter(|_| matches!(status, 301 | 302 | 303 | 307 | 308)) else { return Ok((ask.url, reply)) };
            let next = ask.url.join(place).map_err(|_| Trouble::odd())?;
            if next.host_str() != home.host_str() || (next.scheme() != "https" && !is_loop(&next)) {
                return Err(Trouble::said(t("IServ sent us to another server. Vibesert does not follow that.")));
            }
            if !matches!(status, 307 | 308) && ask.method != "GET" {
                (ask.method, ask.body) = ("GET", None);
            }
            ask.url = next;
        }
        Err(Trouble::said(t("IServ keeps sending us in circles.")))
    }

    pub fn send(&self, ask: Ask) -> Result<Answer> {
        let (url, reply) = self.follow(ask)?;
        let name = name_of(&reply, &url);
        let status = reply.status().as_u16();
        let body = reply.into_body().into_with_config().limit(LARGEST).read_to_vec()?;
        Ok(Answer { url, status, name, body })
    }

    pub fn save(&self, ask: Ask, path: &Path) -> Result<bool> {
        let (url, reply) = self.follow(ask)?;
        if reply.status().as_u16() == 401 || bounced(&url) {
            return Ok(false);
        }
        check(reply.status().as_u16())?;
        let wanted = reply.body().content_length();
        let part = path.with_added_extension("part");
        let done = write(&mut reply.into_body().into_reader(), &part, wanted);
        if done.is_err() {
            let _ = std::fs::remove_file(&part);
        }
        done?;
        std::fs::rename(&part, path)?;
        Ok(true)
    }

    pub fn cookies(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self.agent.cookie_jar_lock().save_json(&mut out) {
            Ok(()) => out,
            Err(_) => Vec::new(),
        }
    }

    pub fn take_cookies(&self, data: &[u8]) {
        let _ = self.agent.cookie_jar_lock().load_json(BufReader::new(data));
    }

    pub fn forget(&self) {
        self.agent.cookie_jar_lock().clear();
    }
}

impl Default for Wire {
    fn default() -> Self {
        Self::new()
    }
}

fn write(from: &mut impl Read, path: &Path, wanted: Option<u64>) -> Result<()> {
    let mut file = std::fs::File::create(path)?;
    let got = std::io::copy(from, &mut file).map_err(|error| Trouble::Offline(error.to_string()))?;
    if wanted.is_some_and(|wanted| wanted != got) {
        return Err(Trouble::Offline("cut off".into()));
    }
    Ok(file.sync_all()?)
}

fn name_of(reply: &Reply, url: &Url) -> Option<String> {
    let head = reply.headers().get("content-disposition").map(|head| String::from_utf8_lossy(head.as_bytes()).into_owned());
    head.as_deref().and_then(name_in).or_else(|| Some(decoded(url.path().rsplit('/').next()?))).filter(|name| !name.is_empty())
}

fn name_in(head: &str) -> Option<String> {
    let part = |key: &str| head.split(';').map(str::trim).find_map(|part| Some(part.strip_prefix(key)?.trim_matches('"').to_string()));
    match part("filename*=") {
        Some(long) => Some(decoded(long.rsplit("''").next()?)),
        None => part("filename="),
    }
}

pub fn decoded(text: &str) -> String {
    percent_decode_str(text).decode_utf8_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::name_in;

    #[test]
    fn reads_file_names() {
        assert_eq!(name_in("attachment; filename=\"a b.pdf\"").unwrap(), "a b.pdf");
        assert_eq!(name_in("attachment; filename=x.txt; filename*=UTF-8''Arbeitsblatt%20%C3%9C1.txt").unwrap(), "Arbeitsblatt Ü1.txt");
        assert_eq!(name_in("inline"), None);
    }
}
