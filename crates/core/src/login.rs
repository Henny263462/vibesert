use crate::form::{Form, refresh};
use crate::page::first_text;
use crate::site::{Keys, Site};
use crate::trouble::{Result, Trouble};
use crate::wire::{Ask, Wire, bounced};
use scraper::Html;
use url::Url;
use vibesert_lang::t;

const TURNS: usize = 8;

pub enum Step {
    Done(Site),
    Code(Box<Wait>),
}

pub struct Wait {
    wire: Wire,
    base: Url,
    keys: Keys,
    form: Form,
    pub note: Option<String>,
}

pub(crate) struct Stop {
    pub url: Url,
    pub html: Html,
}

enum End {
    In,
    Code(Form, Option<String>),
}

pub(crate) fn walk(wire: &Wire, mut ask: Ask) -> Result<Stop> {
    for _ in 0..TURNS {
        let answer = wire.send(ask)?;
        if answer.status >= 400 && answer.status != 401 && answer.status != 422 {
            answer.checked()?;
            return Err(Trouble::odd());
        }
        let html = Html::parse_document(&answer.text());
        let home = answer.url.host_str().map(str::to_string);
        if let Some(next) =
            refresh(&html, &answer.url).filter(|next| next.host_str().map(str::to_string) == home && next.scheme() == answer.url.scheme())
        {
            ask = Ask::get(next);
            continue;
        }
        if let Some(form) = Form::all(&html, &answer.url).into_iter().find(Form::sends_itself) {
            if form.action.host_str().map(str::to_string) != home {
                return Err(Trouble::odd());
            }
            ask = form.ask();
            continue;
        }
        return Ok(Stop { url: answer.url, html });
    }
    Err(Trouble::said(t("IServ keeps sending us in circles.")))
}

fn judge(stop: Stop) -> Result<End> {
    if !stop.url.path().starts_with("/iserv/auth/") && !bounced(&stop.url) {
        return Ok(End::In);
    }
    let said = first_text(&stop.html, ".alert-danger, .alert-error, .text-danger, [data-type='error'], .alert");
    let forms = Form::all(&stop.html, &stop.url);
    if forms.iter().any(|form| form.has("_password")) {
        return Err(Trouble::said(said.unwrap_or_else(|| t("The user name or password is wrong.").into())));
    }
    match forms.into_iter().find(|form| form.code_field().is_some()) {
        Some(form) => Ok(End::Code(form, said)),
        None => Err(Trouble::said(said.unwrap_or_else(|| t("IServ did not finish signing you in.").into()))),
    }
}

fn enter(wire: &Wire, base: &Url, keys: &Keys) -> Result<End> {
    let start = walk(wire, Ask::get(base.join("/iserv/").map_err(|_| Trouble::odd())?)).map_err(|trouble| match trouble {
        Trouble::Missing => Trouble::said(t("There is no IServ at this address.")),
        other => other,
    })?;
    if !bounced(&start.url) {
        let known = start.url.path().starts_with("/iserv");
        return if known { Ok(End::In) } else { Err(Trouble::said(t("There is no IServ at this address."))) };
    }
    let form = Form::all(&start.html, &start.url).into_iter().find(|form| form.has("_username") && form.has("_password"));
    let mut form = form.ok_or_else(|| Trouble::said(t("The sign-in page of this IServ looks different than expected.")))?;
    if form.action.host_str() != base.host_str() || form.action.scheme() != base.scheme() {
        return Err(Trouble::said(t("The sign-in page of this IServ looks different than expected.")));
    }
    form.posts = true;
    form.set("_username", &keys.user);
    form.set("_password", &keys.password);
    form.set("_remember_me", "on");
    judge(walk(wire, form.ask())?)
}

pub fn sign_in(base: Url, user: &str, password: &str) -> Result<Step> {
    let user = user.trim().to_lowercase();
    let user = user.split('@').next().unwrap_or_default().to_string();
    if user.is_empty() || password.is_empty() {
        return Err(Trouble::said(t("Enter your user name and password.")));
    }
    let (wire, keys) = (Wire::new(), Keys { user, password: password.into() });
    Ok(match enter(&wire, &base, &keys)? {
        End::In => Step::Done(Site::new(base, wire, keys)),
        End::Code(form, note) => Step::Code(Box::new(Wait { wire, base, keys, form, note })),
    })
}

impl Wait {
    pub fn answer(mut self: Box<Self>, code: &str) -> Result<Step> {
        let code: String = code.chars().filter(|letter| !letter.is_whitespace()).collect();
        let name = self.form.code_field().ok_or_else(Trouble::odd)?.name.clone();
        self.form.set(&name, &code);
        Ok(match judge(walk(&self.wire, self.form.ask())?)? {
            End::In => Step::Done(Site::new(self.base, self.wire, self.keys)),
            End::Code(form, note) => {
                let note = note.or_else(|| Some(t("That code is not right.").into()));
                Step::Code(Box::new(Self { form, note, ..*self }))
            }
        })
    }
}

pub(crate) fn renew(wire: &Wire, base: &Url, keys: &Keys) -> Result<()> {
    if keys.password.is_empty() {
        let stop = walk(wire, Ask::get(base.join("/iserv/").map_err(|_| Trouble::odd())?))?;
        return if bounced(&stop.url) { Err(Trouble::SignIn) } else { Ok(()) };
    }
    match enter(wire, base, keys) {
        Ok(End::In) => Ok(()),
        Err(Trouble::Offline(text)) => Err(Trouble::Offline(text)),
        _ => Err(Trouble::SignIn),
    }
}
