use super::*;

#[test]
fn the_longest_number_has_every_digit_of_the_range() {
    assert_eq!(longest_number((0.0, 9.0), 0), "0");
    assert_eq!(longest_number((0.0, 100.0), 1), "000.0");
    assert_eq!(longest_number((-180.0, 180.0), 0), "-000");
    assert_eq!(longest_number((-1.0, 1.0), 2), "-0.00");
    // Not a range a number is typed in, only a guard.
    assert_eq!(longest_number((f64::NEG_INFINITY, f64::INFINITY), 0), "");
    assert_eq!(longest_number((0.0, 1e12), 0), "");
}
