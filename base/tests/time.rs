use kiln_base::time::*;
use std::time::{Duration, UNIX_EPOCH};

const DAY: i64 = 86_400;

#[test]
fn ago_reads_the_same_everywhere() {
    for (secs, said) in [
        (0, "just now"),
        (59, "just now"),
        (60, "1 min ago"),
        (3600, "1 h ago"),
        (DAY - 1, "23 h ago"),
        (DAY, "yesterday"),
        (2 * DAY, "2 days ago"),
        (13 * DAY, "13 days ago"),
        (14 * DAY, "2 weeks ago"),
        (60 * DAY - 1, "8 weeks ago"),
        (60 * DAY, "2 months ago"),
        (365 * DAY - 1, "12 months ago"),
        (365 * DAY, "a year ago"),
        (730 * DAY - 1, "a year ago"),
        (730 * DAY, "2 years ago"),
    ] {
        assert_eq!(ago(1_000_000_000 - secs, 1_000_000_000), said, "{secs} s");
    }
    assert_eq!(ago(10, 5), "just now", "a time in the future reads as now");
}

#[test]
fn a_file_time_reads_like_any_other() {
    let two_hours_ago = UNIX_EPOCH + Duration::from_secs(unix_now() as u64 - 2 * 3600);
    assert_eq!(ago_since(two_hours_ago), "2 h ago");
    assert_eq!(ago_since(UNIX_EPOCH - Duration::from_secs(5)), ago(0, unix_now()), "before 1970 counts as 1970");
}

#[test]
fn a_past_instant_is_that_old_and_never_panics() {
    assert!(instant_ago(1).elapsed() >= Duration::from_secs(1));
    instant_ago(u64::MAX / 4);
    assert!(instant_ago(0).elapsed() < Duration::from_secs(5));
}

#[test]
fn today_is_the_day_of_now() {
    let before = unix_now().div_euclid(DAY);
    let (y, m, d) = today();
    let read = day_number(&format!("{y:04}-{m:02}-{d:02}")).unwrap();
    assert!((before..=unix_now().div_euclid(DAY)).contains(&read));
}

#[test]
fn days_and_dates_go_both_ways() {
    for (day, date) in [(0, "1970-01-01"), (-1, "1969-12-31"), (19_782, "2024-02-29"), (20_770, "2026-11-13")] {
        assert_eq!(ymd(day), date);
        assert_eq!(day_number(date), Some(day));
    }
    assert_eq!(date_of_day(19_782), (2024, 2, 29));
}

#[test]
fn a_day_out_of_range_gives_the_nearest_end() {
    assert_eq!(date_of_day(i64::MAX), (9999, 12, 31));
    assert_eq!(date_of_day(i64::MIN).0, -9999);
}

#[test]
fn days_that_do_not_exist_are_refused() {
    for wrong in ["2026-02-31", "2025-02-29", "2026-13-01", "2026-00-10", "13/11/2026", "2026-1-1", ""] {
        assert_eq!(day_number(wrong), None, "{wrong}");
    }
}

#[test]
fn is_date_looks_at_the_shape_only() {
    assert!(is_date("2026-11-13"));
    assert!(is_date("2026-02-31"));
    for wrong in ["13/11/2026", "2026-11-1", "2026-11-13 ", "2026-1a-13", ""] {
        assert!(!is_date(wrong), "{wrong}");
    }
}

#[test]
fn now_is_the_clock_of_the_computer() {
    let clock = || UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs() as i64);
    let before = clock();
    let now = unix_now();
    assert!((before..=clock()).contains(&now), "{now} is not the present");
}
