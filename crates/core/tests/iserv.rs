use vibesert_core::fake::{CODE, Fake, PASSWORD, USER};
use vibesert_core::login::{Step, sign_in};
use vibesert_core::post::Draft;
use vibesert_core::{Site, Trouble};

fn enter(fake: &Fake) -> Site {
    match sign_in(fake.base.clone(), USER, PASSWORD) {
        Ok(Step::Done(site)) => site,
        Ok(Step::Code(_)) => panic!("asked for a code"),
        Err(trouble) => panic!("{trouble}"),
    }
}

#[test]
fn signs_in_and_finds_the_modules() {
    let site = enter(&Fake::start());
    let home = site.home().unwrap();
    assert_eq!(home.modules.len(), 15);
    let mail = home.modules.iter().find(|module| module.key() == "mail").unwrap();
    assert_eq!((mail.title.as_str(), mail.path.as_str()), ("E-Mail", "/iserv/mail"));
    assert_eq!(site.badges().unwrap()["exercise"], 1);
    assert_eq!(site.me().unwrap().name.as_deref(), Some("Max Muster"));
}

#[test]
fn accepts_the_name_as_people_type_it() {
    let fake = Fake::start();
    assert!(matches!(sign_in(fake.base.clone(), " Max.Muster@schule.example ", PASSWORD), Ok(Step::Done(_))));
}

#[test]
fn refuses_a_wrong_password() {
    let trouble = sign_in(Fake::start().base, USER, "falsch").err().unwrap();
    assert_eq!(trouble, Trouble::Said("Anmeldung fehlgeschlagen!".into()));
}

#[test]
fn asks_for_the_second_factor() {
    let fake = Fake::start();
    fake.state.lock().unwrap().second = true;
    let Ok(Step::Code(wait)) = sign_in(fake.base.clone(), USER, PASSWORD) else { panic!("no code") };
    let Ok(Step::Code(wait)) = wait.answer("000000") else { panic!("wrong code accepted") };
    assert!(wait.note.is_some());
    let Ok(Step::Done(site)) = wait.answer("123 456") else { panic!("{CODE} refused") };
    assert!(site.home().is_ok());
}

#[test]
fn renews_an_ended_session_once() {
    let fake = Fake::start();
    let site = enter(&fake);
    fake.expire();
    std::thread::scope(|scope| {
        for _ in 0..6 {
            scope.spawn(|| assert_eq!(site.tasks(false).unwrap().len(), 4));
        }
    });
    assert_eq!(fake.state.lock().unwrap().session, 102);
}

#[test]
fn comes_back_after_a_restart() {
    let (fake, folder) = (Fake::start(), tempfile::tempdir().unwrap());
    let path = folder.path().join("session");
    enter(&fake).store(&path).unwrap();
    assert!(!std::fs::read(&path).unwrap().windows(PASSWORD.len()).any(|part| part == PASSWORD.as_bytes()));
    let site = Site::load(&path).unwrap();
    assert_eq!((site.user(), site.tasks(false).unwrap().len()), (USER, 4));
}

#[test]
fn reads_tasks() {
    let (fake, folder) = (Fake::start(), tempfile::tempdir().unwrap());
    let site = enter(&fake);
    let tasks = site.tasks(false).unwrap();
    assert_eq!((tasks[0].id.as_str(), tasks[0].tags.as_str(), tasks[0].done), ("4711", "Deutsch", false));
    assert!(tasks[1].done && tasks[0].due.unwrap() > tasks[0].start.unwrap());
    assert_eq!(site.tasks(true).unwrap().len(), 2);
    let sheet = site.task(&tasks[0].path).unwrap();
    assert_eq!((sheet.title.as_str(), sheet.teacher.as_deref()), ("Gedichtanalyse „Erlkönig“", Some("Frau Schneider")));
    assert_eq!(sheet.due, tasks[0].due);
    let text: Vec<_> = sheet.body.iter().map(|para| para.text()).collect();
    assert_eq!((text.len(), text[1].as_str()), (5, "Aufbau und Reimschema"));
    assert_eq!((sheet.files.len(), sheet.files[0].name.as_str()), (1, "Arbeitsblatt.pdf"));
    assert!(sheet.files[0].path.contains("/fs/download/"));
    let to = folder.path().join("a.pdf");
    site.download(&sheet.files[0].path, &to).unwrap();
    assert_eq!(std::fs::read(&to).unwrap(), b"Aufgabe 1: Lies das Gedicht.");
}

#[test]
fn never_leaves_its_own_server() {
    let site = enter(&Fake::start());
    assert!(site.html("https://evil.example/steal").is_err());
    assert!(site.html("//evil.example/steal").is_err());
}

#[test]
fn reads_and_marks_mail() {
    let site = enter(&Fake::start());
    let list = site.letters("INBOX", 0, 5).unwrap();
    assert_eq!((list.items.len(), list.total, site.address().as_str()), (5, 9, "max.muster@schule.example"));
    assert_eq!((list.items[0].read, list.items[0].files, list.items[0].from[0].shown()), (false, 2, "Petra Schneider"));
    site.mark_read("INBOX", 99, true).unwrap();
    site.mark_star("INBOX", 99, true).unwrap();
    let opened = site.letter("INBOX", 99).unwrap();
    assert!(opened.letter.read && opened.letter.star);
    assert_eq!((opened.body[0].text().as_str(), opened.files.len()), ("Hallo zusammen,", 2));
    assert_eq!(opened.body.last().unwrap().quote, 1);
}

#[test]
fn sends_mail() {
    let (fake, folder) = (Fake::start(), tempfile::tempdir().unwrap());
    let file = folder.path().join("a b.txt");
    std::fs::write(&file, "Hallo").unwrap();
    let site = enter(&fake);
    let draft = Draft { to: "Beispiel, Maria <maria@schule.example>".into(), ..Draft::default() };
    assert!(site.post(&draft).is_err());
    let to = "\"Beispiel, Maria\" <maria@schule.example>; jonas.weber";
    let draft = Draft {
        to: to.into(),
        subject: "Grüße".into(),
        body: "Hallo Maria".into(),
        files: vec![file],
        answers: Some("<9@x>".into()),
        ..Draft::default()
    };
    site.post(&draft).unwrap();
    let sent = fake.state.lock().unwrap().sent[0].clone();
    for part in ["maria@schule.example", "jonas.weber@127.0.0.1", "In-Reply-To: <9@x>", "Hallo Maria", "a b.txt"] {
        assert!(sent.contains(part), "{part} missing in {sent}");
    }
    assert!(site.post(&Draft::default()).is_err());
}

#[test]
fn hides_blind_copies_from_the_others() {
    let bare = vibesert_core::post::without_bcc(b"To: a@b.c\r\nBcc: x@y.z,\r\n q@y.z\r\nSubject: s\r\n\r\nBcc: text\r\n");
    assert_eq!(bare, b"To: a@b.c\r\nSubject: s\r\n\r\nBcc: text\r\n");
}

#[test]
fn handles_files() {
    let (site, folder) = (enter(&Fake::start()), tempfile::tempdir().unwrap());
    let home = site.folder(site.files_home()).unwrap();
    assert_eq!(home.iter().map(|item| item.name.as_str()).collect::<Vec<_>>(), ["Files", "Groups"]);
    let own = &home[0].path;
    let items = site.folder(own).unwrap();
    assert_eq!((items.len(), items[3].name.as_str(), items[3].size), (7, "Mathe Übungen.pdf", 482_110));
    let file = folder.path().join("neu ä.txt");
    std::fs::write(&file, "Hallo").unwrap();
    site.put(own, &file).unwrap();
    assert!(site.put(own, &file).is_err());
    site.make_folder(own, "Neu").unwrap();
    let items = site.folder(own).unwrap();
    let new = items.iter().find(|item| item.name == "neu ä.txt").unwrap();
    let back = folder.path().join("back.txt");
    site.fetch(&new.path, &back).unwrap();
    assert_eq!(std::fs::read(&back).unwrap(), b"Hallo");
    site.delete(new).unwrap();
    assert_eq!(site.folder(own).unwrap().len(), 8);
}

#[test]
fn reads_calendar_news_and_notes() {
    let fake = Fake::start();
    let site = enter(&fake);
    let today = vibesert_core::day::now().date();
    let events = site.events(today, 30).unwrap();
    assert_eq!((events.len(), events[0].calendar.as_str()), (5, "Mein Kalender"));
    assert!(events.iter().any(|event| event.whole && event.title == "Wandertag"));
    assert_eq!(site.upcoming().unwrap().len(), 5);
    let news = site.news().unwrap();
    assert_eq!((news.len(), news[0].title.as_str()), (3, "Tag der offenen Tür"));
    assert!(news[0].when.is_some() && site.story(&news[0].path).unwrap().body.len() == 3);
    let notes = site.notes().unwrap();
    assert_eq!((notes.len(), notes[0].path.as_deref()), (2, Some("/iserv/exercise/show/4711")));
    site.note_read(None).unwrap();
    assert!(site.notes().unwrap().is_empty());
    assert_eq!(site.people("mar").unwrap()[0].mail, "maria.beispiel@schule.example");
}
