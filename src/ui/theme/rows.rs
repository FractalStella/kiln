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

/// Which edge of a dragged-onto item a drop lands at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DropEdge {
    Above,
    Below,
    Left,
    Right,
}

/// The line that shows where a dragged item lands: along `edge` of `r`, half a small gap outside it. Every reorderable
/// list and column draws this one line, so a drop looks the same everywhere.
pub fn drop_line(p: &egui::Painter, r: egui::Rect, edge: DropEdge) {
    use egui::pos2;
    let gap = super::size::GAP_S / 2.0;
    let line = match edge {
        DropEdge::Above => [pos2(r.left(), r.top() - gap), pos2(r.right(), r.top() - gap)],
        DropEdge::Below => [pos2(r.left(), r.bottom() + gap), pos2(r.right(), r.bottom() + gap)],
        DropEdge::Left => [pos2(r.left() - gap, r.top()), pos2(r.left() - gap, r.bottom())],
        DropEdge::Right => [pos2(r.right() + gap, r.top()), pos2(r.right() + gap, r.bottom())],
    };
    p.line_segment(line, egui::Stroke::new(super::size::SELECTED_EDGE, super::TEXT));
}
