use scraper::node::{Element, Node};
use scraper::{ElementRef, Html};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Kind {
    #[default]
    Text,
    Head,
    Item,
    Row,
    Code,
    Rule,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub link: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Para {
    pub kind: Kind,
    pub mark: String,
    pub deep: usize,
    pub quote: usize,
    pub runs: Vec<Run>,
}

impl Para {
    pub fn text(&self) -> String {
        self.runs.iter().map(|run| run.text.as_str()).collect()
    }

    pub fn plain(text: impl Into<String>) -> Self {
        Self { runs: vec![Run { text: text.into(), ..Run::default() }], ..Self::default() }
    }
}

type Skip<'a> = &'a dyn Fn(ElementRef) -> bool;

#[derive(Clone, Default)]
struct Style {
    bold: bool,
    italic: bool,
    code: bool,
    link: Option<String>,
}

struct Writer<'a> {
    out: Vec<Para>,
    now: Para,
    base: Para,
    counts: Vec<Option<usize>>,
    skip: Skip<'a>,
}

const NEVER: &[&str] =
    &["script", "style", "noscript", "head", "title", "template", "svg", "button", "input", "select", "textarea", "iframe", "nav", "footer"];
const BLOCK: &[&str] =
    &["p", "div", "section", "article", "header", "main", "table", "tbody", "thead", "dl", "dt", "dd", "figure", "address", "form"];

fn hidden(element: &Element) -> bool {
    let style = element.attr("style").unwrap_or_default().to_lowercase().replace(' ', "");
    NEVER.contains(&element.name()) || element.attr("hidden").is_some() || style.contains("display:none") || style.contains("mso-hide:all")
}

impl Writer<'_> {
    fn shut(&mut self) {
        if let Some(last) = self.now.runs.last_mut() {
            let end = last.text.trim_end().len();
            last.text.truncate(end);
        }
        self.now.runs.retain(|run| !run.text.is_empty());
        let fresh = Para { mark: String::new(), kind: self.base.kind, ..self.base.clone() };
        let done = std::mem::replace(&mut self.now, fresh);
        if !done.runs.is_empty() || done.kind == Kind::Rule {
            self.out.push(done);
        }
    }

    fn write(&mut self, text: &str, style: &Style) {
        let mut line = String::new();
        if style.code {
            line.push_str(text);
        } else {
            let open = self.now.runs.last().is_none_or(|run| run.text.ends_with([' ', '\n']));
            for letter in text.chars() {
                let space = letter.is_whitespace();
                let after = if line.is_empty() { open } else { line.ends_with(' ') };
                match (space, after) {
                    (true, true) => {}
                    (true, false) => line.push(' '),
                    _ if ['\u{200b}', '\u{200c}', '\u{feff}', '\u{ad}', '\u{34f}'].contains(&letter) => {}
                    _ => line.push(letter),
                }
            }
        }
        if line.is_empty() {
            return;
        }
        match self.now.runs.last_mut() {
            Some(last) if last.bold == style.bold && last.italic == style.italic && last.link == style.link => last.text.push_str(&line),
            _ => self.now.runs.push(Run { text: line, bold: style.bold, italic: style.italic, link: style.link.clone() }),
        }
    }

    fn inside(&mut self, element: ElementRef, style: &Style) {
        for child in element.children() {
            match child.value() {
                Node::Text(text) => self.write(text, style),
                Node::Element(_) => {
                    if let Some(child) = ElementRef::wrap(child) {
                        self.element(child, style);
                    }
                }
                _ => {}
            }
        }
    }

    fn block(&mut self, element: ElementRef, style: &Style, change: impl FnOnce(&mut Para)) {
        self.shut();
        let old = self.base.clone();
        change(&mut self.base);
        self.now = self.base.clone();
        self.base.mark.clear();
        self.inside(element, style);
        self.shut();
        self.base = old.clone();
        self.now = Para { mark: String::new(), ..old };
    }

    fn element(&mut self, element: ElementRef, style: &Style) {
        if hidden(element.value()) || (self.skip)(element) {
            return;
        }
        let mut style = style.clone();
        match element.value().name() {
            "br" => match self.now.runs.last_mut() {
                Some(last) => {
                    last.text.truncate(last.text.trim_end_matches(' ').len());
                    last.text.push('\n');
                }
                None => {}
            },
            "b" | "strong" | "th" => {
                style.bold = true;
                self.inside(element, &style);
            }
            "i" | "em" | "cite" => {
                style.italic = true;
                self.inside(element, &style);
            }
            "a" => {
                let href = element.attr("href").map(str::trim).filter(|href| !href.is_empty() && !href.starts_with('#'));
                style.link = href.map(str::to_string).or(style.link);
                self.inside(element, &style);
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => self.block(element, &style, |base| base.kind = Kind::Head),
            "hr" => {
                self.shut();
                self.out.push(Para { kind: Kind::Rule, ..Para::default() });
            }
            "pre" => {
                style.code = true;
                self.block(element, &style, |base| base.kind = Kind::Code);
            }
            "blockquote" => self.block(element, &style, |base| base.quote += 1),
            "ul" | "ol" => {
                self.counts.push((element.value().name() == "ol").then_some(0));
                self.block(element, &style, |_| {});
                self.counts.pop();
            }
            "li" => {
                let deep = self.counts.len().saturating_sub(1);
                let mark = match self.counts.last_mut() {
                    Some(Some(count)) => {
                        *count += 1;
                        format!("{count}.")
                    }
                    _ => "•".into(),
                };
                self.block(element, &style, |base| (base.kind, base.mark, base.deep) = (Kind::Item, mark, deep));
            }
            "tr" => self.block(element, &style, |base| {
                if base.kind == Kind::Text {
                    base.kind = Kind::Row;
                }
            }),
            "td" => {
                if self.now.runs.last().is_some_and(|run| !run.text.ends_with('\n')) {
                    self.write("  ", &Style { code: true, ..Style::default() });
                }
                self.inside(element, &style);
            }
            name if BLOCK.contains(&name) => self.block(element, &style, |_| {}),
            _ => self.inside(element, &style),
        }
    }
}

pub fn read(element: ElementRef, skip: Skip) -> Vec<Para> {
    let mut writer = Writer { out: Vec::new(), now: Para::default(), base: Para::default(), counts: Vec::new(), skip };
    writer.inside(element, &Style::default());
    writer.shut();
    for para in writer.out.iter_mut().filter(|para| para.kind == Kind::Row) {
        para.kind = Kind::Text;
    }
    writer.out
}

pub fn html(text: &str) -> Vec<Para> {
    read(Html::parse_document(text).root_element(), &|_| false)
}

pub fn plain(text: &str) -> Vec<Para> {
    let mut out: Vec<Para> = Vec::new();
    let mut gap = true;
    for line in text.lines() {
        let quote = line.chars().take_while(|letter| ['>', ' '].contains(letter)).filter(|letter| *letter == '>').count();
        let line = if quote > 0 { line.trim_start_matches(['>', ' ']) } else { line }.trim_end();
        if line.is_empty() {
            gap = true;
            continue;
        }
        match out.last_mut() {
            Some(last) if !gap && last.quote == quote => {
                last.runs[0].text.push('\n');
                last.runs[0].text.push_str(line);
            }
            _ => out.push(Para { quote, ..Para::plain(line) }),
        }
        gap = false;
    }
    for para in &mut out {
        para.runs = linked(&para.runs[0].text);
    }
    out
}

fn linked(text: &str) -> Vec<Run> {
    let mut runs = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("https://").into_iter().chain(rest.find("http://")).min() {
        let end = rest[at..].find(|letter: char| letter.is_whitespace() || ['<', '>', '"'].contains(&letter)).map_or(rest.len(), |end| at + end);
        let link = rest[at..end].trim_end_matches(['.', ',', ')', ';', '!', '?', ']']);
        if at > 0 {
            runs.push(Run { text: rest[..at].into(), ..Run::default() });
        }
        runs.push(Run { text: link.into(), link: Some(link.into()), ..Run::default() });
        rest = &rest[at + link.len()..];
    }
    if !rest.is_empty() {
        runs.push(Run { text: rest.into(), ..Run::default() });
    }
    runs
}

#[cfg(test)]
mod tests;
