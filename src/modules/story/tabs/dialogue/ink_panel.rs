//! The ink text of the whole story: typing in it changes the graph, and a change of the graph is written here.
use super::*;
use crate::theme::{self, kit, size, text};
use std::time::{Duration, Instant};

/// How long typing has to rest before the text is read into the graph.
const TYPING_REST: Duration = Duration::from_millis(250);
/// About five errors; more scroll.
const ERRORS_H: f32 = 90.0;

impl DialogueTab {
    /// Reads the text into the story: as an edit of it, or as an ink file whose mistakes are gone now.
    fn apply_ink(&mut self, source: &str) -> Result<(), Vec<String>> {
        if self.ink_file {
            self.status = self.add_ink(source)?;
            self.drop_ink();
            return Ok(());
        }
        let merged = ink_merge::merge(self.ink_base.as_ref().unwrap_or(&self.d), &self.d, source)?;
        // What the next edit of this text starts from.
        self.ink_base = Some(merged.clone());
        if merged == self.d {
            return Ok(());
        }
        self.d = merged;
        self.inline = None;
        self.past.clear();
        self.fix_refs();
        self.mark_struct();
        self.commit_now();
        Ok(())
    }

    /// Forgets the ink text: it is written again when its panel shows.
    pub(super) fn drop_ink(&mut self) {
        self.ink_text = None;
        self.ink_typed = None;
        self.ink_base = None;
        self.ink_seen = None;
        self.ink_file = false;
        self.ink_discard = false;
    }

    fn write_ink(&mut self) -> String {
        self.ink_base = Some(self.d.clone());
        ink::to_ink(&self.d, "story", &self.gid)
    }

    pub(super) fn ink_editor(&mut self, ui: &mut egui::Ui) {
        let (mut words, mut errors) = match self.ink_text.take() {
            Some(kept) => kept,
            None => (self.write_ink(), vec![]),
        };
        let (state, ink) = match (errors.is_empty(), self.ink_file) {
            (true, _) => ("The graph follows as you type", DIM),
            (false, false) => ("The graph waits until this reads correctly", theme::WARNING),
            (false, true) => ("This file is added to the story when it reads correctly", theme::WARNING),
        };
        let row = vec2(ui.available_width(), size::ROW);
        ui.allocate_ui_with_layout(row, egui::Layout::right_to_left(egui::Align::Center), |ui| {
            theme::enabled_group(ui, !errors.is_empty(), "The story has everything that was typed", |ui| {
                if theme::quiet_button(ui, "Discard typed ink", "Shows the ink of the story again, as the graph is now").clicked() {
                    self.ink_discard = true;
                }
            });
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(RichText::new(state).size(text::SMALL).color(ink)).truncate());
            });
        });
        if self.ink_discard {
            let question = "Discard the ink that the story could not take? It can't be brought back.";
            match dialog::confirm(ui.ctx(), "Discard typed ink", question, "Discard") {
                Answer::Waiting => {}
                Answer::Main => {
                    self.drop_ink();
                    (words, errors) = (self.write_ink(), vec![]);
                }
                _ => self.ink_discard = false,
            }
        }
        let id = egui::Id::unique("story_ink_text");
        let font = egui::TextStyle::Monospace.resolve(ui.style());
        let mut changed = false;
        // The mistakes stand under the field, so that it never moves while somebody types.
        let below = if errors.is_empty() { 0.0 } else { ERRORS_H + size::GAP_M };
        let room = (ui.available_height() - below).max(size::ROW);
        egui::ScrollArea::vertical().id_salt("ink_text").max_height(room).auto_shrink([false, false]).show(ui, |ui| {
            let field = kit::TextEdit::multiline(&mut words)
                .id(id)
                .font(egui::FontId::new(text::BODY, font.family))
                .desired_width(f32::INFINITY)
                .desired_rows(30)
                .lock_focus(true);
            changed = ui.add(field).changed();
        });
        if !errors.is_empty() {
            egui::ScrollArea::vertical().id_salt("ink_errors").max_height(ERRORS_H).show(ui, |ui| {
                for e in &errors {
                    ui.add(egui::Label::new(RichText::new(e).size(text::SMALL).color(RED)).wrap());
                }
            });
        }
        let typing = ui.ctx().memory(|m| m.has_focus(id));
        if changed {
            self.ink_typed = Some(Instant::now());
        }
        if let Some(at) = self.ink_typed {
            if at.elapsed() >= TYPING_REST {
                self.apply_typed(&words, &mut errors);
            } else {
                ui.ctx().request_repaint_after(TYPING_REST);
            }
        }
        if self.ink_base.is_none() && errors.is_empty() {
            // An ink file was added: what shows now is the ink of the whole story.
            words = self.write_ink();
        }
        let now = Some((self.undo.changes(), self.gid.clone()));
        if self.ink_seen != now && self.ink_typed.is_none() && errors.is_empty() {
            if self.ink_seen.is_none() {
                self.ink_seen = now;
            } else if !typing && !ui.input(|i| i.pointer.any_down()) {
                words = self.write_ink();
                self.ink_seen = now;
            }
        }
        self.ink_text = Some((words, errors));
    }

    /// The panel was put away: what was typed last still reaches the graph, before the graph changes in another way.
    pub(super) fn finish_ink(&mut self) {
        if self.ink_typed.is_none() {
            return;
        }
        let Some((words, mut errors)) = self.ink_text.take() else {
            self.ink_typed = None;
            return;
        };
        self.apply_typed(&words, &mut errors);
        if self.ink_base.is_some() || !errors.is_empty() {
            self.ink_text = Some((words, errors));
        }
    }

    fn apply_typed(&mut self, words: &str, errors: &mut Vec<String>) {
        self.ink_typed = None;
        match self.apply_ink(words) {
            Ok(()) => {
                errors.clear();
                self.ink_seen = None;
            }
            Err(e) => *errors = e,
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/story/tabs/dialogue/ink_panel/tests.rs"]
mod tests;
