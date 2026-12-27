//! The clock, "2 hours ago" and calendar dates. A day number counts the days since 1970-01-01 (negative before it).

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Says how long ago a moment was: "just now", "5 minutes ago", "2 days ago". Both times are in Unix seconds.
pub fn ago(when: i64, now: i64) -> String {
    let past = Duration::from_secs(now.saturating_sub(when).max(0) as u64);
    timeago::Formatter::new().min_unit(timeago::TimeUnit::Minutes).too_low("just now").convert(past)
}

/// Says how long ago a file time was (when it was saved, for example).
pub fn ago_since(t: SystemTime) -> String {
    ago(unix_seconds(t), unix_now())
}

/// Gives the current time, in seconds since 1970-01-01 (UTC).
pub fn unix_now() -> i64 {
    unix_seconds(SystemTime::now())
}

/// Turns a system time into seconds since 1970-01-01; anything earlier counts as 0.
fn unix_seconds(t: SystemTime) -> i64 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Gives the moment `secs` seconds ago, to start a timer that is already due.
pub fn instant_ago(secs: u64) -> Instant {
    let now = Instant::now();
    // Plain subtraction panics on Windows when the computer started less than that long ago.
    now.checked_sub(Duration::from_secs(secs)).unwrap_or(now)
}

/// The day number of 1970-01-01 in the `time` crate, which counts from another start (Julian days).
const UNIX_JULIAN_DAY: i64 = 2_440_588;

/// Gives the year, month (1-12) and day of today, in UTC.
pub fn today() -> (i32, u32, u32) {
    date_of_day(unix_now().div_euclid(86400))
}

/// Writes a day number as a date: 0 is "1970-01-01".
pub fn ymd(days: i64) -> String {
    let (y, m, d) = date_of_day(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Gives the year, month (1-12) and day of a day number. Past year 9999 it stops at the last day.
pub fn date_of_day(days: i64) -> (i32, u32, u32) {
    let julian = days.saturating_add(UNIX_JULIAN_DAY).clamp(time::Date::MIN.to_julian_day() as i64, time::Date::MAX.to_julian_day() as i64);
    let date = time::Date::from_julian_day(julian as i32).unwrap_or(time::Date::MIN);
    (date.year(), date.month() as u32, date.day() as u32)
}

/// Reads a date such as "2026-12-27" as a day number. None when that day does not exist (2026-02-31).
pub fn day_number(s: &str) -> Option<i64> {
    if !is_date(s) {
        return None;
    }
    let month = time::Month::try_from(s[5..7].parse::<u8>().ok()?).ok()?;
    let date = time::Date::from_calendar_date(s[0..4].parse().ok()?, month, s[8..10].parse().ok()?).ok()?;
    Some(date.to_julian_day() as i64 - UNIX_JULIAN_DAY)
}

/// Tells whether a text looks like a date, YYYY-MM-DD. It does not check that the day exists: `day_number` does.
pub fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10 && b[4] == b'-' && b[7] == b'-' && b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}
