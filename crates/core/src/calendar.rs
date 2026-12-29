use crate::page::plain;
use crate::site::Site;
use crate::trouble::{Result, Trouble};
use crate::{day, value};
use jiff::ToSpan;
use jiff::civil::{Date, DateTime};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub title: String,
    pub start: DateTime,
    pub end: Option<DateTime>,
    pub whole: bool,
    pub place: String,
    pub about: String,
    pub calendar: String,
    pub color: Option<String>,
}

impl Event {
    pub fn covers(&self, date: Date) -> bool {
        let last = match self.end {
            Some(end) if end > self.start && end.time() == jiff::civil::Time::midnight() => end.date().yesterday().unwrap_or(end.date()),
            Some(end) => end.date().max(self.start.date()),
            None => self.start.date(),
        };
        (self.start.date()..=last).contains(&date)
    }
}

pub fn read(value: &Value, calendar: &str, color: Option<&str>) -> Vec<Event> {
    let event = |event: &Value| {
        let words = |names: &[&str]| value::text(event, names).map(|text| plain(&text)).unwrap_or_default();
        let start = day::of(event, &["start", "startDate", "dtstart"])?;
        let title = words(&["title", "summary", "subject"]);
        Some(Event {
            title: if title.is_empty() { "–".into() } else { title },
            start,
            end: day::of(event, &["end", "endDate", "dtend"]),
            whole: value::yes(event, &["allDay", "isAllDay"]) || event.get("start").and_then(Value::as_str).is_some_and(|text| text.len() == 10),
            place: words(&["location"]),
            about: words(&["description"]),
            calendar: if calendar.is_empty() { words(&["calendarName", "calendar"]) } else { calendar.into() },
            color: value::text(event, &["backgroundColor", "color"]).or(color.map(str::to_string)),
        })
    };
    value::list(value, &["events", "data", "items"]).iter().filter_map(event).collect()
}

impl Site {
    pub fn upcoming(&self) -> Result<Vec<Event>> {
        let mut events = read(&self.json("/iserv/calendar/api/upcoming")?, "", None);
        events.sort_by_key(|event| event.start);
        Ok(events)
    }

    pub fn events(&self, from: Date, days: i32) -> Result<Vec<Event>> {
        let sources = self.json("/iserv/calendar/api/eventsources")?;
        let sources = sources.as_array().ok_or_else(Trouble::odd)?;
        let until = from.checked_add(days.days()).map_err(|_| Trouble::odd())?;
        let fetch = |source: &Value| -> Result<Vec<Event>> {
            let Some(path) = value::text(source, &["url"]) else { return Ok(Vec::new()) };
            let mut url = self.url(&path)?;
            let old: Vec<(String, String)> =
                url.query_pairs().filter(|(name, _)| name != "start" && name != "end").map(|(a, b)| (a.into(), b.into())).collect();
            url.query_pairs_mut()
                .clear()
                .extend_pairs(old)
                .append_pair("start", &format!("{from}T00:00:00"))
                .append_pair("end", &format!("{until}T00:00:00"));
            let label = value::text(source, &["label", "title", "id"]).unwrap_or_default();
            let found = self.ask_json(crate::wire::Ask::get(url).json())?;
            Ok(read(&found, &label, value::text(source, &["color"]).as_deref()))
        };
        let results: Vec<Result<Vec<Event>>> = std::thread::scope(|scope| {
            let running: Vec<_> = sources.iter().map(|source| scope.spawn(|| fetch(source))).collect();
            running.into_iter().map(|run| run.join().unwrap_or_else(|_| Err(Trouble::odd()))).collect()
        });
        if !results.is_empty() && results.iter().all(Result::is_err) {
            return Err(results.into_iter().find_map(Result::err).unwrap_or_else(Trouble::odd));
        }
        let mut events: Vec<Event> = Vec::new();
        for event in results.into_iter().flatten().flatten() {
            if !events.contains(&event) {
                events.push(event);
            }
        }
        events.sort_by_key(|event| (event.start.date(), !event.whole, event.start));
        Ok(events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn a_whole_day_ends_before_midnight() {
        let events = read(&serde_json::json!([{"title": "Ferien &amp; frei", "start": "2026-12-21", "end": "2026-12-23"}]), "Schule", None);
        assert!(events[0].whole && events[0].covers(date(2026, 12, 22)) && !events[0].covers(date(2026, 12, 23)));
        assert_eq!(events[0].title, "Ferien & frei");
    }
}
