use super::*;

#[test]
fn the_wall_is_as_tall_as_its_tallest_column() {
    let one = wall_height(&[vec![1]]);
    assert_eq!(wall_height(&[vec![1], vec![1, 1]]), 2.0 * one);
    assert_eq!(wall_height(&[]), 0.0);
}
