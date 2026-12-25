//! What Story remembers of its changes. An edit counts at once, so the file is unsaved from the first letter; it becomes a
//! step of undo when the pointer and the keyboard rest, or when something needs the step now.
use super::*;
use crate::ui::history::{Snapshot, Steps};
use std::sync::Arc;

const MOST_STEPS: usize = 200;
const MOST_BYTES: usize = 128 * 1024 * 1024;

pub(super) struct Past {
    steps: Steps<Arc<Dialogue>>,
    /// The story as the last step left it.
    kept: Arc<Dialogue>,
    /// The story has changed since.
    loose: bool,
    /// Goes up with every change: the tab's revision.
    changes: u64,
}

impl Past {
    pub fn new() -> Self {
        Past { steps: Steps::new(MOST_STEPS, MOST_BYTES), kept: Arc::default(), loose: false, changes: 0 }
    }
    pub fn changes(&self) -> u64 {
        self.changes
    }
    /// Something that is saved but not undone changed: a picture came back from Paint.
    pub fn touch(&mut self) {
        self.changes += 1;
    }
    /// Another story: there is nothing to undo.
    pub fn restart(&mut self, d: &Dialogue) {
        self.steps.clear();
        self.kept = Arc::new(d.clone());
        self.loose = false;
        self.changes += 1;
    }
    pub fn next(&self, redo: bool) -> UndoNext {
        let step = if redo { self.steps.redo_name().filter(|_| !self.loose) } else { self.steps.undo_name().or(self.loose.then_some("")) };
        step.map_or(UndoNext::Nothing, |name| UndoNext::Step(name.to_string()))
    }
}

impl DialogueTab {
    pub(super) fn mark_struct(&mut self) {
        self.undo.loose = true;
        self.undo.changes += 1;
    }
    pub(super) fn flush_undo(&mut self, ctx: &egui::Context) {
        if self.undo.loose && !ctx.input(|i| i.pointer.any_down()) && !ctx.text_edit_focused() {
            self.commit_now();
        }
    }
    /// Makes a step of what was changed. Only `mark_struct` says that something was: drawing puts docked nodes back under
    /// a parent that grew, and as a step that would stand in the way of every step before it.
    pub(super) fn commit_now(&mut self) {
        if !std::mem::take(&mut self.undo.loose) || *self.undo.kept == self.d {
            return;
        }
        let after = Arc::new(self.d.clone());
        let before = std::mem::replace(&mut self.undo.kept, after.clone());
        // A step shares each of its two copies with the step beside it.
        let size = serde_json::to_vec(&self.d).map_or(0, |b| b.len()) / 2;
        self.undo.steps.record(Snapshot { name: String::new(), before, after, size });
    }
    /// One step back or forward. What was typed last is a step of its own first.
    pub(super) fn step_story(&mut self, redo: bool) {
        self.commit_now();
        let mut story = self.undo.kept.clone();
        let past = &mut self.undo.steps;
        let moved = if redo { past.redo(&mut story) } else { past.undo(&mut story) };
        if moved {
            self.d = (*story).clone();
            self.undo.kept = story;
            self.undo.changes += 1;
            self.fix_refs();
        }
    }
}
