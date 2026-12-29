use jiff::civil::{Date, DateTime};
use vibesert_core::day::now;
use vibesert_lang::{code, t, tf};

pub const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
pub const SHORT: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
pub const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

pub fn weekday(date: Date) -> usize {
    date.weekday().to_monday_zero_offset() as usize
}

pub fn month(date: Date) -> &'static str {
    t(MONTHS[date.month() as usize - 1])
}

pub fn clock(day: DateTime) -> String {
    format!("{:02}:{:02}", day.hour(), day.minute())
}

pub fn long(date: Date) -> String {
    match code() {
        "de" => format!("{}, {}. {}", t(DAYS[weekday(date)]), date.day(), month(date)),
        _ => format!("{}, {} {}", t(DAYS[weekday(date)]), month(date), date.day()),
    }
}

pub fn brief(date: Date) -> String {
    let short: String = month(date).chars().take(3).collect();
    let base = if code() == "de" { format!("{}. {short}", date.day()) } else { format!("{short} {}", date.day()) };
    if date.year() == now().year() { base } else { format!("{base} {}", date.year()) }
}

pub fn away(date: Date) -> i32 {
    now().date().until(date).map_or(0, |span| span.get_days())
}

pub fn near(date: Date) -> String {
    match away(date) {
        0 => t("Today").into(),
        1 => t("Tomorrow").into(),
        -1 => t("Yesterday").into(),
        2..=6 => t(DAYS[weekday(date)]).into(),
        _ => brief(date),
    }
}

pub fn stamp(day: DateTime) -> String {
    if away(day.date()) == 0 { clock(day) } else { near(day.date()) }
}

pub fn whole(day: DateTime) -> String {
    if day.time() == jiff::civil::Time::midnight() { near(day.date()) } else { tf("{}, {}", &[&near(day.date()), &clock(day)]) }
}

pub fn full(day: DateTime) -> String {
    tf("{}, {}", &[&format!("{} {}", long(day.date()), day.year()), &clock(day)])
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_quoted_date_stays_true() {
        let text = super::full(jiff::civil::date(2026, 12, 29).at(7, 12, 0, 0));
        assert!(text.contains("2026") && text.contains("29") && text.ends_with("07:12"), "{text}");
    }

    #[test]
    fn day_names_are_translated() {
        assert!(super::DAYS.iter().chain(&super::SHORT).chain(&super::MONTHS).all(|name| vibesert_lang::known(name)));
    }
}
