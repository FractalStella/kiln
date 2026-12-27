#[test]
fn length_limits() {
    assert!(super::fits_length(3 * 86400, 0.0, 0.0) && super::fits_length(3 * 86400, 2.0, 3.0));
    assert!(!super::fits_length(3 * 86400, 4.0, 0.0) && !super::fits_length(9 * 86400, 0.0, 7.0) && !super::fits_length(0, 0.0, 7.0));
}
#[test]
fn reads_the_calendar() {
    let html = r#"<script>R.Jam.FilteredJamCalendar({"jams":[{"url":"\/jam\/1-bit-jam-15","ranked":true,"joined":238,"title":"1-BIT JAM 15","voting_end_date":"2026-11-06 18:45:00","id":410770,"start_date":"2026-10-26 18:45:00","end_date":"2026-11-02 18:45:00","featured":1,"hue":176,"short_text":"Two colors"},{"url":"\/jam\/x","title":"Lewd Jam","id":2,"no_ai":true,"start_date":"2026-11-20 00:00:00","end_date":"2026-11-23 00:00:00","joined":5}],"search_url":"\/jams\/search"}, ...)</script>"#;
    let v = super::parse_list(html).unwrap();
    assert_eq!(v.len(), 2);
    assert_eq!((v[0].url.as_str(), v[0].joined, v[0].ranked, v[0].featured), ("https://itch.io/jam/1-bit-jam-15", 238, true, true));
    assert!(v[1].no_ai);
    assert_eq!(super::length_text(super::length(&v[1])), "72h");
    assert_eq!(super::length_text(super::length(&v[0])), "7 days");
    let (t, _, f) = super::nsfw_badge(&v[1], None);
    assert_eq!(f, 1, "{t}");
}
