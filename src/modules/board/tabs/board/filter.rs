//! The filter: a small card under its button. Pinned it is a panel, so the board changes in view.
use super::*;
use crate::theme::size;
use eframe::egui::Ui;

/// Two chips beside each other.
const COLUMNS: usize = 2;

/// How many tests are on.
pub(super) fn count(q: &Quick) -> usize {
    let tests = [q.overdue, q.soon, q.high, q.blocked, q.hide_done, !q.who.is_empty(), q.kinds != 0];
    tests.iter().filter(|on| **on).count()
}

/// Chips in two columns of one width: `chip` draws number `i`, as wide as it is told.
fn chips(ui: &mut Ui, n: usize, mut chip: impl FnMut(&mut Ui, usize, f32)) {
    let width = (ui.available_width() - size::GAP_S * (COLUMNS - 1) as f32) / COLUMNS as f32;
    for row in (0..n).step_by(COLUMNS) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = size::GAP_S;
            for i in row..(row + COLUMNS).min(n) {
                chip(ui, i, width);
            }
        });
    }
}

impl Board {
    pub(super) fn filter_rows(&mut self, ui: &mut Ui) {
        let Some(bd) = self.doc.boards.get(self.active) else { return };
        let q = &mut self.quick;
        ui.spacing_mut().item_spacing.y = size::GAP_S;
        theme::section(ui, "Show only");
        let mut tests = [
            (&mut q.overdue, "Overdue", "Its due date has passed and it is not done"),
            (&mut q.soon, "Due soon", "Due in the next 7 days"),
            (&mut q.high, "High and urgent", "Of high or urgent priority"),
            (&mut q.blocked, "Blocked", "Held up by a card that is not done"),
            (&mut q.hide_done, "Hide done cards", "Hides the cards in done columns"),
        ];
        chips(ui, tests.len(), |ui, i, width| {
            let (on, name, tip) = &mut tests[i];
            if ui.add(theme::kit::Button::new(*name).selected(**on).wide(width)).on_hover_text(*tip).clicked() {
                **on = !**on;
            }
        });
        theme::section(ui, "Owner");
        ui.spacing_mut().combo_width = ui.available_width();
        if let Some(who) = fields::owner(ui, &fields::owners(bd), Some(&q.who), "Anyone", "") {
            q.who = who;
        }
        theme::section(ui, "Type");
        let names = bd.kind_names();
        chips(ui, names.len(), |ui, i, width| {
            let bit = 1 << i;
            let face = (marks::atom(move |p, r| paint_kind(p, r, i as u8)), names[i].as_str());
            if ui.add(theme::kit::Button::new(face).selected(q.kinds & bit != 0).wide(width)).clicked() {
                q.kinds ^= bit;
            }
        });
        ui.add_space(size::GAP_S);
        let on = count(q) > 0;
        if theme::btn_if(ui, on, "Clear filters").on_disabled_hover_text("No filters are on").clicked() {
            *q = Quick::default();
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/board/tabs/board/filter/tests.rs"]
mod tests;
