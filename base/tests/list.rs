use kiln_base::list::range_between;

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
