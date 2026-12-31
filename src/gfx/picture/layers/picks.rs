//! Several layers at once and the layer menu's extra entries (QA-0182): a new layer below, the picked layers put in
//! a new folder or deleted together, and one layer shown alone.
use super::super::buf::PixBuf;
use super::{Layer, Place, Stack};

impl Stack {
    /// A new empty layer right under the current layer or folder, in the same folder, made current.
    pub fn add_below(&mut self, live: &mut PixBuf) {
        let at = self.block(self.active).start;
        self.next += 1;
        let mut layer = Layer::plain(self.next, self.free_name());
        layer.buf = Some(PixBuf::new(live.w, live.h, vec![0u8; live.px.len()]));
        layer.parent = self.list[self.active].parent;
        self.list.insert(at, layer);
        if at <= self.active {
            self.active += 1;
        }
        self.switch(live, at);
    }

    /// What the layers `at` (indices; a folder brings what is in it) show together over transparency, as a merge of
    /// them would make it (QA-0259: Colour range reads the picked layers, or a folder).
    pub fn picture_of(&self, live: &PixBuf, at: &[usize]) -> Vec<u8> {
        let mut at: Vec<usize> = at.iter().filter(|k| **k < self.list.len()).flat_map(|&k| self.block(k)).collect();
        at.sort_unstable();
        at.dedup();
        let (lca, only) = self.only(&at);
        self.composed(live, &self.level_nodes(lca), Some(&only))
    }

    /// The picked layers (uids) that are not inside another picked folder (the folder takes them along), top first.
    pub fn outermost(&self, uids: &[u32]) -> Vec<u32> {
        (0..self.list.len())
            .rev()
            .filter(|&k| uids.contains(&self.list[k].uid))
            .filter(|&k| !uids.iter().any(|&f| self.is_inside(k, f)))
            .map(|k| self.list[k].uid)
            .collect()
    }

    /// Moves the picked layers (a folder with what is in it) next to row `to`, keeping their order (QA-0277); the current
    /// layer stays current. Nothing moves when `to` is one of them or inside one.
    pub fn move_many(&mut self, live: &mut PixBuf, uids: &[u32], to: usize, place: Place) {
        if to >= self.list.len() || self.holds(uids, to) {
            return;
        }
        // The lowest lands at the place itself, and each of the others right over the one before it.
        let mut next = (self.list[to].uid, place);
        for uid in self.outermost(uids).into_iter().rev() {
            if let (Some(from), Some(to)) = (self.index_of(uid), self.index_of(next.0)) {
                self.move_block(live, from, to, next.1);
            }
            next = (uid, Place::Above);
        }
    }

    /// Puts the picked layers into a new folder where the top one was, keeping their order; the folder is current.
    pub fn group(&mut self, live: &mut PixBuf, uids: &[u32]) {
        let picked = self.outermost(uids);
        let Some(top) = picked.first().and_then(|uid| self.index_of(*uid)) else { return };
        self.switch(live, top);
        self.add_folder(live);
        self.move_many(live, &picked, self.active, Place::Into);
    }

    /// Takes away the folders among `uids`, leaving what was in them where each one was. False when none is a folder.
    pub fn ungroup(&mut self, live: &mut PixBuf, uids: &[u32]) -> bool {
        let mut done = false;
        for &uid in uids {
            let Some(f) = self.index_of(uid).filter(|&f| self.list[f].folder && self.list.len() > 1) else { continue };
            self.edit_mask(live, false);
            if self.active == f {
                // The top of what is in it, else the layer beside it.
                self.switch(live, if f > 0 { f - 1 } else { f + 1 });
            }
            let folder = self.list.remove(f);
            let up = folder.parent;
            // Kept for Undo, like any layer that leaves the list.
            self.limbo.push(folder);
            if self.active > f {
                self.active -= 1;
            }
            for l in self.list.iter_mut().filter(|l| l.parent == uid) {
                l.parent = up;
            }
            done = true;
        }
        if done {
            self.tidy();
            live.dirty = Some(live.full());
            live.version += 1;
        }
        done
    }

    /// Deletes the picked layers (a folder with what is in it). Something always stays, and Bring back returns all
    /// of them at once.
    pub fn remove_many(&mut self, live: &mut PixBuf, uids: &[u32]) {
        let mut taken = 0;
        for uid in self.outermost(uids) {
            let Some(k) = self.index_of(uid) else { continue };
            self.switch(live, k);
            if !self.can_remove() {
                break;
            }
            self.remove(live);
            taken += 1;
        }
        if taken > 1 {
            let from = self.removed.len() - taken.min(self.removed.len());
            // Removed top first; Bring back puts groups back in order, so the lowest goes first to keep every index right.
            let mut groups: Vec<(usize, Vec<Layer>)> = self.removed.drain(from..).flatten().collect();
            groups.reverse();
            self.removed.push(groups);
        }
    }

    /// True for the layers that show while layer `k` shows alone: itself, the folders it is in and what it holds.
    fn solo_keeps(&self, k: usize, i: usize) -> bool {
        i == k || self.is_inside(k, self.list[i].uid) || self.is_inside(i, self.list[k].uid)
    }
    fn shown_alone(&self, k: usize) -> bool {
        (0..self.list.len()).all(|i| self.list[i].shown == self.solo_keeps(k, i))
    }
    /// Alt+click on an eye: shows only layer `k`, the folders it is in and, for a folder, what is in it. When it is
    /// already shown alone, the layers show as they did before (every layer, when that is not known).
    pub fn solo(&mut self, k: usize) {
        let uid = self.list[k].uid;
        let was = self.solo_was.take();
        if self.shown_alone(k) {
            let was = was.filter(|(solo, _)| *solo == uid).map(|(_, was)| was);
            for l in self.list.iter_mut() {
                // A layer made while one showed alone has no earlier visibility: it shows.
                l.shown = was.as_ref().is_none_or(|was| was.iter().find(|(u, _)| *u == l.uid).is_none_or(|(_, on)| *on));
            }
            return;
        }
        // From one layer shown alone straight to another, the visibility to go back to stays the one from before.
        let earlier = was.filter(|(solo, _)| self.index_of(*solo).is_some_and(|j| self.shown_alone(j))).map(|(_, was)| was);
        self.solo_was = Some((uid, earlier.unwrap_or_else(|| self.list.iter().map(|l| (l.uid, l.shown)).collect())));
        let shown: Vec<bool> = (0..self.list.len()).map(|i| self.solo_keeps(k, i)).collect();
        for (l, on) in self.list.iter_mut().zip(shown) {
            l.shown = on;
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/picture/layers/picks/tests.rs"]
mod tests;
