//! Undo for a document too large to copy: the module makes the steps.
use crate::past::{Limit, Past};

/// One change to a document `D` that can undo and redo itself. A module with several kinds of steps makes one enum.
pub trait Step<D> {
    /// Puts back how it was before.
    fn undo(&mut self, doc: &mut D);
    /// Does it again after an undo.
    fn redo(&mut self, doc: &mut D);
    /// Roughly how many bytes the step keeps now.
    fn bytes(&self) -> usize;
}

/// The steps a module made.
pub struct Steps<S> {
    past: Past<S>,
}

impl<S> Steps<S> {
    /// Nothing to undo yet.
    pub fn new(limit: Limit) -> Self {
        Steps { past: Past::new(limit) }
    }
    /// The names and times of the steps.
    pub fn past(&self) -> &Past<S> {
        &self.past
    }
    /// Forgets every step, for another document.
    pub fn start_over(&mut self) {
        self.past.clear();
    }
    /// Remembers a change that was just made. What could be redone is gone.
    pub fn add<D>(&mut self, name: &str, step: S)
    where
        S: Step<D>,
    {
        self.past.add(name.to_string(), step.bytes(), step);
    }
    /// Undoes the last step. False when there is none.
    pub fn back<D>(&mut self, doc: &mut D) -> bool
    where
        S: Step<D>,
    {
        self.past.turn(false, |step| {
            step.undo(doc);
            step.bytes()
        })
    }
    /// Does the last undone step again. False when there is none.
    pub fn forward<D>(&mut self, doc: &mut D) -> bool
    where
        S: Step<D>,
    {
        self.past.turn(true, |step| {
            step.redo(doc);
            step.bytes()
        })
    }
    /// Undoes or redoes until `done` steps of [`Past::list`] are done, for a click in the History panel. False when
    /// nothing moved.
    pub fn go_to<D>(&mut self, doc: &mut D, done: usize) -> bool
    where
        S: Step<D>,
    {
        let start = self.past.done();
        // Counted, as the memory limit may drop the oldest steps on the way.
        let turned = (0..start.abs_diff(done)).take_while(|_| if done > start { self.forward(doc) } else { self.back(doc) }).count();
        turned > 0
    }
}
