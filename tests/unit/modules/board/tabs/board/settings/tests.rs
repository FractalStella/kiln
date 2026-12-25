use super::*;

#[test]
fn a_limit_is_read_as_it_is_shown() {
    for (typed, value) in
        [("1 card", Some(1.0)), ("3 cards", Some(3.0)), (" 4 ", Some(4.0)), (NO_LIMIT, Some(0.0)), ("", Some(0.0)), ("a few", None)]
    {
        assert_eq!(limit(typed), value, "{typed}");
    }
}
