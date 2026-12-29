use super::State;
use crate::day::now;
use jiff::ToSpan;
use jiff::civil::DateTime;
use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};
use serde_json::{Value, json};

const LINK: &AsciiSet = &CONTROLS.add(b' ').add(b'%');
const MODULES: &[(&str, &str, &str)] = &[
    ("E-Mail", "/iserv/mail", "2"),
    ("Dateien", "/iserv/file", ""),
    ("Kalender", "/iserv/calendar", ""),
    ("Aufgaben", "/iserv/exercise", "1"),
    ("Office", "/iserv/office", ""),
    ("Videokonferenzen", "/iserv/videoconference", ""),
    ("News", "/iserv/news", ""),
    ("Infobildschirm", "/iserv/infodisplay/index", ""),
    ("BiBox", "/iserv/bibox", ""),
    ("Stundenplan", "/iserv/timetable", ""),
    ("Adressbuch", "/iserv/addressbook", ""),
    ("Drucken", "/iserv/print", ""),
    ("Foren", "/iserv/forum", ""),
    ("Kurswahlen", "/iserv/coursechoice", ""),
    ("Messenger", "/iserv/messenger", ""),
    ("Aufgaben", "/iserv/exercise", "1"),
];

fn day(days: i32, hour: i8, minute: i8) -> DateTime {
    now().date().checked_add(days.days()).expect("day").at(hour, minute, 0, 0)
}

fn german(day: DateTime) -> String {
    day.strftime("%d.%m.%Y %H:%M").to_string()
}

pub fn home() -> String {
    let link = |(title, path, badge): &(&str, &str, &str)| {
        let badge = if badge.is_empty() { String::new() } else { format!("<span class='badge'>{badge}</span>") };
        format!("<li><a href='{path}'><span class='item-label'>{title}</span>{badge}</a></li>")
    };
    let links: String = MODULES.iter().map(link).collect();
    format!(
        "<nav id='idesk-sidebar'><a href='/iserv/'>IServ</a><ul>{links}</ul><a href='/iserv/auth/logout'>Abmelden</a></nav><main><h1>Start</h1></main>"
    )
}

pub fn notes(quiet: bool) -> Value {
    let all = json!([
        { "id": 9, "title": "Neue Aufgabe", "message": "Gedichtanalyse „Erlkönig“", "date": format!("{}Z", day(0, 6, 40)), "url": "/iserv/exercise/show/4711" },
        { "id": 8, "title": "Neue Nachricht im Forum", "message": "AG Schülerzeitung", "date": format!("{}Z", day(-1, 15, 5)), "url": "/iserv/forum/3" }
    ]);
    let list = if quiet { json!([]) } else { all };
    json!({ "status": "success", "data": { "count": 2, "notifications": list } })
}

pub fn tasks(past: bool) -> String {
    let open = [
        ("4711", "Gedichtanalyse „Erlkönig“", -3, day(1, 23, 59), "Deutsch", false),
        ("4712", "Bruchrechnung, Buch S. 42 Nr. 3–7", -2, day(3, 8, 0), "Mathe", true),
        ("4713", "Referat: Fotosynthese vorbereiten", -6, day(6, 18, 0), "Biologie", false),
        ("4714", "Workbook p. 31, ex. 2 and 4", -1, day(9, 8, 0), "Englisch", false),
    ];
    let old = [
        ("4600", "Lesetagebuch, Kapitel 1–3", -30, day(-12, 23, 59), "Deutsch", true),
        ("4588", "Karte der Alpen beschriften", -40, day(-20, 8, 0), "Erdkunde", false),
    ];
    let row = |(id, title, start, due, tag, done): &(&str, &str, i32, DateTime, &str, bool)| {
        let (start, due, done) = (german(day(*start, 8, 0)), german(*due), if *done { "<span class='fa fa-check'></span>" } else { "" });
        format!(
            "<tr><td><input type=checkbox></td><td><a href='/iserv/exercise/show/{id}'>{title}</a></td><td>{start}</td><td>{due}</td><td>{tag}</td><td>{done}</td></tr>"
        )
    };
    let rows: String = if past { old.iter().map(row).collect() } else { open.iter().map(row).collect() };
    format!(
        "<nav>Menü</nav><div id='content'><table id='crud-table'><thead><tr><th></th><th>Aufgabe</th><th>Starttermin</th><th>Abgabetermin</th><th>Tags</th>\
         <th>Erledigt</th></tr></thead><tbody>{rows}<tr class='info'><td colspan=6>Keine weiteren Einträge</td></tr></tbody></table></div>"
    )
}

pub fn task(path: &str) -> String {
    let title = if path.ends_with("4711") { "Gedichtanalyse „Erlkönig“" } else { "Bruchrechnung, Buch S. 42 Nr. 3–7" };
    format!(
        "<nav>Menü</nav><div id='content'><h3>Aufgabe - {title}</h3><table><tr><th>Erstellt von</th><th>Starttermin</th><th>Abgabetermin</th></tr>\
         <tr><td>Frau Schneider</td><td>{}</td><td>{}</td></tr></table><p>Analysiert das Gedicht <b>„Erlkönig“</b> von Goethe. Geht dabei auf diese Punkte ein:</p>\
         <ul><li>Aufbau und Reimschema</li><li>Wer spricht wann? Markiert die Stimmen farbig.</li><li>Wirkung der wörtlichen Rede</li></ul>\
         <p>Umfang: etwa eine Seite. Eine gute Einführung gibt es <a href='https://de.wikipedia.org/wiki/Erlkönig_(Ballade)'>bei Wikipedia</a>.</p>\
         <a href='/iserv/fs/file/exercise-dl/4711/Arbeitsblatt.pdf'>Arbeitsblatt.pdf</a><a href='/iserv/fs/download/exercise-dl/4711/Arbeitsblatt.pdf'>Herunterladen</a>\
         <form method='post'><input type=hidden name=_token><textarea name=text></textarea><button>Abgeben</button></form></div>",
        german(day(-3, 8, 0)),
        german(day(1, 23, 59))
    )
}

pub fn news() -> String {
    let story = |id: i32, title: &str, days: i32, text: &str| {
        let day = german(day(days, 9, 0));
        format!("<div class='card'><h3><a href='/iserv/news/show/{id}'>{title}</a></h3><p>{day}</p><p>{text}</p></div>")
    };
    format!(
        "<main><a href='/iserv/news/archive'>Archiv</a>{}{}{}</main>",
        story(31, "Tag der offenen Tür", -1, "Am Samstag öffnen wir unsere Türen für alle neuen Fünftklässler. Helferinnen und Helfer gesucht!"),
        story(30, "Neue Öffnungszeiten der Bibliothek", -4, "Die Bibliothek ist ab sofort auch in der Mittagspause geöffnet."),
        story(29, "Ergebnisse des Mathe-Wettbewerbs", -9, "Herzlichen Glückwunsch an alle, die mitgemacht haben.")
    )
}

pub fn story() -> String {
    "<main><h1>Tag der offenen Tür</h1><p>Am Samstag öffnen wir unsere Türen für alle neuen Fünftklässler.</p><p><b>Wann?</b> 10 bis 13 Uhr</p>\
     <p>Wer helfen möchte, meldet sich im Sekretariat.</p></main>"
        .into()
}

pub fn events() -> Value {
    let event = |title: &str, start: DateTime, end: DateTime, place: &str| json!({ "title": title, "start": start.to_string(), "end": end.to_string(), "location": place });
    json!([
        event("Klassenarbeit Mathe", day(1, 9, 50), day(1, 11, 20), "A 204"),
        event("Schülerzeitung", day(1, 14, 0), day(1, 15, 30), "Medienraum"),
        event("Zahnarzt", day(4, 16, 15), day(4, 17, 0), ""),
        { "title": "Wandertag", "start": day(6, 0, 0).date().to_string(), "end": day(7, 0, 0).date().to_string(), "allDay": true },
        event("Elternsprechtag", day(12, 15, 0), day(12, 19, 0), "Aula")
    ])
}

pub struct Mail {
    pub uid: i64,
    who: &'static str,
    subject: &'static str,
    when: DateTime,
    pub html: &'static str,
    pub files: &'static [&'static str],
}

impl Mail {
    pub fn envelope(&self, state: &State) -> Value {
        let (user, host) = (self.who.to_lowercase().replace(' ', "."), "schule.example");
        json!({
            "id": { "accountId": "x", "uid": self.uid }, "date": format!("{}Z", self.when), "subject": self.subject, "messageId": format!("<{}@{host}>", self.uid),
            "from": [{ "personal": self.who, "bare_address": format!("{user}@{host}") }], "to": [{ "personal": "Max Muster", "mailbox": "max.muster", "host": host }],
            "read": state.read.contains(&self.uid), "flagged": state.starred.contains(&self.uid), "attachmentCount": self.files.len(),
        })
    }
}

pub fn letters() -> Vec<Mail> {
    let mail = |uid, who, subject, when, html, files| Mail { uid, who, subject, when, html, files };
    vec![
        mail(
            99,
            "Petra Schneider",
            "Theaterfahrt am Donnerstag",
            day(0, 6, 12),
            "<html><head><style>p{color:red}</style></head><body><p>Hallo zusammen,</p><p>wir treffen uns am <b>Donnerstag um 17:45 Uhr</b> vor dem Haupteingang. \
             Bitte denkt an:</p><ul><li>die unterschriebene Einverständniserklärung</li><li>12 € für die Karte</li><li>euer Ticket für Bus und Bahn</li></ul>\
             <p>Alles Weitere steht im Anhang oder <a href='https://example.org/theater'>beim Theater</a>.</p><p>Viele Grüße<br>Petra Schneider</p>\
             <blockquote><p>Wann geht es denn los?</p></blockquote><img src='https://example.org/pixel.gif'></body></html>",
            &["Einverständnis.pdf", "Programm.pdf"],
        ),
        mail(96, "Jonas Weber", "Gruppenarbeit Bio", day(-1, 17, 30), "<p>Hi, wollen wir das Plakat morgen in der Pause fertig machen?</p>", &[]),
        mail(98, "Sekretariat", "Fundsachen abholen", day(-1, 9, 0), "<p>Alle Fundsachen liegen bis Freitag im Foyer.</p>", &[]),
        mail(97, "Thomas Krüger", "Vertretung in der 5. Stunde", day(-2, 7, 10), "<p>Die 5. Stunde findet heute in B 101 statt.</p>", &[]),
        mail(95, "Lea Hoffmann", "Fotos vom Sportfest", day(-3, 16, 0), "<p>Hier sind die Bilder!</p>", &["Sportfest.zip"]),
        mail(94, "Schülerzeitung", "Protokoll der letzten Sitzung", day(-5, 15, 0), "<p>Das Protokoll im Überblick.</p>", &[]),
        mail(93, "Petra Schneider", "Lektüre bestellen", day(-8, 12, 0), "<p>Bitte bestellt die Lektüre bis zum Ende der Woche.</p>", &[]),
        mail(92, "Mensa", "Speiseplan für nächste Woche", day(-9, 10, 0), "<p>Guten Appetit!</p>", &["Speiseplan.pdf"]),
        mail(91, "Thomas Krüger", "Übungen zur Klassenarbeit", day(-11, 14, 20), "<p>Zum Üben: S. 38 und 39.</p>", &[]),
    ]
}

pub fn files() -> Vec<(String, Option<Vec<u8>>)> {
    let file = |path: &str, size: usize| (format!("/webdav/{path}"), Some(vec![b'x'; size]));
    let folder = |path: &str| (format!("/webdav/{path}"), None);
    vec![
        folder(""),
        folder("Files"),
        folder("Groups"),
        folder("Files/Deutsch"),
        folder("Files/Mathe"),
        folder("Files/Biologie"),
        file("Files/Mathe Übungen.pdf", 482_110),
        file("Files/Referat Fotosynthese.pptx", 3_204_551),
        file("Files/Stundenplan.png", 91_200),
        file("Files/Notizen.txt", 812),
        folder("Groups/Klasse 8b"),
    ]
}

pub fn listing(folder: &str, files: &[(String, Option<Vec<u8>>)]) -> String {
    let own = folder.trim_end_matches('/');
    let inside = files.iter().filter(|(path, _)| {
        let path = path.trim_end_matches('/');
        path == own || path.strip_prefix(own).and_then(|rest| rest.strip_prefix('/')).is_some_and(|rest| !rest.contains('/'))
    });
    let entry = |(path, data): &(String, Option<Vec<u8>>)| {
        let path = utf8_percent_encode(path, LINK);
        match data {
            None => format!(
                "<d:response><d:href>{path}</d:href><d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop></d:propstat></d:response>"
            ),
            Some(data) => format!(
                "<d:response><d:href>{path}</d:href><d:propstat><d:prop><d:resourcetype/><d:getcontentlength>{}</d:getcontentlength>\
                 <d:getlastmodified>Tue, 01 Dec 2026 10:00:00 GMT</d:getlastmodified></d:prop></d:propstat></d:response>",
                data.len()
            ),
        }
    };
    format!("<?xml version=\"1.0\"?><d:multistatus xmlns:d=\"DAV:\">{}</d:multistatus>", inside.map(entry).collect::<String>())
}
