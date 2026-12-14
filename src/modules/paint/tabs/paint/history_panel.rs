//! The History tab beside Layers (QA-0189): every undo step of the canvas, oldest first, the current one selected and
//! the steps a Redo brings back greyed. A click goes back or forward to that step.
use super::*;
use crate::theme::size;

/// How many undo (true) or redo (false) presses a click on row `row` needs; row 0 is the opened canvas, rows
/// `1..=done` the steps done, the rest the steps undone.
pub(super) fn jump(row: usize, done: usize) -> Option<(bool, usize)> {
    match row.cmp(&done) {
        std::cmp::Ordering::Less => Some((true, done - row)),
        std::cmp::Ordering::Equal => None,
        std::cmp::Ordering::Greater => Some((false, row - done)),
    }
}

fn row(ui: &mut egui::Ui, glyph: &str, text: &str, current: bool, undone: bool) -> egui::Response {
    let slot = crate::theme::selected_row_slot(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), size::ROW), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, current, text));
    if current {
        crate::theme::selected_row_paint(ui, slot, r);
    } else if resp.hovered() {
        ui.painter().rect_filled(r, size::GAP_S, crate::theme::HOVER);
    }
    let (icon, words) =
        if undone { (crate::theme::TEXT_MUTED, crate::theme::TEXT_MUTED) } else { (crate::theme::GROUP_6, crate::theme::TEXT) };
    let p = ui.painter();
    crate::theme::glyph(p, glyph, pos2(r.left() + size::INSET + size::ICON / 2.0, r.center().y), icon);
    p.text(
        pos2(r.left() + size::INSET + size::ICON + size::GAP_M, r.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        egui::FontId::proportional(crate::theme::text::BODY),
        words,
    );
    resp
}

impl Paint {
    pub(super) fn history_panel(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        let (done, undone) = d.stack.steps();
        let mut picked = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if row(ui, "open", "Opened", done.is_empty(), false).on_hover_text("Undo every step").clicked() {
                picked = Some(0);
            }
            for (i, (glyph, text)) in done.iter().enumerate() {
                if row(ui, glyph, text, i + 1 == done.len(), false).clicked() {
                    picked = Some(i + 1);
                }
            }
            for (i, (glyph, text)) in undone.iter().enumerate() {
                let tip = "Undone: click to redo up to here";
                if row(ui, glyph, text, false, true).on_hover_text(tip).clicked() {
                    picked = Some(done.len() + 1 + i);
                }
            }
        });
        let Some((back, n)) = picked.and_then(|r| jump(r, done.len())) else { return };
        for _ in 0..n {
            if back {
                self.undo(d);
            } else {
                self.redo(d);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/history_panel/tests.rs"]
mod tests;
