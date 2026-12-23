use super::*;

#[test]
fn a_month_shows_only_the_weeks_it_needs() {
    for (month, monday, weeks) in [
        // Starts on a Monday and has 28 days.
        ((2027, 2), "2027-02-01", 4),
        ((2026, 12), "2026-11-30", 5),
        ((2026, 8), "2026-07-27", 6),
    ] {
        let (start, n) = page(first_of(month), first_of(next_month(month)));
        assert_eq!((ymd(start).as_str(), n), (monday, weeks), "{month:?}");
    }
}
