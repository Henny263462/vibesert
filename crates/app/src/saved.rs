use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use vibesert_update::Channel;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Look {
    #[default]
    Light,
    Dark,
    System,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub look: Look,
    pub accent: String,
    pub tone: String,
    pub language: Option<String>,
    pub server: String,
    pub user: String,
    pub stay: bool,
    pub hidden: Vec<String>,
    pub side: bool,
    pub side_width: f32,
    pub place: Option<[f32; 4]>,
    pub full: bool,
    pub updates: bool,
    pub channel: Option<Channel>,
}

impl Default for Saved {
    fn default() -> Self {
        Self {
            look: Look::Light,
            accent: "#d9501c".into(),
            tone: "Slate".into(),
            language: None,
            server: String::new(),
            user: String::new(),
            stay: true,
            hidden: Vec::new(),
            side: true,
            side_width: 232.,
            place: None,
            full: false,
            updates: true,
            channel: None,
        }
    }
}

pub fn folder() -> PathBuf {
    match std::env::var_os("VIBESERT_HOME") {
        Some(folder) => folder.into(),
        None => dirs::data_local_dir().unwrap_or_default().join("Vibesert"),
    }
}

pub fn session() -> PathBuf {
    folder().join("session")
}

impl Saved {
    pub fn load() -> Self {
        std::fs::read(folder().join("settings.json")).ok().and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or_default()
    }

    pub fn store(&self) {
        let data = serde_json::to_vec_pretty(self).unwrap_or_default();
        if let Err(error) = vibesert_core::safe::write(&folder().join("settings.json"), &data) {
            eprintln!("{error}");
        }
    }
}
