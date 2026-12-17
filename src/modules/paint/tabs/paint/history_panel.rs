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

/// What the footer says about how far back History reaches.
pub(super) fn kept_words(steps: usize) -> String {
    match steps {
        1 => "1 step kept".to_string(),
        n => format!("{n} steps kept"),
    }
}

fn row(ui: &mut egui::Ui, glyph: &str, text: &str, when: Option<&str>, current: bool, undone: bool) -> egui::Response {
    let slot = crate::theme::selected_row_slot(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), size::ROW), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, current, text));
    if current {
        crate::theme::selected_row_paint(ui, slot, r);
    } else if resp.hovered() {
        ui.painter().rect_filled(r, size::GAP_S, crate::theme::HOVER);
    }
    let (icon, words) =
        if undone { (crate::theme::TEXT_MUTED, crate::theme::TEXT_MUTED) } else { (crate::theme::glyph_tint(glyph), crate::theme::TEXT) };
    let p = ui.painter();
    crate::theme::glyph(p, glyph, pos2(r.left() + size::INSET + size::ICON / 2.0, r.center().y), icon);
    let right = r.right() - size::INSET;
    let when_w = when.map_or(0.0, |w| {
        let g = p.layout_no_wrap(w.to_string(), egui::FontId::proportional(crate::theme::text::SMALL), crate::theme::TEXT_MUTED);
        let width = g.size().x;
        p.galley(pos2(right - width, r.center().y - g.size().y / 2.0), g, crate::theme::TEXT_MUTED);
        width + size::GAP_M
    });
    let left = r.left() + size::INSET + size::ICON + size::GAP_M;
    let room = (right - when_w - left).max(0.0);
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), egui::FontId::proportional(crate::theme::text::PANEL), words);
    job.wrap = egui::text::TextWrapping::truncate_at_width(room);
    let g = p.layout_job(job);
    p.galley(pos2(left, r.center().y - g.size().y / 2.0), g, words);
    resp
}

impl Paint {
    pub(super) fn history_panel(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        let (done, undone) = d.stack.steps();
        let now = crate::util::time::unix_now();
        let mut picked = None;
        let mut step: Option<bool> = None;
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add(
            egui::Label::new(
                egui::RichText::new("Click a step to go back to it. Greyed steps are redo.")
                    .size(crate::theme::text::SMALL)
                    .color(crate::theme::TEXT_MUTED),
            )
            .wrap(),
        );
        ui.add_space(size::GAP_S);
        let list_h = (ui.available_height() - size::FOOTER).max(size::ROW);
        egui::ScrollArea::vertical()
            .max_height(list_h)
            .min_scrolled_height((size::ROW * 3.0).min(list_h))
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if row(ui, "open", "Opened", None, done.is_empty(), false).on_hover_text("Undo every step").clicked() {
                    picked = Some(0);
                }
                for (i, s) in done.iter().enumerate() {
                    let when = crate::util::time::ago(s.at, now);
                    if row(ui, s.glyph, &s.text, Some(&when), i + 1 == done.len(), false).clicked() {
                        picked = Some(i + 1);
                    }
                }
                for (i, s) in undone.iter().enumerate() {
                    let when = crate::util::time::ago(s.at, now);
                    let tip = "Undone: click to redo up to here";
                    if row(ui, s.glyph, &s.text, Some(&when), false, true).on_hover_text(tip).clicked() {
                        picked = Some(done.len() + 1 + i);
                    }
                }
            });
        ui.allocate_ui_with_layout(vec2(ui.available_width(), size::FOOTER), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = size::GAP_S;
            let undo_tip =
                if done.is_empty() { "Undo: nothing to undo".to_string() } else { format!("Undo {}", done[done.len() - 1].text) };
            if crate::theme::icon_btn_if(ui, !done.is_empty(), "undo", &with_keys(&undo_tip, "undo")).clicked() {
                step = Some(true);
            }
            let redo_tip = undone.first().map_or("Redo: nothing to redo".to_string(), |s| format!("Redo {}", s.text));
            if crate::theme::icon_btn_if(ui, !undone.is_empty(), "redo", &with_keys(&redo_tip, "redo")).clicked() {
                step = Some(false);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(kept_words(done.len() + undone.len()))
                        .size(crate::theme::text::SMALL)
                        .color(crate::theme::TEXT_MUTED),
                )
                .on_hover_text(format!("History keeps the last {} steps; each layer keeps up to 100 strokes of its own", layers::KEPT));
            });
        });
        let jumps = match (picked.and_then(|r| jump(r, done.len())), step) {
            (Some(j), _) => Some(j),
            (None, Some(back)) => Some((back, 1)),
            _ => None,
        };
        let Some((back, n)) = jumps else { return };
        self.settle_for_history(d);
        for _ in 0..n {
            if back {
                self.undo(d);
            } else {
                self.redo(d);
            }
        }
    }
}

/// `tip` and the keys Kiln gives `what` ("undo") in every module, in brackets after it.
fn with_keys(tip: &str, what: &str) -> String {
    match crate::ui::keymap::reserved_label(what) {
        Some(k) => format!("{tip}  ({k})"),
        None => tip.to_string(),
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/history_panel/tests.rs"]
mod tests;
