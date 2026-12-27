use chrono::{Datelike, Local, LocalResult, NaiveDate, TimeZone, Timelike};

const DAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

fn local_date(ms: i64) -> Option<NaiveDate> {
    match Local.timestamp_millis_opt(ms) {
        LocalResult::Single(at) | LocalResult::Ambiguous(at, _) => Some(at.date_naive()),
        LocalResult::None => None,
    }
}

pub fn day_start(ms: i64) -> i64 {
    let Some(date) = local_date(ms) else {
        return ms;
    };
    date.and_hms_opt(0, 0, 0)
        .and_then(|midnight| Local.from_local_datetime(&midnight).earliest())
        .map_or(ms, |at| at.timestamp_millis())
}

pub(in crate::pages) fn next_day_start(start: i64) -> i64 {
    let Some(next) = local_date(start).and_then(|date| date.succ_opt()) else {
        return start.saturating_add(86_400_000);
    };
    next.and_hms_opt(0, 0, 0)
        .and_then(|midnight| Local.from_local_datetime(&midnight).earliest())
        .map_or(start.saturating_add(86_400_000), |at| at.timestamp_millis())
}

pub fn day_label(start: i64, now: i64) -> String {
    let Some(date) = local_date(start) else {
        return String::new();
    };
    let full = format!(
        "{}, {} {}, {}",
        DAYS[date.weekday().num_days_from_sunday() as usize],
        MONTHS[date.month0() as usize],
        date.day(),
        date.year()
    );
    let today = day_start(now);
    if start == today {
        format!("Today – {full}")
    } else if start == day_start(today - 1) {
        format!("Yesterday – {full}")
    } else {
        full
    }
}

pub(in crate::pages) fn library_date(ms: i64, now: i64, short: bool) -> String {
    use crate::i18n::{t, tf};
    let Some(date) = local_date(ms) else {
        return t("Earlier").to_owned();
    };
    let Some(today) = local_date(now) else {
        return day_label(day_start(ms), now);
    };
    let relative = if date == today {
        Some(t("Today"))
    } else if Some(date) == today.pred_opt() {
        Some(t("Yesterday"))
    } else {
        None
    };
    if short && let Some(label) = relative {
        return label.to_owned();
    }
    let month = t(MONTHS[date.month0() as usize]);
    let mut label = tf(
        "{day} {month}",
        &[("day", &date.day().to_string()), ("month", month)],
    );
    if let Some(relative) = relative {
        return tf(
            "{relative}, {date}",
            &[("relative", relative), ("date", &label)],
        );
    }
    if today.year() != date.year() {
        label.push_str(&format!(" {}", date.year()));
    }
    label
}

pub(in crate::pages) fn library_time(ms: i64) -> String {
    Local
        .timestamp_millis_opt(ms)
        .earliest()
        .map(|at| format!("{:02}:{:02}", at.hour(), at.minute()))
        .unwrap_or_default()
}

pub fn time_label(ms: i64) -> String {
    let at = match Local.timestamp_millis_opt(ms) {
        LocalResult::Single(at) | LocalResult::Ambiguous(at, _) => at,
        LocalResult::None => return String::new(),
    };
    let hour = at.hour();
    let twelve = if hour % 12 == 0 { 12 } else { hour % 12 };
    let half = if hour < 12 { "AM" } else { "PM" };
    format!("{twelve}:{:02} {half}", at.minute())
}
