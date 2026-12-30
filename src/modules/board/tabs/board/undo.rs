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
    /// Live files that a board was taken off: older steps still name them.
    unlinked: HashSet<String>,
    /// Cards that were hidden from the public page when they went, by the key of their board.
    hidden: HashSet<(String, u32)>,
    /// Goes up with every change: the tab's revision.
    changes: u64,
}

impl Past {
    /// Nothing to undo, starting from `doc`. `changes` is the revision so far, plus one.
    pub fn new(doc: &Doc, changes: u64) -> Past {
        let kept = Arc::new(doc.clone());
        Past {
            steps: Steps::new(MOST_STEPS, MOST_BYTES),
            kept,
            seen: doc.clone(),
            loose: false,
            unlinked: HashSet::new(),
            hidden: HashSet::new(),
            changes,
        }
    }
    /// Board `k` of `count` goes from the live file `old` to `link`. A board that is not in a step yet gets its link with
    /// that step.
    pub fn keep_link(&mut self, k: usize, old: &str, link: &str, count: usize) {
        self.unlinked.insert(old.to_string());
        self.unlinked.remove(link);
        if self.kept.boards.len() == count {
            Arc::make_mut(&mut self.kept).boards[k].link = link.to_string();
        }
    }
    /// Board `k` of `count` has this public page now.
    pub fn keep_share(&mut self, k: usize, share: &Share, count: usize) {
        if self.kept.boards.len() == count {
            Arc::make_mut(&mut self.kept).boards[k].share = share.clone();
        }
    }
    /// These cards of board `k` are on its public page now, or off it.
    pub fn keep_hidden(&mut self, k: usize, ids: &[u32], hide: bool, count: usize) {
        if self.kept.boards.len() == count {
            for c in Arc::make_mut(&mut self.kept).boards[k].columns.iter_mut().flat_map(|c| &mut c.cards) {
                if ids.contains(&c.id) {
                    c.hidden = hide;
                }
            }
        }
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
    /// The place each board of `old` has after a step, None when the step took it out.
    fn places(&self, old: &Doc) -> impl Fn(usize) -> Option<usize> + use<> {
        let (was, is) = (old.boards.len(), self.doc.boards.len());
        let same = |(a, b): &(&Bd, &Bd)| a.key == b.key && a.name == b.name;
        let at = old.boards.iter().zip(&self.doc.boards).take_while(same).count();
        let gone = at..at + was.saturating_sub(is);
        move |b| match b {
            b if b < at => Some(b),
            b if gone.contains(&b) => None,
            b => Some(b + is - was),
        }
    }
    /// A card whose making was undone gives its number to the next new one, which must not get what was kept for it.
    fn drop_undone(&mut self, old: &Doc) {
        let had = |(b, id): CardAt| old.boards.get(b).is_some_and(|bd| card(bd, id).is_some());
        let boards = &self.doc.boards;
        let undone = |at: CardAt| had(at) && boards.get(at.0).is_none_or(|bd| card(bd, at.1).is_none());
        self.drafts.retain(|at, _| !undone(*at));
        self.asked.pictures = self.asked.pictures.filter(|at| !undone(*at));
        self.asked.file = self.asked.file.filter(|at| !undone(*at));
    }
    /// One step back or forward. What was changed last is a step of its own first.
    pub(super) fn step_board(&mut self, redo: bool) {
        self.commit_now();
        let mut doc = self.past.kept.clone();
        let steps = &mut self.past.steps;
        let moved = if redo { steps.redo(&mut doc) } else { steps.undo(&mut doc) };
        if moved {
            let old = std::mem::replace(&mut self.doc, (*doc).clone());
            let to = self.places(&old);
            // Its page would go for good, which nobody was asked and no redo brings back.
            let public = old.boards.iter().enumerate().find(|(b, bd)| to(*b).is_none() && self.shares.follows(&bd.share.id));
            if let Some((_, bd)) = public {
                notify(Level::Warn, format!("“{}” is public, and this step would delete it. Stop sharing it first", bd.name));
                let steps = &mut self.past.steps;
                if redo {
                    steps.undo(&mut doc)
                } else {
                    steps.redo(&mut doc)
                };
                self.doc = old;
                return;
            }
            // Boards stay in the live file they are in now, or in none.
            // One that comes back has the file it had, unless that was stopped or another board has it now.
            for bd in &mut self.doc.boards {
                if self.past.unlinked.contains(&bd.link) || old.boards.iter().any(|o| o.link == bd.link) {
                    bd.link.clear();
                }
            }
            // A public page is not a step either: undo must never show visitors more than they see now. A board that comes
            // back is not public, because its page went with it.
            for c in old.boards.iter().flat_map(|bd| bd.cards().map(move |c| (bd, c))) {
                let card = (c.0.key.clone(), c.1.id);
                if c.1.hidden {
                    self.past.hidden.insert(card)
                } else {
                    self.past.hidden.remove(&card)
                };
            }
            for bd in &mut self.doc.boards {
                bd.share.id.clear();
                for c in bd.columns.iter_mut().flat_map(|c| &mut c.cards) {
                    c.hidden |= self.past.hidden.contains(&(bd.key.clone(), c.id));
                }
            }
            for (b, bd) in old.boards.iter().enumerate() {
                // One that goes has no page that follows it, see above.
                if let Some(b) = to(b) {
                    self.doc.boards[b].link.clone_from(&bd.link);
                    self.doc.boards[b].share.clone_from(&bd.share);
                    for c in self.doc.boards[b].columns.iter_mut().flat_map(|c| &mut c.cards) {
                        c.hidden = card(bd, c.id).map_or(c.hidden, |was| was.hidden);
                    }
                }
            }
            self.past.kept = Arc::new(self.doc.clone());
            if old.boards.len() != self.doc.boards.len() {
                self.move_boards(to);
            } else if !redo {
                self.drop_undone(&old);
            }
            self.note_changes();
            self.past.loose = false;
            self.settle();
        }
    }
}
