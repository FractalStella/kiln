use super::*;

#[test]
fn an_empty_name_shows_as_untitled() {
    assert_eq!(or_untitled(""), "Untitled");
    assert_eq!(or_untitled("  "), "Untitled");
    assert_eq!(or_untitled("Hero"), "Hero");
}

#[test]
fn network_advice_names_the_likely_cause() {
    let clock = network_advice("invalid peer certificate: UnknownIssuer");
    let connection = network_advice("Dns Failed: resolve host");
    let other = network_advice("status code 500");
    assert!(clock.contains("clock"));
    assert!(connection.contains("internet connection"));
    for raw in ["Connection timed out", "bad proxy", "Timeout", "network unreachable"] {
        assert_eq!(network_advice(raw), connection, "{raw}");
    }
    assert_ne!(other, connection);
}

#[test]
fn zero_has_no_minus_sign() {
    for (number, read) in [("-0.00", "0.00"), ("-0", "0"), ("−0,0", "0,0"), ("-0.01", "-0.01"), ("0.5", "0.5")] {
        assert_eq!(no_minus_zero(number.into()), read);
    }
}

#[test]
fn shift_click_takes_everything_between() {
    let order = ["a", "b", "c", "d"];
    assert_eq!(range_between(&order, "b", "d"), ["b", "c", "d"]);
    assert_eq!(range_between(&order, "d", "b"), ["b", "c", "d"], "upwards too, still in list order");
    assert_eq!(range_between(&order, "c", "c"), ["c"]);
}

#[test]
fn a_row_that_is_gone_leaves_only_the_clicked_one() {
    assert_eq!(range_between(&[1, 2, 3], 9, 2), [2]);
    assert_eq!(range_between(&[1, 2, 3], 1, 9), [9]);
    assert_eq!(range_between(&[], 1, 2), [2]);
}
