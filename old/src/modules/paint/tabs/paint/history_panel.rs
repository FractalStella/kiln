//! The History tab beside Layers (QA-0189): every undo step of the canvas, oldest first, the current one selected and
//! the steps a Redo brings back greyed. A click goes back or forward to that step.
use super::*;
use crate::ui::history_list::{self, Step};

/// How many undo (true) or redo (false) presses a click on row `row` needs; row 0 is the opened canvas, rows
/// `1..=done` the steps done, the rest the steps undone.
pub(super) fn jump(row: usize, done: usize) -> Option<(bool, usize)> {
    match row.cmp(&done) {
        std::cmp::Ordering::Less => Some((true, done - row)),
        std::cmp::Ordering::Equal => None,
        std::cmp::Ordering::Greater => Some((false, row - done)),
    }
}

impl Paint {
    pub(super) fn history_panel(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        let (done, undone) = d.stack.steps();
        let mut steps = vec![Step { glyph: "open", text: "Opened", at: None }];
        steps.extend(done.iter().chain(&undone).map(|s| Step { glyph: s.glyph, text: &s.text, at: Some(s.at) }));
        let kept = crate::util::text::pl(format!(
            "History keeps the last {} step(s); each layer keeps up to 100 strokes of its own",
            layers::KEPT
        ));
        let picked = history_list::show(ui, &steps, done.len(), &kept);
        let Some((back, n)) = picked.and_then(|r| jump(r, done.len())) else { return };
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

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/history_panel/tests.rs"]
mod tests;
