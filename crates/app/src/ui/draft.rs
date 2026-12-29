use super::covers::Question;
use super::mail::Post;
use super::write::Write;
use super::{Said, Speaks};
use gpui::{App, Context, Window, prelude::*};
use std::rc::Rc;
use vibesert_core::mail::Contact;
use vibesert_core::post::Draft;
use vibesert_lang::{t, tf};

pub fn discard(act: impl Fn(&mut Window, &mut App) + 'static) -> Question {
    let text = t("What you have written will be lost.");
    Question { title: t("Discard this e-mail?").into(), text: text.into(), yes: t("Discard").into(), act: Rc::new(act) }
}

impl Post {
    pub fn is_writing(&self, cx: &App) -> bool {
        self.write.as_ref().is_some_and(|(write, _)| write.read(cx).is_touched(cx))
    }

    pub(super) fn answer(&mut self, all: bool, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(opened), Some(site)) = (&self.opened.data, Self::working(cx)) else { return };
        let (letter, own) = (&opened.letter, site.address().to_lowercase());
        let join = |list: &[Contact]| list.iter().map(Contact::whole).collect::<Vec<_>>().join(", ");
        let others: Vec<Contact> = letter.to.iter().chain(&letter.cc).filter(|one| one.mail.to_lowercase() != own).cloned().collect();
        let when = letter.when.map(crate::days::full).unwrap_or_default();
        let who = letter.from.first().map(Contact::shown).unwrap_or_default();
        let old: Vec<String> =
            opened.body.iter().flat_map(|para| para.text().lines().map(|line| format!("> {line}")).chain([">".into()]).collect::<Vec<_>>()).collect();
        let draft = Draft {
            to: join(if letter.reply.is_empty() { &letter.from } else { &letter.reply }),
            cc: if all { join(&others) } else { String::new() },
            subject: if letter.subject.to_lowercase().starts_with("re:") { letter.subject.clone() } else { format!("Re: {}", letter.subject) },
            body: format!("\n\n{}\n{}", tf("{} wrote ({}):", &[&who, &when]), old.join("\n").trim_end_matches(">").trim_end()),
            answers: letter.id.clone(),
            ..Draft::default()
        };
        self.compose(draft, window, cx);
    }

    pub fn compose(&mut self, draft: Draft, window: &mut Window, cx: &mut Context<Self>) {
        if self.write.is_some() {
            return;
        }
        let write = cx.new(|cx| Write::new(draft, window, cx));
        let watch = vec![cx.subscribe(&write, |post, write, said: &super::write::Done, cx| match said {
            super::write::Done::Sent(copied) => {
                post.write = None;
                Self::note(cx, if *copied { t("Sent.") } else { t("Sent, but no copy could be put into “Sent”.") });
                cx.notify();
            }
            super::write::Done::Trouble(trouble) => Self::bad(cx, trouble),
            super::write::Done::Close if write.read(cx).is_touched(cx) => {
                let weak = cx.weak_entity();
                cx.emit(Said::Ask(discard(move |_, cx| {
                    let _ = weak.update(cx, |post, cx| {
                        post.write = None;
                        cx.notify();
                    });
                })));
            }
            super::write::Done::Close => {
                post.write = None;
                cx.notify();
            }
        })];
        self.write = Some((write, watch));
        cx.notify();
    }
}
