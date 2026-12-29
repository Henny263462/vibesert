use super::covers::{Menu, Row};
use super::write::Write;
use super::{Said, Speaks};
use crate::hub::hub;
use crate::theme::colors;
use crate::work::{Load, fetch};
use gpui::{App, Context, Entity, EventEmitter, Pixels, Point, Subscription, Window, div, prelude::*, px};
use std::rc::Rc;
use vibesert_core::mail::{Letter, Letters, Opened};
use vibesert_core::post::{Folder, Role, usual};
use vibesert_lang::{t, tf};

pub const STEP: usize = 50;

pub struct Post {
    pub(super) folders: Load<Vec<Folder>>,
    pub(super) folder: String,
    pub(super) list: Load<Letters>,
    pub(super) more: Option<gpui::Task<()>>,
    pub(super) uid: Option<i64>,
    pub(super) opened: Load<Opened>,
    pub(super) write: Option<(Entity<Write>, Vec<Subscription>)>,
    _watch: Subscription,
}

impl EventEmitter<Said> for Post {}

pub fn folder_name(folder: &Folder) -> String {
    match folder.role {
        Role::Inbox => t("Inbox").into(),
        Role::Sent => t("Sent").into(),
        Role::Drafts => t("Drafts").into(),
        Role::Trash => t("Trash").into(),
        Role::Junk => t("Spam").into(),
        Role::Other => folder.name.clone(),
    }
}

pub fn folder_sign(role: Role) -> &'static str {
    match role {
        Role::Inbox => "mail",
        Role::Sent => "send",
        Role::Drafts => "edit",
        Role::Trash => "trash",
        Role::Junk => "warn",
        Role::Other => "folder",
    }
}

impl Post {
    pub fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        let watch = cx.observe(&hub(cx), |post, hub, cx| {
            let inbox = hub.read(cx).inbox.data.clone();
            if let Some(inbox) = inbox.filter(|_| post.folder == "INBOX" && !post.list.is_busy()) {
                let old = post.list.data.as_ref().map_or(0, |list| list.items.len());
                if old <= STEP {
                    post.list.data = Some(inbox);
                }
                cx.notify();
            }
        });
        Self {
            folders: Load::default(),
            folder: "INBOX".into(),
            list: Load::default(),
            more: None,
            uid: None,
            opened: Load::default(),
            write: None,
            _watch: watch,
        }
    }

    pub fn show(&mut self, uid: Option<i64>, cx: &mut Context<Self>) {
        if self.folders.data.is_none() && !self.folders.is_busy() {
            self.look_folders(cx);
        }
        if uid.is_some() && self.folder != "INBOX" {
            self.pick("INBOX".into(), cx);
        } else if self.list.data.is_none() {
            self.list.data = hub(cx).read(cx).inbox.data.clone();
            self.look(cx);
        }
        if let Some(uid) = uid {
            self.open(uid, cx);
        }
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.look_folders(cx);
        self.look(cx);
    }

    fn look_folders(&mut self, cx: &mut Context<Self>) {
        let Some(site) = Self::working(cx) else { return };
        self.folders.task = Some(fetch(cx, move || site.mail_folders(), |post, result, _| post.folders.end(result)));
    }

    pub(super) fn look(&mut self, cx: &mut Context<Self>) {
        let Some(site) = Self::working(cx) else { return };
        let (folder, asked) = (self.folder.clone(), self.folder.clone());
        self.more = None;
        self.list.task = Some(fetch(
            cx,
            move || site.letters(&folder, 0, STEP),
            move |post, result, cx| {
                if post.folder == asked {
                    hub(cx).update(cx, |hub, cx| hub.hear(&result, cx));
                    post.list.end(result);
                    post.tell(cx);
                }
            },
        ));
        cx.notify();
    }

    pub(super) fn look_more(&mut self, cx: &mut Context<Self>) {
        let (Some(site), None) = (Self::working(cx), &self.more) else { return };
        let (folder, asked) = (self.folder.clone(), self.folder.clone());
        let from = self.list.data.as_ref().map_or(0, |list| list.items.len());
        self.more = Some(fetch(
            cx,
            move || site.letters(&folder, from, STEP),
            move |post, result, cx| {
                post.more = None;
                match result {
                    Ok(new) if post.folder == asked => {
                        if let Some(list) = &mut post.list.data {
                            list.total = new.total;
                            let fresh: Vec<_> = new.items.into_iter().filter(|new| !list.items.iter().any(|old| old.uid == new.uid)).collect();
                            list.items.extend(fresh);
                        }
                    }
                    Ok(_) => {}
                    Err(trouble) => Self::bad(cx, &trouble),
                }
            },
        ));
        cx.notify();
    }

    pub(super) fn pick(&mut self, folder: String, cx: &mut Context<Self>) {
        if self.folder != folder {
            (self.folder, self.list, self.uid, self.opened) = (folder, Load::default(), None, Load::default());
        }
        self.look(cx);
    }

    pub(super) fn open(&mut self, uid: i64, cx: &mut Context<Self>) {
        let Some(site) = Self::working(cx) else { return };
        let folder = self.folder.clone();
        let unread = self.find(uid).is_none_or(|letter| !letter.read);
        (self.uid, self.opened) = (Some(uid), Load::default());
        self.opened.task = Some(fetch(
            cx,
            move || site.letter(&folder, uid),
            move |post, result, cx| {
                let good = result.is_ok();
                post.opened.end(result);
                if good && unread {
                    post.mark(uid, true, cx);
                }
            },
        ));
        cx.notify();
    }

    fn tell(&self, cx: &mut Context<Self>) {
        let Some(mut list) = self.list.data.clone().filter(|_| self.folder == "INBOX") else { return };
        list.items.truncate(STEP);
        hub(cx).update(cx, |hub, cx| {
            hub.inbox.data = Some(list);
            cx.notify();
        });
    }

    fn find(&mut self, uid: i64) -> Option<&mut Letter> {
        self.list.data.as_mut()?.items.iter_mut().find(|letter| letter.uid == uid)
    }

    pub(super) fn mark(&mut self, uid: i64, read: bool, cx: &mut Context<Self>) {
        let Some(site) = Self::working(cx) else { return };
        if let Some(letter) = self.find(uid) {
            letter.read = read;
        }
        self.tell(cx);
        let folder = self.folder.clone();
        fetch(
            cx,
            move || site.mark_read(&folder, uid, read),
            |post, result, cx| match result {
                Ok(()) => hub(cx).update(cx, |hub, cx| hub.look_badges(cx)),
                Err(trouble) => {
                    Self::bad(cx, &trouble);
                    post.look(cx);
                }
            },
        )
        .detach();
        cx.notify();
    }

    pub(super) fn star(&mut self, uid: i64, cx: &mut Context<Self>) {
        let Some(site) = Self::working(cx) else { return };
        let Some(letter) = self.find(uid) else { return };
        letter.star ^= true;
        let (on, folder) = (letter.star, self.folder.clone());
        self.tell(cx);
        fetch(
            cx,
            move || site.mark_star(&folder, uid, on),
            |post, result, cx| {
                if let Err(trouble) = result {
                    Self::bad(cx, &trouble);
                    post.look(cx);
                }
            },
        )
        .detach();
        cx.notify();
    }

    pub(super) fn all_folders(&self) -> Vec<Folder> {
        self.folders.data.clone().unwrap_or_else(usual)
    }

    pub(super) fn put_into(&mut self, uid: i64, to: Folder, cx: &mut Context<Self>) {
        let Some(site) = Self::working(cx) else { return };
        let (folder, path) = (self.folder.clone(), to.path.clone());
        fetch(
            cx,
            move || site.move_letter(&folder, uid, &path),
            move |post, result, cx| match result {
                Ok(()) => {
                    Self::note(cx, tf("Moved to “{}”.", &[&folder_name(&to)]));
                    if let Some(list) = &mut post.list.data {
                        list.items.retain(|letter| letter.uid != uid);
                    }
                    post.tell(cx);
                    if post.uid == Some(uid) {
                        (post.uid, post.opened) = (None, Load::default());
                    }
                    post.look(cx);
                }
                Err(trouble) => Self::bad(cx, &trouble),
            },
        )
        .detach();
    }

    pub(super) fn letter_menu(&mut self, uid: i64, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(letter) = self.find(uid).cloned() else { return };
        let weak = cx.weak_entity();
        let act = |change: Rc<dyn Fn(&mut Self, &mut Context<Self>)>| {
            let weak = weak.clone();
            move |_: &mut Window, cx: &mut App| {
                let _ = weak.update(cx, |post, cx| change(post, cx));
            }
        };
        let read = if letter.read { t("Mark as unread") } else { t("Mark as read") };
        let star = if letter.star { t("Remove star") } else { t("Add star") };
        let mut rows = vec![
            Row::new("reads", read, act(Rc::new(move |post, cx| post.mark(uid, !letter.read, cx)))),
            Row::new("star", star, act(Rc::new(move |post, cx| post.star(uid, cx)))),
        ];
        for folder in self.all_folders().into_iter().filter(|folder| folder.path != self.folder && ![Role::Drafts, Role::Sent].contains(&folder.role))
        {
            let title = tf("Move to “{}”", &[&folder_name(&folder)]);
            rows.push(Row::new(folder_sign(folder.role), title, act(Rc::new(move |post, cx| post.put_into(uid, folder.clone(), cx)))));
        }
        cx.emit(Said::Menu(Menu { at, rows }));
    }
}

impl Render for Post {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let right = match &self.write {
            Some((write, _)) => div().size_full().child(write.clone()),
            None => self.reader(&c, cx),
        };
        div().size_full().flex().child(self.letters(&c, cx)).child(div().flex_1().min_w(px(0.)).h_full().child(right))
    }
}
