//! The History panel: every step of the model or level that can be undone.
use super::*;
use crate::ui::history_list::{self, Step};

/// What a scene's first step is called.
pub(super) const OPENED: &str = "Opened";

/// A step's words as the list and the message after an undo show them: a sentence's first letter is a capital.
pub(super) fn step_words(label: &str) -> String {
    let mut rest = label.chars();
    rest.next().map_or_else(String::new, |first| first.to_uppercase().chain(rest).collect())
}

fn step_glyph(label: &str) -> &'static str {
    match crate::theme::action_icon(label) {
        _ if label == OPENED => "open",
        "" => "edit",
        icon => icon,
    }
}

impl BuildTab {
    /// Draws the steps; whether the user went to another one.
    pub(super) fn history_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) -> bool {
        let steps: Vec<Step> = self.undo.iter().map(|s| Step { glyph: step_glyph(&s.label), text: &s.label, at: Some(s.at) }).collect();
        let kept = crate::util::text::pl(format!("History keeps the last {} step(s)", STEPS_KEPT - 1));
        let Some(to) = docks::inset(ui, |ui| history_list::show(ui, &steps, self.undo_idx, &kept)) else { return false };
        self.undo_idx = to;
        self.restore(scene, to);
        true
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/history_panel/tests.rs"]
mod tests;
