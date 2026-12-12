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
