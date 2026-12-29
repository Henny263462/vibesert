use crate::login::renew;
use crate::trouble::{Result, Trouble};
use crate::wire::{Answer, Ask, Wire};
use scraper::Html;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use url::Url;
use vibesert_lang::t;

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Keys {
    pub user: String,
    pub password: String,
}

#[derive(Serialize, Deserialize)]
pub struct Kept {
    pub base: String,
    pub keys: Keys,
    pub cookies: String,
}

pub struct Site {
    pub base: Url,
    pub(crate) wire: Wire,
    pub(crate) keys: Keys,
    pub(crate) mailbox: OnceLock<String>,
    round: AtomicU64,
    renewing: Mutex<()>,
}

impl Site {
    pub fn new(base: Url, wire: Wire, keys: Keys) -> Self {
        Self { base, wire, keys, mailbox: OnceLock::new(), round: AtomicU64::new(0), renewing: Mutex::new(()) }
    }

    pub fn load(path: &Path) -> Option<Self> {
        let kept: Kept = serde_json::from_slice(&crate::safe::open(&std::fs::read(path).ok()?)?).ok()?;
        let wire = Wire::new();
        wire.take_cookies(kept.cookies.as_bytes());
        Some(Self::new(Url::parse(&kept.base).ok()?, wire, kept.keys))
    }

    pub fn store(&self, path: &Path) -> Result<()> {
        let cookies = String::from_utf8_lossy(&self.wire.cookies()).into_owned();
        let kept = Kept { base: self.base.to_string(), keys: self.keys.clone(), cookies };
        let data = serde_json::to_vec(&kept).ok().and_then(|data| crate::safe::shut(&data));
        let data = data.ok_or_else(|| Trouble::said(t("Windows could not protect your password, so it was not saved.")))?;
        crate::safe::write(path, &data)
    }

    pub fn user(&self) -> &str {
        &self.keys.user
    }

    pub fn host(&self) -> &str {
        self.base.host_str().unwrap_or_default()
    }

    pub fn url(&self, path: &str) -> Result<Url> {
        let url = self.base.join(path).map_err(|_| Trouble::odd())?;
        if url.origin() != self.base.origin() {
            return Err(Trouble::said(t("This link leads to another server.")));
        }
        Ok(url)
    }

    fn renewed(&self, round: u64) -> Result<()> {
        let _guard = self.renewing.lock().unwrap_or_else(|lock| lock.into_inner());
        if self.round.load(Ordering::Acquire) == round {
            renew(&self.wire, &self.base, &self.keys)?;
            self.round.fetch_add(1, Ordering::AcqRel);
        }
        Ok(())
    }

    pub fn send(&self, ask: Ask) -> Result<Answer> {
        let round = self.round.load(Ordering::Acquire);
        let answer = self.wire.send(ask.clone())?;
        if !answer.is_bounced() {
            return answer.checked();
        }
        self.renewed(round)?;
        let answer = self.wire.send(ask)?;
        if answer.is_bounced() { Err(Trouble::SignIn) } else { answer.checked() }
    }

    pub fn save(&self, ask: Ask, path: &Path) -> Result<()> {
        let round = self.round.load(Ordering::Acquire);
        if self.wire.save(ask.clone(), path)? {
            return Ok(());
        }
        self.renewed(round)?;
        if self.wire.save(ask, path)? { Ok(()) } else { Err(Trouble::SignIn) }
    }

    pub fn download(&self, path: &str, to: &Path) -> Result<()> {
        self.save(Ask::get(self.url(path)?), to)
    }

    pub fn html(&self, path: &str) -> Result<Html> {
        Ok(Html::parse_document(&self.send(Ask::get(self.url(path)?))?.text()))
    }

    pub fn json(&self, path: &str) -> Result<Value> {
        self.ask_json(Ask::get(self.url(path)?).json())
    }

    pub(crate) fn ask_json(&self, ask: Ask) -> Result<Value> {
        serde_json::from_slice(&self.send(ask)?.body).map_err(|_| Trouble::odd())
    }

    pub fn sign_out(&self) {
        if let Ok(url) = self.url("/iserv/auth/logout") {
            let _ = self.wire.send(Ask::get(url));
        }
        self.wire.forget();
    }
}
