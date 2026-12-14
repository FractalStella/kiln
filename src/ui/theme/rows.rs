//! The selected-row look shared by list panels: a full-width SELECTED fill and a TEXT_SECONDARY edge on the left
//! (docs/design.md, Redesign system: the ember marks only what is current, not every selection).
use super::*;

const MARK_W: f32 = size::SELECTED_EDGE;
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

/// Fill the reserved slot with the selected look (SELECTED fill + edge) across the panel width.
pub fn selected_row_paint(ui: &egui::Ui, slot: egui::layers::ShapeIdx, row: Rect) {
    let (fill, bar) = selected_row_rects(row, ui.min_rect().left(), ui.max_rect().right());
    ui.painter().set(slot, egui::Shape::rect_filled(fill, ROW_ROUND, SELECTED));
    ui.painter().rect_filled(bar, ROW_ROUND, TEXT_SECONDARY);
}
