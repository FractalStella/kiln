//! The selected-row look shared by list panels: a full-width fill and an accent bar on the left edge.
use super::*;

/// Width of the accent bar on the left edge of a selected row.
const MARK_W: f32 = 3.0;
const ROW_ROUND: f32 = 2.0;

/// Fill and bar rectangles of a selected row spanning `left..right` at the height of `row`.
pub fn selected_row_rects(row: Rect, left: f32, right: f32) -> (Rect, Rect) {
    let fill = Rect::from_min_max(pos2(left, row.top()), pos2(right.max(left), row.bottom()));
    (fill, Rect::from_min_size(fill.min, vec2(MARK_W.min(fill.width()), fill.height())))
}

/// Reserve the spot behind a row; call before drawing the row, then pass the slot to `selected_row_paint`.
pub fn selected_row_slot(ui: &egui::Ui) -> egui::layers::ShapeIdx {
    ui.painter().add(egui::Shape::Noop)
}

/// Fill the reserved slot with the selected look (theme selected surface + accent bar) across the panel width.
pub fn selected_row_paint(ui: &egui::Ui, slot: egui::layers::ShapeIdx, row: Rect) {
    let (fill, bar) = selected_row_rects(row, ui.min_rect().left(), ui.max_rect().right());
    ui.painter().set(slot, egui::Shape::rect_filled(fill, ROW_ROUND, SURFACE_SELECTED));
    ui.painter().rect_filled(bar, ROW_ROUND, ACCENT);
}
