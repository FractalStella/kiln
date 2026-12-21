use super::*;

#[test]
fn a_click_on_an_older_step_undoes_back_to_it() {
    assert_eq!(jump(0, 3), Some((true, 3)));
    assert_eq!(jump(2, 3), Some((true, 1)));
}

#[test]
fn a_click_on_the_current_step_does_nothing() {
    assert_eq!(jump(3, 3), None);
}

#[test]
fn a_click_on_an_undone_step_redoes_up_to_it() {
    assert_eq!(jump(4, 3), Some((false, 1)));
    assert_eq!(jump(6, 3), Some((false, 3)));
}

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
