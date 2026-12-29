use crate::saved::session;
use crate::shelf::shelf;
use crate::work::{Load, fetch};
use gpui::{App, AppContext, Context, Entity, EventEmitter, Global, Task};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use vibesert_core::calendar::Event;
use vibesert_core::mail::Letters;
use vibesert_core::modules::Home;
use vibesert_core::news::News;
use vibesert_core::notes::Note;
use vibesert_core::person::Me;
use vibesert_core::tasks::Task as Job;
use vibesert_core::{Result, Site, Trouble};

const EVERY: Duration = Duration::from_secs(150);

#[derive(Default)]
pub struct Hub {
    pub site: Option<Arc<Site>>,
    pub me: Load<Me>,
    pub home: Load<Home>,
    pub badges: Load<HashMap<String, i64>>,
    pub notes: Load<Vec<Note>>,
    pub tasks: Load<Vec<Job>>,
    pub inbox: Load<Letters>,
    pub events: Load<Vec<Event>>,
    pub news: Load<Vec<News>>,
    turning: Option<Task<()>>,
}

pub enum Turn {
    In,
    Out(Option<String>),
}

impl EventEmitter<Turn> for Hub {}

struct Place(Entity<Hub>);

impl Global for Place {}

pub fn shown_host(host: &str) -> String {
    if cfg!(feature = "drive") { "meine-schule.de".into() } else { host.into() }
}

pub fn hub(cx: &App) -> Entity<Hub> {
    cx.global::<Place>().0.clone()
}

pub fn site(cx: &App) -> Option<Arc<Site>> {
    hub(cx).read(cx).site.clone()
}

macro_rules! refresh {
    ($hub:ident, $cx:ident, $part:ident, $work:expr) => {
        if let Some(site) = $hub.site.clone().filter(|_| !$hub.$part.is_busy()) {
            let own = site.clone();
            let task = fetch(
                $cx,
                move || $work(&site),
                move |hub: &mut Hub, result, cx| {
                    if !hub.site.as_ref().is_some_and(|site| Arc::ptr_eq(site, &own)) {
                        return;
                    }
                    hub.hear(&result, cx);
                    hub.$part.end(result);
                },
            );
            $hub.$part.task = Some(task);
        }
    };
}

impl Hub {
    pub fn install(cx: &mut App) {
        let entity = cx.new(|_| Self::default());
        cx.set_global(Place(entity.clone()));
        if let Some(site) = Site::load(&session()) {
            entity.update(cx, |hub, cx| hub.enter(site, cx));
        }
    }

    pub fn enter(&mut self, site: Site, cx: &mut Context<Self>) {
        *self = Self { site: Some(Arc::new(site)), ..Self::default() };
        self.refresh(cx);
        self.turning = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(EVERY).await;
                if this.update(cx, |hub, cx| hub.refresh(cx)).is_err() {
                    return;
                }
            }
        }));
        cx.emit(Turn::In);
        cx.notify();
    }

    pub fn is_busy(&self) -> bool {
        self.home.is_busy() || self.tasks.is_busy() || self.inbox.is_busy() || self.notes.is_busy() || self.events.is_busy()
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.me.data.is_none() {
            refresh!(self, cx, me, Site::me);
        }
        refresh!(self, cx, home, Site::home);
        refresh!(self, cx, badges, Site::badges);
        refresh!(self, cx, tasks, |site: &Site| site.tasks(false));
        refresh!(self, cx, inbox, |site: &Site| site.letters("INBOX", 0, 50));
        refresh!(self, cx, events, Site::upcoming);
        refresh!(self, cx, news, Site::news);
        self.look_notes(cx);
        cx.notify();
    }

    pub fn look_notes(&mut self, cx: &mut Context<Self>) {
        refresh!(self, cx, notes, Site::notes);
    }

    pub fn look_badges(&mut self, cx: &mut Context<Self>) {
        refresh!(self, cx, badges, Site::badges);
    }

    pub fn hear<T>(&mut self, result: &Result<T>, cx: &mut Context<Self>) {
        match result {
            Err(Trouble::SignIn) => self.leave(Some(Trouble::SignIn.to_string()), cx),
            Ok(_) if shelf(cx).read(cx).saved.stay && self.home.is_busy() => self.keep(),
            _ => {}
        }
    }

    pub fn keep(&self) {
        if let Some(site) = self.site.clone() {
            std::thread::spawn(move || site.store(&session()));
        }
    }

    pub fn leave(&mut self, note: Option<String>, cx: &mut Context<Self>) {
        if self.site.is_some() {
            *self = Self::default();
            cx.emit(Turn::Out(note));
            cx.notify();
        }
    }

    pub fn sign_out(&mut self, cx: &mut Context<Self>) {
        let _ = std::fs::remove_file(session());
        if let Some(site) = self.site.clone() {
            std::thread::spawn(move || {
                site.sign_out();
                let _ = std::fs::remove_file(session());
            });
        }
        self.leave(None, cx);
    }

    pub fn badge(&self, key: &str) -> i64 {
        self.badges.data.as_ref().and_then(|badges| badges.get(key)).copied().unwrap_or(0)
    }

    pub fn name(&self) -> String {
        let user = self.site.as_ref().map(|site| site.user().to_string()).unwrap_or_default();
        let known = self.me.data.as_ref().and_then(|me| me.name.clone()).or_else(|| self.home.data.as_ref()?.name.clone());
        known.unwrap_or_else(|| {
            let big = |word: &str| word.chars().take(1).flat_map(char::to_uppercase).chain(word.chars().skip(1)).collect::<String>();
            user.split('.').map(big).collect::<Vec<_>>().join(" ")
        })
    }
}
