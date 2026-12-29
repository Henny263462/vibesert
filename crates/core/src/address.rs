use crate::trouble::{Result, Trouble};
use url::Url;
use vibesert_lang::t;

pub fn is_loop(url: &Url) -> bool {
    url.host_str() == Some("127.0.0.1")
}

pub fn clean(text: &str) -> Result<Url> {
    let bad = || Trouble::said(t("That is not a web address. Try something like my-school.de"));
    let text = text.trim();
    let whole = if text.contains("://") { text.to_string() } else { format!("https://{text}") };
    let mut url = Url::parse(&whole).map_err(|_| bad())?;
    if url.scheme() == "http" && !is_loop(&url) {
        let _ = url.set_port(None);
        url.set_scheme("https").map_err(|_| bad())?;
    }
    let host = url.host_str().ok_or_else(bad)?;
    if !["http", "https"].contains(&url.scheme()) || !host.contains('.') || host.contains(' ') || !url.username().is_empty() {
        return Err(bad());
    }
    url.set_path("/");
    url.set_query(None);
    url.set_fragment(None);
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::clean;

    #[test]
    fn takes_what_people_type() {
        for text in ["schule.example", " http://schule.example/iserv/ ", "https://schule.example/iserv/auth/login?x=1#y", "SCHULE.example"] {
            assert_eq!(clean(text).unwrap().as_str(), "https://schule.example/");
        }
        for text in ["", "schule", "ftp://schule.example", "max@schule.example", "a b.c"] {
            assert!(clean(text).is_err(), "{text}");
        }
    }
}
