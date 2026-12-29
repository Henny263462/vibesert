use crate::page::{first, first_text};
use crate::site::Site;
use crate::trouble::Result;
use crate::value;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Me {
    pub name: Option<String>,
    pub mail: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    pub name: String,
    pub mail: String,
}

impl Site {
    pub fn me(&self) -> Result<Me> {
        let page = self.html("/iserv/account/my")?;
        let mail = first(&page, "a[href^='mailto:']").and_then(|link| Some(link.attr("href")?.strip_prefix("mailto:")?.to_string()));
        let name = first_text(&page, "#user-account h2, .account-name, h1");
        Ok(Me { name: name.filter(|name| name.contains(' ') && name.chars().count() < 60), mail })
    }

    pub fn people(&self, query: &str) -> Result<Vec<Person>> {
        let query = utf8_percent_encode(query.trim(), NON_ALPHANUMERIC);
        let found = self.json(&format!("/iserv/core/autocomplete/api?type=list,mail&query={query}&limit=8"))?;
        let person = |value: &serde_json::Value| {
            let mail = value::text(value, &["value", "mail", "email"])?;
            Some(Person { name: value::text(value, &["text", "label", "name"]).unwrap_or(mail.clone()), mail })
        };
        Ok(value::list(&found, &["items", "results", "data"]).iter().filter_map(person).collect())
    }
}
