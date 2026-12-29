mod bar;
mod calendar;
mod covers;
mod desk;
mod draft;
mod files;
mod login;
mod looks;
mod mail;
mod mails;
mod news;
mod rich;
mod settings;
mod side;
mod start;
mod tasks;
mod updates;
mod widgets;
pub mod window;
mod write;

use crate::hub::site;
use crate::keep;
use crate::work::fetch;
use covers::{Menu, Question};
use gpui::{Context, EventEmitter, Task};
use std::path::PathBuf;
use std::sync::Arc;
use vibesert_core::{Result, Site, Trouble};
use vibesert_lang::{t, tf};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    Start,
    Tasks,
    Mail,
    Files,
    Calendar,
    News,
}

pub enum Said {
    Note(String),
    Bad(String),
    Go(Place, Option<String>),
    Web(String),
    Menu(Menu),
    Ask(Question),
}

pub trait Speaks: EventEmitter<Said> + Sized + 'static {
    fn note(cx: &mut Context<Self>, text: impl Into<String>) {
        cx.emit(Said::Note(text.into()));
    }

    fn bad(cx: &mut Context<Self>, trouble: &Trouble) {
        match trouble {
            Trouble::SignIn => crate::hub::hub(cx).update(cx, |hub, cx| hub.leave(Some(Trouble::SignIn.to_string()), cx)),
            other => cx.emit(Said::Bad(other.to_string())),
        }
    }

    fn download(cx: &mut Context<Self>, name: &str, work: impl FnOnce(&Site, &std::path::Path) -> Result<()> + Send + 'static) -> Task<()> {
        let Some(site) = site(cx) else { return Task::ready(()) };
        let name = name.to_string();
        let get = move || -> Result<PathBuf> {
            let folder = keep::downloads();
            std::fs::create_dir_all(&folder)?;
            let path = keep::free(&folder, &name);
            work(&site, &path)?;
            Ok(path)
        };
        fetch(cx, get, |_, result, cx| match result {
            Ok(path) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                Self::note(cx, tf("“{}” is in your downloads.", &[&name]));
                if std::env::var_os("VIBESERT_HOME").is_none() {
                    if keep::opens(&path) { cx.open_with_system(&path) } else { cx.reveal_path(&path) }
                }
            }
            Err(trouble) => Self::bad(cx, &trouble),
        })
    }

    fn working(cx: &mut Context<Self>) -> Option<Arc<Site>> {
        let site = site(cx);
        if site.is_none() {
            cx.emit(Said::Bad(t("Please sign in first.").into()));
        }
        site
    }
}

impl<T: EventEmitter<Said> + Sized + 'static> Speaks for T {}
