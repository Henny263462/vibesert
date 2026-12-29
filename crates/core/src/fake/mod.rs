mod data;
mod pages;

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use url::Url;

pub const USER: &str = "max.muster";
pub const PASSWORD: &str = "geheim";
pub const CODE: &str = "123456";

#[derive(Default)]
pub struct State {
    pub second: bool,
    pub session: u64,
    pub sent: Vec<String>,
    pub read: Vec<i64>,
    pub starred: Vec<i64>,
    pub files: Vec<(String, Option<Vec<u8>>)>,
    pub quiet: bool,
}

pub struct Fake {
    pub base: Url,
    pub state: Arc<Mutex<State>>,
}

pub(crate) struct Call {
    pub method: String,
    pub url: Url,
    pub heads: HashMap<String, String>,
    pub body: Vec<u8>,
}

impl Call {
    pub fn head(&self, name: &str) -> &str {
        self.heads.get(name).map_or("", String::as_str)
    }

    pub fn form(&self) -> HashMap<String, String> {
        url::form_urlencoded::parse(&self.body).into_owned().collect()
    }
}

pub(crate) struct Back {
    pub status: u16,
    pub heads: Vec<(&'static str, String)>,
    pub body: Vec<u8>,
}

pub(crate) fn page(body: impl Into<String>) -> Back {
    Back { status: 200, heads: vec![("Content-Type", "text/html; charset=utf-8".into())], body: body.into().into_bytes() }
}

pub(crate) fn json(value: serde_json::Value) -> Back {
    Back { status: 200, heads: vec![("Content-Type", "application/json".into())], body: value.to_string().into_bytes() }
}

pub(crate) fn code(status: u16) -> Back {
    Back { status, heads: Vec::new(), body: Vec::new() }
}

pub(crate) fn away(place: &str) -> Back {
    Back { status: 302, heads: vec![("Location", place.into())], body: Vec::new() }
}

impl Back {
    pub fn head(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.heads.push((name, value.into()));
        self
    }
}

impl Fake {
    pub fn start() -> Self {
        let door = TcpListener::bind("127.0.0.1:0").expect("port");
        let base = Url::parse(&format!("http://{}/", door.local_addr().expect("address"))).expect("base");
        let state = Arc::new(Mutex::new(State { files: data::files(), read: vec![98, 97, 95, 94, 93, 92, 91], ..State::default() }));
        let (shared, home) = (state.clone(), base.clone());
        std::thread::spawn(move || {
            for stream in door.incoming().flatten() {
                let (state, home) = (shared.clone(), home.clone());
                std::thread::spawn(move || serve(stream, &home, &state));
            }
        });
        Self { base, state }
    }

    pub fn expire(&self) {
        self.state.lock().expect("state").session += 100;
    }
}

fn serve(stream: TcpStream, base: &Url, state: &Mutex<State>) -> Option<()> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split(' ');
    let (method, url) = (parts.next()?.to_string(), base.join(parts.next()?).ok()?);
    let mut heads = HashMap::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).ok()?;
        let Some((name, value)) = line.trim_end().split_once(':') else { break };
        heads.insert(name.to_lowercase(), value.trim().to_string());
    }
    let mut body = vec![0; heads.get("content-length").and_then(|size| size.parse().ok()).unwrap_or(0)];
    reader.read_exact(&mut body).ok()?;
    let back = pages::answer(&Call { method, url, heads, body }, &mut state.lock().unwrap_or_else(|lock| lock.into_inner()));
    let mut out = format!("HTTP/1.1 {} X\r\nContent-Length: {}\r\nConnection: close\r\n", back.status, back.body.len());
    for (name, value) in back.heads {
        out.push_str(&format!("{name}: {value}\r\n"));
    }
    let mut stream = stream;
    stream.write_all(format!("{out}\r\n").as_bytes()).ok()?;
    stream.write_all(&back.body).ok()?;
    stream.flush().ok()
}
