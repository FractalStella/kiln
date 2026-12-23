use super::*;

#[test]
fn every_test_of_the_filter_is_counted() {
    assert_eq!(count(&Quick::default()), 0);
    let all = Quick { overdue: true, soon: true, high: true, blocked: true, hide_done: true, who: "Ash".into(), kinds: 5 };
    assert_eq!(count(&all), 7);
}
