use super::*;

#[test]
fn the_footer_counts_the_steps_kept() {
    assert_eq!(kept_words(1), "1 step kept");
    assert_eq!(kept_words(50), "50 steps kept");
    assert_eq!(kept_words(0), "0 steps kept");
}

#[test]
fn the_undo_and_redo_tips_show_kilns_own_keys() {
    assert_eq!(with_keys("Undo Brush", "undo"), "Undo Brush  (Ctrl+Z)");
    assert_eq!(with_keys("Redo Brush", "redo"), "Redo Brush  (Ctrl+Y)");
    assert_eq!(with_keys("Nothing", "no such thing"), "Nothing");
}
