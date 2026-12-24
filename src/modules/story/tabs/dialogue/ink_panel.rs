//! The ink text of the whole story: typing in it changes the graph, and a change of the graph is written here.
use super::*;
use crate::theme::{self, kit, text};
use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant};

/// How long typing has to rest before the text is read into the graph.
const TYPING_REST: Duration = Duration::from_millis(250);
/// How often a changed graph is written into the text.
const LOOK_AGAIN: Duration = Duration::from_millis(400);
/// About five errors; more scroll.
const ERRORS_H: f32 = 90.0;

impl DialogueTab {
    pub(super) fn apply_ink(&mut self, source: &str) -> Result<(), Vec<String>> {
        let mut new = ink_read::from_ink(source, &self.d)?;
        for g in &mut new.graphs {
            let kept = self.d.graphs.iter().find(|o| o.name == g.name).is_some_and(|old| ink_read::keep_places(g, old));
            if !kept {
                model::auto_layout(g, &|n| (canvas::node_w(n.ty), canvas::node_h(n)));
            }
        }
        let old_name = self.gi().map(|gi| self.d.graphs[gi].name.clone());
        self.d = new;
        self.gid = old_name
            .and_then(|n| self.d.graphs.iter().find(|g| g.name == n).map(|g| g.id.clone()))
            .or_else(|| self.d.graphs.first().map(|g| g.id.clone()))
            .unwrap_or_default();
        self.sel.clear();
        self.more.clear();
        self.inline = None;
        self.runner = None;
        self.past.clear();
        self.stage = Stage::default();
        self.cv.open_next = true;
        self.fix_refs();
        self.mark_struct();
        self.commit_now();
        Ok(())
    }

    pub(super) fn ink_editor(&mut self, ui: &mut egui::Ui) {
        let kept = self.ink_text.take();
        let (mut words, mut errors) = kept.unwrap_or_else(|| (ink::to_ink(&self.d, "story", &self.gid), vec![]));
        let (state, ink) = if errors.is_empty() {
            ("The graph follows as you type", DIM)
        } else {
            ("The graph waits until this reads correctly", theme::WARNING)
        };
        ui.label(RichText::new(state).size(text::SMALL).color(ink));
        if !errors.is_empty() {
            egui::ScrollArea::vertical().id_salt("ink_errors").max_height(ERRORS_H).show(ui, |ui| {
                for e in &errors {
                    ui.add(egui::Label::new(RichText::new(e).size(text::SMALL).color(RED)).wrap());
                }
            });
        }
        let id = egui::Id::unique("story_ink_text");
        let font = egui::TextStyle::Monospace.resolve(ui.style());
        let mut changed = false;
        egui::ScrollArea::vertical().id_salt("ink_text").auto_shrink([false, false]).show(ui, |ui| {
            let field = kit::TextEdit::multiline(&mut words)
                .id(id)
                .font(egui::FontId::new(text::BODY, font.family))
                .desired_width(f32::INFINITY)
                .desired_rows(30)
                .lock_focus(true);
            changed = ui.add(field).changed();
        });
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
        if self.ink_seen.1.is_none_or(|t| t.elapsed() >= LOOK_AGAIN) && self.ink_typed.is_none() {
            let now = ink::to_ink(&self.d, "story", &self.gid);
            let mut h = std::collections::hash_map::DefaultHasher::new();
            now.hash(&mut h);
            let seen = h.finish();
            if self.ink_seen.1.is_some() && seen != self.ink_seen.0 && !typing && errors.is_empty() {
                words = now;
            }
            self.ink_seen = (seen, Some(Instant::now()));
            ui.ctx().request_repaint_after(LOOK_AGAIN);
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
        self.ink_text = Some((words, errors));
    }

    fn apply_typed(&mut self, words: &str, errors: &mut Vec<String>) {
        self.ink_typed = None;
        // The view stays where it is while the text is typed.
        let open = self.cv.open_next;
        match self.apply_ink(words) {
            Ok(()) => {
                self.cv.open_next = open;
                errors.clear();
                self.ink_seen.1 = None;
            }
            Err(e) => *errors = e,
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/story/tabs/dialogue/ink_panel/tests.rs"]
mod tests;
