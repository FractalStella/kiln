//! What Board remembers of its changes. An edit counts at once, so the file is unsaved from the first letter; it becomes a
//! step of undo when the pointer and the keyboard rest, or when something needs the step now. What is open, picked and
//! filtered stays as it is through an undo.
use super::*;
use crate::modules::UndoNext;
use crate::ui::history::{Snapshot, Steps};

const MOST_STEPS: usize = 200;
const MOST_BYTES: usize = 64 * 1024 * 1024;

pub(super) struct Past {
    steps: Steps<Arc<Doc>>,
    /// The boards as the last step left them.
    kept: Arc<Doc>,
    /// The boards as the last frame left them.
    seen: Doc,
    /// They have changed since the last step.
    loose: bool,
    /// Goes up with every change: the tab's revision.
    changes: u64,
}

impl Past {
    /// Nothing to undo, starting from `doc`. `changes` is the revision so far, plus one.
    pub fn new(doc: &Doc, changes: u64) -> Past {
        let kept = Arc::new(doc.clone());
        Past { steps: Steps::new(MOST_STEPS, MOST_BYTES), kept, seen: doc.clone(), loose: false, changes }
    }
    pub fn changes(&self) -> u64 {
        self.changes
    }
    pub fn next(&self, redo: bool) -> UndoNext {
        let step = if redo { self.steps.redo_name().filter(|_| !self.loose) } else { self.steps.undo_name().or(self.loose.then_some("")) };
        step.map_or(UndoNext::Nothing, |name| UndoNext::Step(name.to_string()))
    }
}

impl Board {
    /// Counts what this frame changed.
    pub(super) fn note_changes(&mut self) {
        if self.doc != self.past.seen {
            self.past.seen = self.doc.clone();
            self.past.loose = true;
            self.past.changes += 1;
        }
    }
    pub(super) fn flush_undo(&mut self, ctx: &egui::Context) {
        self.note_changes();
        if self.past.loose && !ctx.input(|i| i.pointer.any_down()) && !ctx.text_edit_focused() {
            self.commit_now();
        }
    }
    pub(super) fn commit_now(&mut self) {
        self.note_changes();
        self.past.loose = false;
        if *self.past.kept == self.doc {
            return;
        }
        let after = Arc::new(self.doc.clone());
        let before = std::mem::replace(&mut self.past.kept, after.clone());
        // A step shares each of its two copies with the step beside it.
        let size = serde_json::to_vec(&self.doc).map_or(0, |b| b.len()) / 2;
        self.past.steps.record(Snapshot { name: String::new(), before, after, size });
    }
    /// One step back or forward. What was changed last is a step of its own first.
    pub(super) fn step_board(&mut self, redo: bool) {
        self.commit_now();
        let mut doc = self.past.kept.clone();
        let steps = &mut self.past.steps;
        let moved = if redo { steps.redo(&mut doc) } else { steps.undo(&mut doc) };
        if moved {
            self.doc = (*doc).clone();
            self.past.kept = doc;
            self.note_changes();
            self.past.loose = false;
            self.settle();
        }
    }
}
