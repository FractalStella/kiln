//! The steps that can be undone and redone, and how many of them are kept.
use kiln_base::time::unix_now;
use std::collections::VecDeque;

/// How much is remembered at most. The last step is always kept, however large it is: it could not be undone otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limit {
    pub steps: usize,
    /// Of all steps together, those to redo included.
    pub bytes: usize,
}

impl Default for Limit {
    /// Enough for a day of work on a small document: 200 steps, 64 MB.
    fn default() -> Self {
        Limit { steps: 200, bytes: 64 << 20 }
    }
}

/// One step as the History panel shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kept<'a> {
    /// What was done: "Move node".
    pub name: &'a str,
    /// The Unix second it was done.
    pub at: i64,
}

/// One step, with what `S` needs to undo or redo it.
struct Entry<S> {
    name: String,
    at: i64,
    bytes: usize,
    what: S,
}

/// The steps, those to undo and those to redo.
pub struct Past<S> {
    /// Oldest first.
    undo: VecDeque<Entry<S>>,
    /// The next one to redo is last.
    redo: Vec<Entry<S>>,
    limit: Limit,
    /// The memory of all entries together.
    bytes: usize,
    changes: u64,
}

impl<S> Past<S> {
    /// Nothing to undo yet.
    pub(crate) fn new(limit: Limit) -> Self {
        Past { undo: VecDeque::new(), redo: Vec::new(), limit, bytes: 0, changes: 0 }
    }
    /// What Undo would undo; `None` when there is nothing.
    pub fn undo_name(&self) -> Option<&str> {
        self.undo.back().map(|e| e.name.as_str())
    }
    /// What Redo would do again; `None` when there is nothing.
    pub fn redo_name(&self) -> Option<&str> {
        self.redo.last().map(|e| e.name.as_str())
    }
    /// Every step, oldest first, those to redo after those to undo.
    pub fn list(&self) -> impl Iterator<Item = Kept<'_>> {
        self.undo.iter().chain(self.redo.iter().rev()).map(|e| Kept { name: &e.name, at: e.at })
    }
    /// How many steps of [`Past::list`] are done now: the others were undone.
    pub fn done(&self) -> usize {
        self.undo.len()
    }
    /// The memory the steps use, in bytes, as the documents and steps gave it.
    pub fn bytes(&self) -> usize {
        self.bytes
    }
    /// Goes up with every step made, undone and redone, so a module can tell whether something happened.
    pub fn changes(&self) -> u64 {
        self.changes
    }
    /// Adds a step that was just done. What could be redone is gone.
    pub(crate) fn add(&mut self, name: String, bytes: usize, what: S) {
        self.bytes -= self.redo.drain(..).map(|e| e.bytes).sum::<usize>();
        self.undo.push_back(Entry { name, at: unix_now(), bytes, what });
        self.bytes += bytes;
        self.changes += 1;
        self.trim();
    }
    /// Moves one step from undo to redo, or back when `redo`. `turn` does the work on what the step keeps, and answers
    /// how many bytes it keeps from then on. False when there is no step.
    pub(crate) fn turn(&mut self, redo: bool, turn: impl FnOnce(&mut S) -> usize) -> bool {
        let Some(mut entry) = (if redo { self.redo.pop() } else { self.undo.pop_back() }) else { return false };
        self.bytes -= entry.bytes;
        entry.bytes = turn(&mut entry.what);
        self.bytes += entry.bytes;
        if redo {
            self.undo.push_back(entry)
        } else {
            self.redo.push(entry)
        }
        self.changes += 1;
        self.trim();
        true
    }
    /// Forgets every step.
    pub(crate) fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.bytes = 0;
    }
    /// Drops what is over the limit: the oldest steps first, then the redo that is furthest away. The next step to undo
    /// always stays.
    fn trim(&mut self) {
        while self.undo.len() + self.redo.len() > 1
            && (self.undo.len() + self.redo.len() > self.limit.steps || self.bytes > self.limit.bytes)
        {
            let oldest = if self.undo.len() > 1 { self.undo.pop_front() } else { None };
            self.bytes -= oldest.unwrap_or_else(|| self.redo.remove(0)).bytes;
        }
    }
}
