use super::selected_row_rects;
use egui::{Rect, pos2, vec2};

#[test]
fn selected_row_spans_the_panel_with_a_bar_on_the_left() {
    let row = Rect::from_min_size(pos2(30.0, 10.0), vec2(40.0, 20.0));
    let (fill, bar) = selected_row_rects(row, 5.0, 200.0);
    assert_eq!(fill, Rect::from_min_max(pos2(5.0, 10.0), pos2(200.0, 30.0)));
    assert_eq!(bar.min, fill.min);
    assert_eq!(bar.height(), fill.height());
    assert!(bar.width() < fill.width());
}

#[test]
fn selected_row_in_a_tiny_panel_does_not_invert() {
    let row = Rect::from_min_size(pos2(0.0, 0.0), vec2(10.0, 10.0));
    let (fill, bar) = selected_row_rects(row, 8.0, 2.0);
    assert_eq!(fill.width(), 0.0);
    assert_eq!(bar.width(), 0.0);
}
