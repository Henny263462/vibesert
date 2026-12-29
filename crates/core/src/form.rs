use crate::page::pick;
use crate::wire::Ask;
use scraper::{ElementRef, Html};
use url::Url;

#[derive(Clone, Debug)]
pub struct Field {
    pub name: String,
    pub kind: String,
    pub value: String,
    pub hint: String,
    pub on: bool,
}

#[derive(Clone, Debug)]
pub struct Form {
    pub posts: bool,
    pub action: Url,
    pub page: Url,
    pub fields: Vec<Field>,
}

impl Form {
    fn read(form: ElementRef, page: &Url) -> Self {
        let get = |element: ElementRef, name: &str| element.attr(name).unwrap_or_default().trim().to_string();
        let action = form.attr("action").filter(|action| !action.trim().is_empty()).and_then(|action| page.join(action).ok());
        let fields = form
            .select(&pick("input[name], textarea[name]"))
            .map(|input| {
                let kind = if input.value().name() == "textarea" { "textarea".into() } else { get(input, "type").to_lowercase() };
                let kind = if kind.is_empty() { "text".into() } else { kind };
                let on = !["checkbox", "radio", "submit", "button", "image", "file"].contains(&kind.as_str()) || input.attr("checked").is_some();
                Field { name: get(input, "name"), kind, value: get(input, "value"), hint: get(input, "autocomplete"), on }
            })
            .collect();
        Self { posts: get(form, "method").eq_ignore_ascii_case("post"), action: action.unwrap_or(page.clone()), page: page.clone(), fields }
    }

    pub fn all(html: &Html, page: &Url) -> Vec<Self> {
        html.select(&pick("form")).map(|form| Self::read(form, page)).collect()
    }

    pub fn has(&self, name: &str) -> bool {
        self.fields.iter().any(|field| field.name == name)
    }

    pub fn set(&mut self, name: &str, value: &str) {
        if let Some(field) = self.fields.iter_mut().find(|field| field.name == name) {
            (field.value, field.on) = (value.into(), true);
        }
    }

    pub fn code_field(&self) -> Option<&Field> {
        self.fields.iter().find(|field| {
            let name = field.name.to_lowercase();
            let fits = field.hint == "one-time-code"
                || ["code", "otp", "2fa"].iter().any(|part| name.contains(part))
                || (name.contains("token") && !name.ends_with("_token"));
            fits && ["text", "number", "tel", "password"].contains(&field.kind.as_str()) && !["_username", "_password"].contains(&name.as_str())
        })
    }

    pub fn sends_itself(&self) -> bool {
        self.posts
            && self.fields.iter().all(|field| field.kind == "hidden")
            && self.fields.iter().any(|field| ["code", "id_token"].contains(&field.name.as_str()))
    }

    pub fn ask(&self) -> Ask {
        let fields: Vec<_> = self.fields.iter().filter(|field| field.on).map(|field| (field.name.clone(), field.value.clone())).collect();
        let mut ask = Ask::get(self.action.clone());
        if self.posts {
            ask = ask.form(&fields).head("Origin", self.page.origin().ascii_serialization()).head("Referer", self.page.as_str());
        } else {
            ask.url.query_pairs_mut().clear().extend_pairs(&fields);
        }
        ask
    }
}

pub fn refresh(html: &Html, page: &Url) -> Option<Url> {
    let meta = html
        .select(&pick("meta[http-equiv][content]"))
        .find(|meta| meta.attr("http-equiv").is_some_and(|name| name.eq_ignore_ascii_case("refresh")))?;
    let content = meta.attr("content")?;
    let at = content.to_lowercase().find("url")?;
    let place = content.get(at + 3..)?.trim_start().strip_prefix('=')?.trim().trim_matches(['\'', '"']);
    page.join(place).ok()
}
