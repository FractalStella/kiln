use super::*;

/// The shipped wall: Art 5, Planning 4, 3D 1 over Levels 1, Writing 1 over Kiln 1 and Forge 1.
fn full_wall() -> Vec<Vec<usize>> {
    vec![vec![5], vec![4], vec![1, 1], vec![1, 1]]
}

const TOP_BAR: f32 = 36.0;

#[test]
fn home_fits_1366_by_768_without_scrolling() {
    let h = content_height(1, true, &full_wall());
    assert!(h + TOP_BAR <= 768.0, "Home needs {h} px under a {TOP_BAR} px bar");
}

#[test]
fn two_rows_of_pins_still_fit_a_768_screen() {
    assert!(content_height(2, true, &full_wall()) + TOP_BAR <= 768.0);
}

#[test]
fn the_wall_is_as_tall_as_its_tallest_column() {
    let one = wall_height(&[vec![1]]);
    assert_eq!(wall_height(&[vec![1], vec![1, 1]]), 2.0 * one);
    assert_eq!(wall_height(&[]), 0.0);
}

#[test]
fn a_recent_picture_fits_inside_its_card() {
    assert!(THUMB_INSET * 2.0 < RECENT_H);
    assert!(THUMB_W + THUMB_INSET * 2.0 < 230.0);
}
