//! How long ago, and calendar dates. A day number counts days since 1970-01-01 (negative before it).

/// How long ago `when` was, in the one wording all of Kiln uses ("3 h ago", "yesterday"); both in Unix seconds.
pub fn ago(when: i64, now: i64) -> String {
    let s = (now - when).max(0);
    match s {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", s / 60),
        3600..=86_399 => format!("{} h ago", s / 3600),
        86_400..=172_799 => "yesterday".into(),
        172_800..=1_209_599 => format!("{} days ago", s / 86_400),
        1_209_600..=5_183_999 => format!("{} weeks ago", s / 604_800),
        5_184_000..=31_535_999 => format!("{} months ago", s / 2_592_000),
        _ if s < 63_072_000 => "a year ago".into(),
        _ => format!("{} years ago", s / 31_536_000),
    }
}

/// `ago` for a file time (modified, saved).
pub fn ago_since(t: std::time::SystemTime) -> String {
    let when = t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    ago(when, unix_now())
}

/// Seconds since 1970-01-01, in UTC.
pub fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// An instant `secs` seconds ago, for a timer that is already due. Plain subtraction panics on Windows when the
/// computer started less than that long ago.
pub fn instant_ago(secs: u64) -> std::time::Instant {
    let now = std::time::Instant::now();
    now.checked_sub(std::time::Duration::from_secs(secs)).unwrap_or(now)
}

// The Julian day of 1970-01-01.
const UNIX_JULIAN_DAY: i64 = 2_440_588;

/// Year, month (1-12) and day of today, in UTC.
pub fn today() -> (i32, u32, u32) {
    date_of_day(unix_now().div_euclid(86400))
}

/// A day number (days since 1970-01-01) as YYYY-MM-DD.
pub fn ymd(days: i64) -> String {
    let (y, m, d) = date_of_day(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Year, month (1-12) and day for a day number; out of range (beyond year 9999) gives the nearest end.
pub fn date_of_day(days: i64) -> (i32, u32, u32) {
    let julian = days.saturating_add(UNIX_JULIAN_DAY).clamp(time::Date::MIN.to_julian_day() as i64, time::Date::MAX.to_julian_day() as i64);
    let date = time::Date::from_julian_day(julian as i32).unwrap_or(time::Date::MIN);
    (date.year(), date.month() as u32, date.day() as u32)
}

/// The day number of a "YYYY-MM-DD" text, or None if it is not a real date (2026-02-31 is refused).
pub fn day_number(s: &str) -> Option<i64> {
    if !is_date(s) {
        return None;
    }
    let month = time::Month::try_from(s[5..7].parse::<u8>().ok()?).ok()?;
    let date = time::Date::from_calendar_date(s[0..4].parse().ok()?, month, s[8..10].parse().ok()?).ok()?;
    Some(date.to_julian_day() as i64 - UNIX_JULIAN_DAY)
}

/// Whether the text has the shape of a date, YYYY-MM-DD; `day_number` also says whether that day exists.
pub fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10 && b[4] == b'-' && b[7] == b'-' && b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}
