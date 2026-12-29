//! Undo for a document that is small enough to compare and copy whole.
use crate::past::{Limit, Past};

/// A document that [`Undo`] can keep copies of. Large parts, such as pictures, sit behind an `Arc`: copies then share
/// what did not change.
pub trait Document: Clone + PartialEq {
    /// Roughly how many bytes this copy needs on its own, next to `other`: what both share is not counted.
    fn bytes_beside(&self, other: &Self) -> usize;
}

/// Compares the document with how the last step left it, and makes one step of all the difference.
pub struct Undo<D> {
    /// The document as the last step left it.
    kept: D,
    /// Each step holds the document from the other side of it: from before a step to undo, from after a step to redo.
    past: Past<D>,
}

impl<D: Document> Undo<D> {
    /// Nothing to undo, from `now` on.
    pub fn new(now: &D, limit: Limit) -> Self {
        Undo { kept: now.clone(), past: Past::new(limit) }
    }
    /// The names and times of the steps.
    pub fn past(&self) -> &Past<D> {
        &self.past
    }
    /// The document as the last step left it.
    pub fn kept(&self) -> &D {
        &self.kept
    }
    /// Makes one step called `name` of all that changed since the last one. False when nothing did. Call it when
    /// something is finished: during a drag it would make a step of every little move.
    pub fn keep(&mut self, now: &D, name: &str) -> bool {
        self.keep_with(now, |_, _| name.to_string())
    }
    /// The same, for a name that depends on the document before and after.
    pub fn keep_with(&mut self, now: &D, name: impl FnOnce(&D, &D) -> String) -> bool {
        if *now == self.kept {
            return false;
        }
        let name = name(&self.kept, now);
        let before = std::mem::replace(&mut self.kept, now.clone());
        self.past.add(name, before.bytes_beside(now), before);
        true
    }
    /// Takes a change that is no step of its own, such as a file that was read again: Undo then does not stop at it.
    pub fn adopt(&mut self, now: &D) {
        self.kept = now.clone();
    }
    /// Another document, or one that has nothing to do with the steps any more: they are forgotten.
    pub fn start_over(&mut self, now: &D) {
        self.adopt(now);
        self.past.clear();
    }
    /// Undoes the last step. False when there is none. What changed since then and was not kept becomes a step first,
    /// so it is what gets undone and a redo brings it back.
    pub fn back(&mut self, doc: &mut D) -> bool {
        self.keep(doc, UNNAMED);
        self.turn(doc, false)
    }
    /// Does the last undone step again. False when there is none, or when the document changed since the undo.
    pub fn forward(&mut self, doc: &mut D) -> bool {
        !self.keep(doc, UNNAMED) && self.turn(doc, true)
    }
    /// Undoes or redoes until `done` steps of [`Past::list`] are done, for a click in the History panel. False when
    /// nothing moved.
    pub fn go_to(&mut self, doc: &mut D, done: usize) -> bool {
        let start = self.past.done();
        // A change that was not kept is one step more to undo, and there is nothing to redo after it.
        let (start, redo) = if self.keep(doc, UNNAMED) { (start.min(self.past.done() - 1) + 1, false) } else { (start, done > start) };
        // Counted, as the memory limit may drop the oldest steps on the way.
        let turned = (0..start.abs_diff(done)).take_while(|_| (redo || start > done) && self.turn(doc, redo)).count();
        turned > 0
    }
    /// Whether `now` has a change that is no step yet: it is what Undo would undo, and nothing can be redone.
    pub fn has_unkept(&self, now: &D) -> bool {
        *now != self.kept
    }
    /// Swaps the document with the one the step holds.
    fn turn(&mut self, doc: &mut D, redo: bool) -> bool {
        let kept = &mut self.kept;
        let turned = self.past.turn(redo, |held| {
            std::mem::swap(held, kept);
            held.bytes_beside(kept)
        });
        if turned {
            *doc = self.kept.clone();
        }
        turned
    }
}

/// The name of a change that no module named, because Undo came before it was finished.
const UNNAMED: &str = "Last change";
