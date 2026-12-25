use super::thumbs::{THUMB_EVERY, ThumbWait, thumb_wait};
use super::*;
#[test]
fn a_dragged_layer_drops_on_the_row_under_the_pointer_and_clamps_past_the_ends() {
    let row = |k: usize, top: f32| (k, egui::Rect::from_min_size(egui::pos2(0.0, top), egui::vec2(100.0, 40.0)));
    let rows = [row(2, 0.0), row(1, 40.0), row(0, 80.0)];
    assert_eq!(drop_slot(&rows, -30.0), Some(2));
    assert_eq!(drop_slot(&rows, 10.0), Some(2));
    assert_eq!(drop_slot(&rows, 41.0), Some(1));
    assert_eq!(drop_slot(&rows, 119.0), Some(0));
    assert_eq!(drop_slot(&rows, 500.0), Some(0));
    assert_eq!(drop_slot(&[], 5.0), None);
}
#[test]
fn a_drop_on_a_folder_goes_inside_from_the_lower_half_and_over_it_from_the_upper_half() {
    use layers::Place;
    assert_eq!(drop_place(true, true, true), Place::Into);
    assert_eq!(drop_place(true, false, false), Place::Above);
    assert_eq!(drop_place(false, true, true), Place::Above);
    assert_eq!(drop_place(false, false, false), Place::Below);
}

#[test]
fn menu_labels_count_the_picked_layers() {
    assert_eq!(for_picks("Delete", 1, "layer"), "Delete layer");
    assert_eq!(for_picks("Group", 3, "folder"), "Group 3 layers");
}

#[test]
fn a_menu_acts_on_every_pick_only_from_a_picked_row() {
    assert_eq!(targets(&[4, 7], 7), vec![4, 7]);
    assert_eq!(targets(&[4, 7], 9), vec![9]);
    assert_eq!(targets(&[4], 4), vec![4]);
}

#[test]
fn shift_click_picks_every_listed_row_between() {
    let rows = [9, 5, 3, 1];
    assert_eq!(crate::util::list::range_between(&rows, 5, 1), vec![5, 3, 1]);
    assert_eq!(crate::util::list::range_between(&rows, 1, 9), vec![9, 5, 3, 1]);
    assert_eq!(crate::util::list::range_between(&rows, 2, 3), vec![3], "a current layer folded away picks the clicked row alone");
}
#[test]
fn a_changing_preview_is_remade_at_most_every_quarter_second() {
    use std::time::Duration;
    assert_eq!(thumb_wait(3, Duration::from_millis(10), 3), ThumbWait::Ready);
    assert_eq!(thumb_wait(3, Duration::from_millis(100), 4), ThumbWait::Later(THUMB_EVERY - Duration::from_millis(100)));
    assert_eq!(thumb_wait(3, THUMB_EVERY, 4), ThumbWait::Remake);
}
