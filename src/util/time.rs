pub fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

// Calendar dates: a day number counts days since 1970-01-01 (negative before it).
const UNIX_JULIAN_DAY: i64 = 2_440_588;

pub fn today() -> (i32, u32, u32) {
    civil(unix_now().div_euclid(86400))
}

// Year, month (1-12) and day for a day number; out of range (beyond year 9999) gives the nearest end.
pub fn civil(days: i64) -> (i32, u32, u32) {
    let julian = (days + UNIX_JULIAN_DAY).clamp(time::Date::MIN.to_julian_day() as i64, time::Date::MAX.to_julian_day() as i64);
    let date = time::Date::from_julian_day(julian as i32).unwrap_or(time::Date::MIN);
    (date.year(), date.month() as u32, date.day() as u32)
}

// The day number of a "YYYY-MM-DD" text, or None if it is not a real date (2026-02-31 is refused).
pub fn days(s: &str) -> Option<i64> {
    if !is_date(s) {
        return None;
    }
    let month = time::Month::try_from(s[5..7].parse::<u8>().ok()?).ok()?;
    let date = time::Date::from_calendar_date(s[0..4].parse().ok()?, month, s[8..10].parse().ok()?).ok()?;
    Some(date.to_julian_day() as i64 - UNIX_JULIAN_DAY)
}

pub fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10 && b[4] == b'-' && b[7] == b'-' && b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}
