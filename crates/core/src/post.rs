use crate::address::is_loop;
use crate::site::Site;
use crate::trouble::{Result, Trouble};
use imap::types::Flag;
use imap::{ClientBuilder, Connection, Session, TlsKind};
use imap_proto::NameAttribute;
use lettre::message::header::ContentType;
use lettre::message::{Attachment, Mailbox, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{Message, SmtpTransport, Transport};
use std::path::PathBuf;
use std::time::Duration;
use vibesert_lang::{t, tf};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    Inbox,
    Sent,
    Drafts,
    Trash,
    Junk,
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Folder {
    pub path: String,
    pub name: String,
    pub role: Role,
    pub unread: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Draft {
    pub name: String,
    pub to: String,
    pub cc: String,
    pub bcc: String,
    pub subject: String,
    pub body: String,
    pub files: Vec<PathBuf>,
    pub answers: Option<String>,
}

const USUAL: &[(&str, Role)] =
    &[("INBOX", Role::Inbox), ("Sent", Role::Sent), ("Drafts", Role::Drafts), ("Trash", Role::Trash), ("Spam", Role::Junk)];

pub fn usual() -> Vec<Folder> {
    USUAL.iter().map(|(path, role)| Folder { path: path.to_string(), name: path.to_string(), role: *role, unread: 0 }).collect()
}

fn role(path: &str, marks: &[NameAttribute]) -> Role {
    let marked = marks.iter().find_map(|mark| match mark {
        NameAttribute::Sent => Some(Role::Sent),
        NameAttribute::Drafts => Some(Role::Drafts),
        NameAttribute::Trash => Some(Role::Trash),
        NameAttribute::Junk => Some(Role::Junk),
        _ => None,
    });
    let name = path.strip_prefix("INBOX").map_or(path, |rest| rest.trim_start_matches(['.', '/']));
    marked.unwrap_or(match name.to_lowercase().as_str() {
        "" => Role::Inbox,
        "sent" | "gesendet" => Role::Sent,
        "drafts" | "entwürfe" => Role::Drafts,
        "trash" | "papierkorb" => Role::Trash,
        "spam" | "junk" => Role::Junk,
        _ => Role::Other,
    })
}

pub fn recipients(text: &str, host: &str) -> Result<Vec<Mailbox>> {
    let (mut parts, mut quoted, mut deep) = (vec![String::new()], false, false);
    for letter in text.chars() {
        match letter {
            '"' => quoted = !quoted,
            '<' if !quoted => deep = true,
            '>' if !quoted => deep = false,
            _ => {}
        }
        match letter {
            ',' | ';' | '\n' if !quoted && !deep => parts.push(String::new()),
            _ => parts.last_mut().expect("part").push(letter),
        }
    }
    let parts: Vec<&str> = parts.iter().map(|part| part.trim()).filter(|part| !part.is_empty()).collect();
    if let Some(pair) = parts.windows(2).find(|pair| !pair[0].contains('@') && pair[1].contains('<') && !pair[1].starts_with('"')) {
        return Err(Trouble::said(tf("“{}” is not an e-mail address.", &[&pair[0]])));
    }
    let read = |part: &&str| {
        let whole = if part.contains('@') || part.contains(char::is_whitespace) { part.to_string() } else { format!("{part}@{host}") };
        whole.parse::<Mailbox>().map_err(|_| Trouble::said(tf("“{}” is not an e-mail address.", &[&part])))
    };
    parts.iter().map(read).collect()
}

fn failed(error: impl std::fmt::Display) -> Trouble {
    Trouble::said(tf("The mail server said: {}", &[&error]))
}

pub fn message(draft: &Draft, own: &str, host: &str) -> Result<Message> {
    let from = Mailbox::new(Some(draft.name.clone()).filter(|name| !name.is_empty()), own.parse().map_err(failed)?);
    let (to, cc, bcc) = (recipients(&draft.to, host)?, recipients(&draft.cc, host)?, recipients(&draft.bcc, host)?);
    if to.is_empty() && cc.is_empty() && bcc.is_empty() {
        return Err(Trouble::said(t("Who should get this e-mail?")));
    }
    let mut build = Message::builder().from(from).subject(draft.subject.trim()).message_id(None).keep_bcc();
    build = to.into_iter().fold(build, |build, one| build.to(one));
    build = cc.into_iter().fold(build, |build, one| build.cc(one));
    build = bcc.into_iter().fold(build, |build, one| build.bcc(one));
    if let Some(id) = &draft.answers {
        let id = format!("<{}>", id.trim().trim_matches(['<', '>']));
        build = build.in_reply_to(id.clone()).references(id);
    }
    let text = SinglePart::plain(draft.body.clone());
    if draft.files.is_empty() {
        return build.singlepart(text).map_err(failed);
    }
    let mut parts = MultiPart::mixed().singlepart(text);
    for path in &draft.files {
        let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let data = std::fs::read(path).map_err(|_| Trouble::said(tf("“{}” cannot be read.", &[&name])))?;
        parts = parts.singlepart(Attachment::new(name).body(data, ContentType::parse("application/octet-stream").expect("type")));
    }
    build.multipart(parts).map_err(failed)
}

impl Site {
    fn names(&self) -> [String; 2] {
        [self.keys.user.clone(), self.address()]
    }

    fn imap(&self) -> Result<Session<Connection>> {
        if self.keys.password.is_empty() {
            return Err(Trouble::Password);
        }
        let mut last = None;
        for name in self.names() {
            let client = ClientBuilder::new(self.host(), 993).tls_kind(TlsKind::Native).connect();
            let client = client.map_err(|error| Trouble::Offline(error.to_string()))?;
            match client.login(name, &self.keys.password) {
                Ok(session) => return Ok(session),
                Err((error, _)) => last = Some(failed(error)),
            }
        }
        Err(last.unwrap_or_else(Trouble::odd))
    }

    pub fn mail_folders(&self) -> Result<Vec<Folder>> {
        if is_loop(&self.base) {
            return Ok(usual());
        }
        let mut session = self.imap()?;
        let names = session.list(None, Some("*")).map_err(failed)?;
        let mut folders = Vec::new();
        for name in names.iter().filter(|name| !name.attributes().contains(&NameAttribute::NoSelect)) {
            let path = utf7_imap::decode_utf7_imap(name.name().to_string());
            let mark = name.delimiter().unwrap_or("/").to_string();
            let unread = session.status(name.name(), "(UNSEEN)").ok().and_then(|state| state.unseen).unwrap_or(0);
            let short = path.rsplit(mark.as_str()).next().unwrap_or(&path).to_string();
            folders.push(Folder { role: role(&path, name.attributes()), name: short, path, unread });
        }
        let _ = session.logout();
        folders.sort_by_key(|folder| (folder.role as u8, folder.path.to_lowercase()));
        if folders.is_empty() { Err(Trouble::odd()) } else { Ok(folders) }
    }

    pub fn move_letter(&self, folder: &str, uid: i64, to: &str) -> Result<()> {
        let mut session = self.imap()?;
        session.select(utf7_imap::encode_utf7_imap(folder.to_string())).map_err(failed)?;
        session.uid_mv(uid.to_string(), utf7_imap::encode_utf7_imap(to.to_string())).map_err(failed)?;
        let _ = session.logout();
        Ok(())
    }

    pub fn post(&self, draft: &Draft) -> Result<bool> {
        if self.keys.password.is_empty() {
            return Err(Trouble::Password);
        }
        let message = message(draft, &self.address(), self.host())?;
        if is_loop(&self.base) {
            let mut ask = crate::wire::Ask::get(self.url("/fake/post")?);
            (ask.method, ask.body) = ("POST", Some(("message/rfc822", message.formatted())));
            return self.send(ask).map(|_| true);
        }
        let bare = without_bcc(&message.formatted());
        let mut last = None;
        for (starts, name) in [true, false].into_iter().flat_map(|starts| self.names().map(|name| (starts, name))) {
            let build = if starts { SmtpTransport::starttls_relay(self.host()) } else { SmtpTransport::relay(self.host()) };
            let keys = Credentials::new(name, self.keys.password.clone());
            let server = build.map_err(failed)?.credentials(keys).timeout(Some(Duration::from_secs(25))).build();
            match server.test_connection() {
                Ok(true) => {
                    server.send_raw(message.envelope(), &bare).map_err(failed)?;
                    return Ok(self.keep_copy(&message.formatted()).is_ok());
                }
                Ok(false) => last = Some(Trouble::odd()),
                Err(error) => last = Some(failed(error)),
            }
        }
        Err(last.unwrap_or_else(Trouble::odd))
    }

    fn keep_copy(&self, message: &[u8]) -> Result<()> {
        let folder = self.mail_folders()?.into_iter().find(|folder| folder.role == Role::Sent).ok_or(Trouble::Missing)?;
        let mut session = self.imap()?;
        session.append(&utf7_imap::encode_utf7_imap(folder.path), message).flag(Flag::Seen).finish().map_err(failed)?;
        let _ = session.logout();
        Ok(())
    }
}

pub fn without_bcc(message: &[u8]) -> Vec<u8> {
    let end = message.windows(4).position(|part| part == b"\r\n\r\n").map_or(message.len(), |at| at + 2);
    let (mut out, mut skip) = (Vec::with_capacity(message.len()), false);
    for line in message[..end].split_inclusive(|byte| *byte == b'\n') {
        skip = if line.starts_with(b" ") || line.starts_with(b"\t") { skip } else { line.len() > 4 && line[..4].eq_ignore_ascii_case(b"bcc:") };
        if !skip {
            out.extend_from_slice(line);
        }
    }
    out.extend_from_slice(&message[end..]);
    out
}
