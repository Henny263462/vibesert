use super::{Back, CODE, Call, PASSWORD, State, USER, away, code, data, json, page};
use crate::wire::decoded;
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD};
use serde_json::json;

const AUTH: &str = "/iserv/auth/auth?client_id=iserv&redirect_uri=/iserv/app/authentication/redirect&response_type=code";

fn login(note: &str) -> Back {
    page(format!(
        "<div class='login'>{note}<form method='post'><input type='hidden' name='_csrf_token' value='csrf-123'><input name='_username'>\
         <input type='password' name='_password'><input type='checkbox' name='_remember_me'><button>Anmelden</button></form></div>"
    ))
}

fn second(note: &str) -> Back {
    page(format!(
        "{note}<form method='post' action='/iserv/auth/2fa'><input type='hidden' name='_token' value='t'><label>Code</label>\
         <input type='text' name='_auth_code' autocomplete='one-time-code'></form>"
    ))
}

fn welcome() -> Back {
    page("<meta http-equiv='refresh' content='0;url=/iserv/app/authentication/redirect?code=AUTHCODE&amp;state=1'>Sie sind eingeloggt")
        .head("Set-Cookie", "IServAuthSID=auth; Path=/; Max-Age=86400")
}

pub fn answer(call: &Call, state: &mut State) -> Back {
    let path = call.url.path().to_string();
    let cookies = call.head("cookie").to_string();
    if path.starts_with("/webdav/") {
        return dav(call, &path, state);
    }
    match (call.method.as_str(), path.as_str()) {
        ("GET", "/iserv/auth/login") => return login(""),
        ("POST", "/iserv/auth/login") => {
            let form = call.form();
            let is = |name: &str, value: &str| form.get(name).is_some_and(|own| own == value);
            let good = is("_username", USER) && is("_password", PASSWORD) && is("_csrf_token", "csrf-123") && is("_remember_me", "on");
            if !good || call.url.query().is_none() {
                return login("<div class='alert alert-danger'>Anmeldung fehlgeschlagen!</div>");
            }
            return if state.second { away("/iserv/auth/2fa") } else { welcome() };
        }
        ("GET", "/iserv/auth/2fa") => return second(""),
        ("POST", "/iserv/auth/2fa") => {
            return if call.form().get("_auth_code").is_some_and(|code| code == CODE) { welcome() } else { second("") };
        }
        ("GET", "/iserv/auth/auth") => {
            return if cookies.contains("IServAuthSID=auth") { welcome() } else { away("/iserv/auth/login?_target_path=x") };
        }
        ("GET", "/iserv/auth/logout") => return away("/iserv/auth/login").head("Set-Cookie", "IServAuthSID=; Path=/; Max-Age=0"),
        ("GET", "/iserv/app/authentication/redirect") if call.url.query().is_some_and(|query| query.contains("code=AUTHCODE")) => {
            state.session += 1;
            return away("/iserv/").head("Set-Cookie", format!("IServSession=s{}; Path=/; HttpOnly", state.session));
        }
        _ => {}
    }
    if !path.starts_with("/iserv/") && path != "/fake/post" {
        return code(404);
    }
    if !cookies.split("; ").any(|cookie| cookie == format!("IServSession=s{}", state.session)) {
        return if call.head("accept").contains("html") { away(AUTH) } else { code(401) };
    }
    inside(call, &path, state)
}

fn inside(call: &Call, path: &str, state: &mut State) -> Back {
    let query = |name: &str| call.url.query_pairs().find(|(key, _)| key == name).map(|(_, value)| value.into_owned()).unwrap_or_default();
    match (call.method.as_str(), path) {
        ("GET", "/iserv/") => page(data::home()),
        ("GET", "/iserv/app/navigation/badges") => {
            let unread = data::letters().iter().filter(|letter| !state.read.contains(&letter.uid)).count();
            json(json!({ "mail": unread, "exercise": "1", "messenger": { "count": 0 } }))
        }
        ("GET", "/iserv/user/api/notifications") => json(data::notes(state.quiet)),
        ("POST", _) if path.starts_with("/iserv/notification/api/v1/notifications/") => {
            state.quiet = true;
            json(json!({ "status": "success" }))
        }
        ("GET", "/iserv/account/my") => page("<div id='user-account'><h2>Max Muster</h2><a href='mailto:max.muster@schule.example'>Mail</a></div>"),
        ("GET", "/iserv/exercise") => page(data::tasks(false)),
        ("GET", "/iserv/exercise/past/exercise") => page(data::tasks(true)),
        ("GET", _) if path.starts_with("/iserv/exercise/show/") => page(data::task(path)),
        ("GET", _) if path.starts_with("/iserv/fs/") => Back { status: 200, heads: Vec::new(), body: b"Aufgabe 1: Lies das Gedicht.".to_vec() }
            .head("Content-Disposition", "attachment; filename=\"x.txt\"; filename*=UTF-8''Arbeitsblatt%20%C3%9C1.txt"),
        ("GET", "/iserv/news") => page(data::news()),
        ("GET", _) if path.starts_with("/iserv/news/show/") => page(data::story()),
        ("GET", "/iserv/calendar/api/upcoming") => json(json!({ "events": data::events() })),
        ("GET", "/iserv/calendar/api/eventsources") => json(json!([
            { "id": "/max.muster/home", "label": "Mein Kalender", "color": "#2f7de1", "url": "/iserv/calendar/feed/calendar?cal=home" },
            { "id": "broken", "label": "Kaputt", "url": "/iserv/calendar/feed/broken" }
        ])),
        ("GET", "/iserv/calendar/feed/calendar") if query("cal") == "home" => json(data::events()),
        ("GET", "/iserv/core/autocomplete/api") => json(json!([
            { "label": "Maria Beispiel", "value": "maria.beispiel@schule.example" }, { "label": "Marius Probe", "value": "marius.probe@schule.example" }
        ])),
        ("POST", "/fake/post") => {
            state.sent.push(String::from_utf8_lossy(&call.body).into_owned());
            json(json!({}))
        }
        _ if path.starts_with("/iserv/mail/api/v2/account/") && call.head("x-iserv-csrf-protection") == "yes pls" => mail(call, path, &query, state),
        _ => code(404),
    }
}

fn mail(call: &Call, path: &str, query: &dyn Fn(&str) -> String, state: &mut State) -> Back {
    let parts: Vec<String> = path.trim_start_matches("/iserv/mail/api/v2/account/").split('/').map(decoded).collect();
    if parts[0] != "max.muster@schule.example" {
        return code(403);
    }
    let folder = |text: &str| STANDARD_NO_PAD.decode(text).ok().and_then(|name| String::from_utf8(name).ok()).unwrap_or_default();
    match parts.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [_, "message"] => {
            let all = if folder(&query("mailbox[]")) == "INBOX" { data::letters() } else { Vec::new() };
            let (from, count) = (query("offset").parse().unwrap_or(0), query("limit").parse().unwrap_or(50));
            let items: Vec<_> = all.iter().skip(from).take(count).map(|letter| letter.envelope(state)).collect();
            json(json!({ "items": items, "offset": from, "total": all.len(), "all": all.len() }))
        }
        [_, "mailbox", _, "message", uid] => {
            let uid: i64 = uid.parse().unwrap_or(0);
            let Some(letter) = data::letters().into_iter().find(|letter| letter.uid == uid) else { return code(404) };
            if call.method == "PATCH" {
                let change: serde_json::Value = serde_json::from_slice(&call.body).unwrap_or_default();
                let (add, text) = (change["flags"]["add"].is_array(), change.to_string());
                let list = if text.contains("Seen") { &mut state.read } else { &mut state.starred };
                list.retain(|old| *old != uid);
                if add {
                    list.push(uid);
                }
                return json(json!({}));
            }
            json(json!({
                "envelope": letter.envelope(state),
                "content": { "rich": [{ "type": "text/html", "content": STANDARD.encode(letter.html) }], "plain": [] },
                "attachments": letter.files.iter().map(|name| json!({ "data": { "filename": name, "size": 20 }, "attachmentUrl": "/iserv/fs/mail/1" })).collect::<Vec<_>>(),
            }))
        }
        _ => code(404),
    }
}

fn dav(call: &Call, path: &str, state: &mut State) -> Back {
    if call.head("authorization") != format!("Basic {}", STANDARD.encode(format!("{USER}:{PASSWORD}"))) {
        return code(401);
    }
    let name = decoded(path);
    let at = state.files.iter().position(|(old, _)| old.trim_end_matches('/') == name.trim_end_matches('/'));
    match (call.method.as_str(), at) {
        ("PROPFIND", Some(_)) => Back { body: data::listing(&name, &state.files).into_bytes(), ..code(207) },
        ("GET", Some(at)) => Back { body: state.files[at].1.clone().unwrap_or_default(), ..code(200) },
        ("PUT", None) => {
            state.files.push((name, Some(call.body.clone())));
            code(201)
        }
        ("PUT", Some(_)) => code(412),
        ("MKCOL", None) => {
            state.files.push((name, None));
            code(201)
        }
        ("MKCOL", Some(_)) => code(405),
        ("DELETE", Some(at)) => {
            state.files.remove(at);
            code(204)
        }
        _ => code(404),
    }
}
