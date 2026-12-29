use jiff::civil::{Date, DateTime, Time};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};
use serde_json::Value;

pub fn now() -> DateTime {
    ZonedDateTime::now().datetime()
}

pub fn german(text: &str) -> Option<DateTime> {
    let mut words = text.split(|letter: char| letter.is_whitespace() || letter == ',').filter(|word| !word.is_empty()).peekable();
    while let Some(word) = words.next() {
        let Some(date) = date(word) else { continue };
        let time = words.peek().and_then(|word| time(word));
        return Some(date.to_datetime(time.unwrap_or(Time::midnight())));
    }
    None
}

fn date(word: &str) -> Option<Date> {
    let word = word.trim_matches(|letter: char| !letter.is_ascii_digit());
    let mut parts = word.split('.');
    let (day, month, year) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?.parse::<i16>().ok()?);
    Date::new(if year < 100 { year + 2000 } else { year }, month, day).ok()
}

fn time(word: &str) -> Option<Time> {
    let mut parts = word.trim_matches(|letter: char| !letter.is_ascii_digit()).split(':');
    Time::new(parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, 0, 0).ok()
}

pub fn any(text: &str) -> Option<DateTime> {
    let text = text.trim();
    let here = |stamp: Timestamp| stamp.to_zoned_datetime(TimeZone::system()).datetime();
    text.parse::<Timestamp>()
        .ok()
        .or_else(|| jiff::fmt::strtime::parse("%Y-%m-%dT%H:%M:%S%z", text).ok()?.to_timestamp().ok())
        .map(here)
        .or_else(|| text.parse::<DateTime>().ok())
        .or_else(|| text.parse::<Date>().ok().map(|date| date.to_datetime(Time::midnight())))
        .or_else(|| jiff::fmt::rfc2822::parse(text).ok().map(|day| here(day.timestamp())))
        .or_else(|| german(text))
}

pub fn read(value: &Value) -> Option<DateTime> {
    match value {
        Value::String(text) => any(text),
        Value::Number(number) => {
            let number = number.as_i64()?;
            let stamp = if number > 100_000_000_000 { Timestamp::from_millisecond(number) } else { Timestamp::from_second(number) };
            Some(stamp.ok()?.to_zoned_datetime(TimeZone::system()).datetime())
        }
        Value::Object(map) => any(map.get("date")?.as_str()?),
        _ => None,
    }
}

pub fn of(value: &Value, names: &[&str]) -> Option<DateTime> {
    names.iter().find_map(|name| read(value.get(name)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn reads_the_days_iserv_writes() {
        assert_eq!(german("bis 08.12.2026 23:59 Uhr"), Some(date(2026, 12, 8).at(23, 59, 0, 0)));
        assert_eq!(german("8.12.26"), Some(date(2026, 12, 8).at(0, 0, 0, 0)));
        assert_eq!(german("08.12.2026, 07:05"), Some(date(2026, 12, 8).at(7, 5, 0, 0)));
        assert_eq!(german("Version 1.2 von 33.44.2026"), None);
        assert_eq!(any("2026-12-08"), Some(date(2026, 12, 8).at(0, 0, 0, 0)));
        assert_eq!(any("2026-12-08 08:00:00.000000"), Some(date(2026, 12, 8).at(8, 0, 0, 0)));
        let stamp = any("2026-12-01T08:00:00+01:00");
        assert_eq!(stamp, any("2026-12-01T07:00:00Z"));
        assert_eq!(stamp, any("2026-12-01T08:00:00+0100"));
        assert_eq!(stamp, read(&serde_json::json!(1796108400)));
        assert_eq!(stamp, any("Tue, 01 Dec 2026 07:00:00 GMT"));
    }
}
