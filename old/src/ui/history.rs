pub struct History<T> {
    last: T,
    undo: Vec<T>,
    redo: Vec<T>,
    cap: usize,
}

impl<T: Clone + PartialEq> History<T> {
    pub fn new(now: T, cap: usize) -> Self {
        History { last: now, undo: Vec::new(), redo: Vec::new(), cap }
    }

    pub fn last(&self) -> &T {
        &self.last
    }

    pub fn last_mut(&mut self) -> &mut T {
        &mut self.last
    }

    pub fn changed(&self, now: &T) -> bool {
        *now != self.last
    }

    pub fn record(&mut self, now: &T) {
        self.undo.push(std::mem::replace(&mut self.last, now.clone()));
        if self.undo.len() > self.cap {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn observe(&mut self, now: &T) -> bool {
        let changed = self.changed(now);
        if changed {
            self.record(now);
        }
        changed
    }

    pub fn step(&mut self, doc: &mut T, redo: bool) -> bool {
        let (from, to) = if redo { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        let Some(next) = from.pop() else { return false };
        to.push(std::mem::replace(doc, next));
        self.last = doc.clone();
        true
    }

    pub fn sync(&mut self, now: &T) {
        self.last = now.clone();
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
}

/// One change a tab made to its document `D`, able to undo and redo itself.
/// The new way to do undo (docs/refactor.md, "One undo"): a tab records a step for
/// each change and keeps them in its own `Steps`; `Tab::undo_step` calls `Steps::undo`.
pub trait Step<D> {
    fn undo(&mut self, doc: &mut D);
    fn redo(&mut self, doc: &mut D);
    /// Short name for the menu, e.g. "Move node". Empty when there is none.
    fn name(&self) -> &str {
        ""
    }
    /// Rough memory the step keeps, in bytes, so old steps can be dropped.
    fn bytes(&self) -> usize {
        0
    }
}

/// A tab's undo and redo stacks of recorded steps.
pub struct Steps<D> {
    undo: Vec<Box<dyn Step<D>>>,
    redo: Vec<Box<dyn Step<D>>>,
    /// Most steps kept, and most memory they may use; the oldest go first.
    max_steps: usize,
    max_bytes: usize,
    /// Goes up on every record, undo and redo: the tab's `Tab::revision`.
    changes: u64,
}

impl<D> Steps<D> {
    pub fn new(max_steps: usize, max_bytes: usize) -> Self {
        Steps { undo: Vec::new(), redo: Vec::new(), max_steps, max_bytes, changes: 0 }
    }

    /// Records a change that was just made. Clears redo.
    pub fn record(&mut self, step: impl Step<D> + 'static) {
        self.undo.push(Box::new(step));
        self.redo.clear();
        self.changes += 1;
        let mut bytes: usize = self.undo.iter().map(|s| s.bytes()).sum();
        while self.undo.len() > 1 && (self.undo.len() > self.max_steps || bytes > self.max_bytes) {
            bytes -= self.undo.remove(0).bytes();
        }
    }

    /// Undoes the last step; false when there is none.
    pub fn undo(&mut self, doc: &mut D) -> bool {
        let Some(mut s) = self.undo.pop() else { return false };
        s.undo(doc);
        self.redo.push(s);
        self.changes += 1;
        true
    }

    /// Redoes the last undone step; false when there is none.
    pub fn redo(&mut self, doc: &mut D) -> bool {
        let Some(mut s) = self.redo.pop() else { return false };
        s.redo(doc);
        self.undo.push(s);
        self.changes += 1;
        true
    }

    /// Changes so far; a tab that records every change as a step returns
    /// `Some(steps.revision())` from `Tab::revision` and cannot miss one.
    pub fn revision(&self) -> u64 {
        self.changes
    }

    /// Name of the step Undo would undo, for the menu.
    pub fn undo_name(&self) -> Option<&str> {
        self.undo.last().map(|s| s.name())
    }

    pub fn redo_name(&self) -> Option<&str> {
        self.redo.last().map(|s| s.name())
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
}

/// Undo for a document small enough to compare and copy whole: it remembers the document as the last step left it, and
/// makes one step of all that changed since. Big parts (pictures) are shared in the document (`Arc`), not copied.
pub struct Recorder<D> {
    kept: D,
    steps: Steps<D>,
}

impl<D: Clone + PartialEq + 'static> Recorder<D> {
    /// Keeps at most `max_steps`, and as many as fit in `max_bytes`.
    pub fn new(now: D, max_steps: usize, max_bytes: usize) -> Self {
        Recorder { kept: now, steps: Steps::new(max_steps, max_bytes) }
    }
    /// The document as the last step left it.
    pub fn kept(&self) -> &D {
        &self.kept
    }
    /// Makes a step of what changed since the last one, if anything did. `about` names it ("move") and says roughly how
    /// many bytes it keeps, from the document before and after.
    pub fn keep(&mut self, now: &D, about: impl FnOnce(&D, &D) -> (String, usize)) {
        if *now == self.kept {
            return;
        }
        let (name, size) = about(&self.kept, now);
        let before = std::mem::replace(&mut self.kept, now.clone());
        self.steps.record(Snapshot { name, before, after: now.clone(), size: size / 2 });
    }
    /// Undoes or redoes one step; false when there is none. Call `keep` first, or what changed since is lost.
    pub fn step(&mut self, doc: &mut D, redo: bool) -> bool {
        let done = if redo { self.steps.redo(doc) } else { self.steps.undo(doc) };
        if done {
            self.kept = doc.clone();
        }
        done
    }
    /// What `Tab::undo_next` answers. `name` names what changed since the last step, as in `keep`.
    pub fn next(&self, now: &D, redo: bool, name: impl FnOnce(&D, &D) -> String) -> crate::modules::UndoNext {
        use crate::modules::UndoNext::{Nothing, Step};
        let unkept = *now != self.kept;
        match (redo, unkept) {
            (false, true) => Step(name(&self.kept, now)),
            (true, true) => Nothing,
            (true, false) => self.steps.redo_name().map_or(Nothing, |n| Step(n.to_string())),
            (false, false) => self.steps.undo_name().map_or(Nothing, |n| Step(n.to_string())),
        }
    }
}

/// Nothing is being dragged or typed: the moment to make a step of what changed (`Recorder::keep`), so that a whole drag
/// or a whole text is one.
pub fn settled(ctx: &eframe::egui::Context) -> bool {
    !ctx.input(|i| i.pointer.any_down()) && !ctx.text_edit_focused()
}

/// Ready-made step for small documents: keeps a whole copy from before and after
/// the change. A big document (a painting, a sound) records smaller steps instead.
pub struct Snapshot<D> {
    pub name: String,
    pub before: D,
    pub after: D,
    /// Rough size of one copy, in bytes.
    pub size: usize,
}

impl<D: Clone> Step<D> for Snapshot<D> {
    fn undo(&mut self, doc: &mut D) {
        *doc = self.before.clone();
    }
    fn redo(&mut self, doc: &mut D) {
        *doc = self.after.clone();
    }
    fn name(&self) -> &str {
        &self.name
    }
    fn bytes(&self) -> usize {
        self.size * 2
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ui/history/tests.rs"]
mod tests;
