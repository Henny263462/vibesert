use std::fmt;
use vibesert_lang::{t, tf};

pub type Result<T> = std::result::Result<T, Trouble>;

#[derive(Clone, Debug, PartialEq)]
pub enum Trouble {
    Offline(String),
    SignIn,
    Forbidden,
    Missing,
    Password,
    Status(u16),
    Said(String),
}

impl Trouble {
    pub fn said(text: impl Into<String>) -> Self {
        Self::Said(text.into())
    }

    pub fn odd() -> Self {
        Self::said(t("IServ sent an answer that Vibesert does not understand."))
    }
}

impl fmt::Display for Trouble {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Offline(_) => out.write_str(t("IServ cannot be reached. Check your connection.")),
            Self::SignIn => out.write_str(t("Your session has ended. Please sign in again.")),
            Self::Forbidden => out.write_str(t("Your account may not open this.")),
            Self::Missing => out.write_str(t("Your school's IServ does not have this page.")),
            Self::Password => out.write_str(t("This needs your password. Sign out and in again.")),
            Self::Status(code) => out.write_str(&tf("IServ answered with error {}.", &[code])),
            Self::Said(text) => out.write_str(text),
        }
    }
}

impl std::error::Error for Trouble {}

impl From<ureq::Error> for Trouble {
    fn from(error: ureq::Error) -> Self {
        Self::Offline(error.to_string())
    }
}

impl From<std::io::Error> for Trouble {
    fn from(error: std::io::Error) -> Self {
        Self::Said(error.to_string())
    }
}
