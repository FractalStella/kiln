//! Animation frames (UI plan 8.3). A frame is a layer folder at the top level with a time (`Layer::frame`): only one
//! frame shows at once, and the layers outside every frame show with all of them. Everything that works on folders
//! (undo, saving, resize, moving, the locked colours) so works on frames.
use super::super::buf::PixBuf;
use super::folders::{Node, Place};
use super::{Layer, Stack};
use crate::gfx::sprite_sheet::{Frames, MS};

/// The frame showing `at` milliseconds into the loop of frames lasting `ms`, and how long it still shows.
pub fn due(ms: &[u32], at: u64) -> (usize, u64) {
    let all: u64 = ms.iter().map(|m| u64::from(*m)).sum();
    let mut left = at % all.max(1);
    for (k, m) in ms.iter().enumerate() {
        let m = u64::from(*m);
        if left < m {
            return (k, m - left);
        }
        left -= m;
    }
    (0, u64::from(MS))
}

impl Stack {
    fn is_frame(&self, k: usize) -> bool {
        let l = &self.list[k];
        l.frame.is_some() && l.folder && l.parent == 0
    }
    /// The frames, in the order they play: the lowest in the list first.
    pub fn frames(&self) -> Vec<usize> {
        (0..self.list.len()).filter(|k| self.is_frame(*k)).collect()
    }
    /// The entry of the top level layer `k` is in, or `k` itself there.
    fn outermost(&self, k: usize) -> usize {
        let mut at = k;
        // A bound on the walk, in case a broken file loops.
        for _ in 0..self.list.len() {
            match self.index_of(self.list[at].parent) {
                Some(up) => at = up,
                None => break,
            }
        }
        at
    }
    /// The frame that shows: the one the current layer is in, else the one shown last. None without frames.
    pub fn frame_at(&self) -> Option<usize> {
        let first = (0..self.list.len()).find(|k| self.is_frame(*k))?;
        let own = self.outermost(self.active);
        if self.is_frame(own) {
            return Some(own);
        }
        Some(self.index_of(self.frame).filter(|k| self.is_frame(*k)).unwrap_or(first))
    }
    /// The uid of the frame that shows, 0 without frames.
    pub fn frame_uid(&self) -> u32 {
        self.frame_at().map_or(0, |k| self.list[k].uid)
    }
    /// Layer `k` belongs to a frame that is not the one that shows.
    pub fn other_frame(&self, k: usize) -> bool {
        let own = self.outermost(k);
        self.is_frame(own) && self.frame_at() != Some(own)
    }
    /// The stack as a tree with only frame `at` in it.
    pub(super) fn frame_tree(&self, at: Option<usize>) -> Vec<Node> {
        let mut nodes = self.level_nodes(0);
        nodes.retain(|n| !self.is_frame(n.index()) || Some(n.index()) == at);
        nodes
    }
    /// The picture with frame `k` showing; `alone` leaves out the layers that show on every frame.
    pub fn frame_flat(&self, live: &PixBuf, k: usize, alone: bool) -> Vec<u8> {
        let mut nodes = self.frame_tree(Some(k));
        if alone {
            nodes.retain(|n| n.index() == k);
        }
        self.composed(live, &nodes, None)
    }
    /// Changes when the picture `frame_flat` makes does.
    pub fn frame_key(&self, live: &PixBuf, k: usize, alone: bool) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (live.w, live.h, self.blend.key()).hash(&mut h);
        for j in 0..self.list.len() {
            let own = self.outermost(j);
            if own == k || !alone && !self.is_frame(own) {
                self.hash_layer(j, live, &mut h);
            }
        }
        h.finish()
    }
    /// Every frame's picture and time, for files. None when the picture does not move.
    pub fn animation(&self, live: &PixBuf) -> Option<Frames> {
        let at = self.frames();
        (at.len() > 1).then(|| Frames {
            w: live.w as u32,
            h: live.h as u32,
            pictures: at.iter().map(|k| self.frame_flat(live, *k, false)).collect(),
            ms: self.frame_times(),
        })
    }
    /// How long each frame shows, in milliseconds.
    pub fn frame_times(&self) -> Vec<u32> {
        self.frames().iter().map(|k| self.list[*k].frame.unwrap_or(MS)).collect()
    }

    /// Shows frame `k`: the layer at the same place in it as the current one is in its frame becomes current.
    pub fn show_frame(&mut self, live: &mut PixBuf, k: usize) {
        let place = self.frame_at().map(|f| self.block(f)).filter(|b| b.contains(&self.active)).map(|b| self.active - b.start);
        let run = self.block(k);
        // The folder is the last of its run: stay on a layer in it when there is one.
        let top = (run.len() - 1).saturating_sub(1);
        self.switch(live, run.start + place.unwrap_or(top).min(top));
    }
    /// The frame `by` places after the one that shows, around the ends.
    pub fn step_frame(&mut self, live: &mut PixBuf, by: isize) {
        let at = self.frames();
        let Some(now) = self.frame_at().and_then(|f| at.iter().position(|k| *k == f)) else { return };
        let to = (now as isize + by).rem_euclid(at.len() as isize) as usize;
        self.show_frame(live, at[to]);
    }

    /// The first "Frame N" no layer is called yet.
    fn free_frame_name(&self) -> String {
        (1..).map(|n| format!("Frame {n}")).find(|name| self.list.iter().all(|l| l.name != *name)).unwrap_or_default()
    }
    fn frame_folder(&mut self, live: &PixBuf, ms: u32) -> Layer {
        self.next += 1;
        let mut f = Layer::plain(self.next, self.free_frame_name());
        f.folder = true;
        f.frame = Some(ms);
        f.buf = Some(PixBuf::new(live.w, live.h, vec![0u8; live.px.len()]));
        f
    }
    /// The bottom layer fills the canvas and nothing is clipped to it: a backdrop every frame shares.
    fn has_backdrop(&self, live: &PixBuf) -> bool {
        let [low, next, ..] = &self.list[..] else { return false };
        low.has_pixels() && low.parent == 0 && !next.clipped && self.pixels(0, live).px.chunks_exact(4).all(|p| p[3] == u8::MAX)
    }
    /// The first frame, made of the whole picture but its backdrop; the picture stays as it was.
    fn first_frame(&mut self, live: &mut PixBuf) {
        if self.frame_at().is_some() {
            return;
        }
        self.edit_mask(live, false);
        let from = usize::from(self.has_backdrop(live));
        let folder = self.frame_folder(live, MS);
        for l in self.list[from..].iter_mut().filter(|l| l.parent == 0) {
            l.parent = folder.uid;
        }
        self.list.push(folder);
        live.dirty = Some(live.full());
        live.version += 1;
    }
    /// An empty frame after the one that shows. On a picture without frames, the picture becomes the first one.
    pub fn add_frame(&mut self, live: &mut PixBuf) {
        self.first_frame(live);
        let Some(now) = self.frame_at() else { return };
        let folder = self.frame_folder(live, self.list[now].frame.unwrap_or(MS));
        self.next += 1;
        let mut layer = Layer::plain(self.next, "Layer 1");
        layer.parent = folder.uid;
        layer.buf = Some(PixBuf::new(live.w, live.h, vec![0u8; live.px.len()]));
        let at = now + 1;
        self.list.splice(at..at, [layer, folder]);
        if self.active >= at {
            self.active += 2;
        }
        self.switch(live, at);
    }
    /// A copy of the frame that shows, after it.
    pub fn copy_frame(&mut self, live: &mut PixBuf) {
        self.first_frame(live);
        let Some(now) = self.frame_at() else { return };
        let run = self.block(now);
        let place = if run.contains(&self.active) { self.active - run.start } else { 0 };
        let name = self.free_frame_name();
        self.switch(live, now);
        self.duplicate_folder(live);
        self.list[self.active].name = name;
        let start = self.block(self.active).start;
        self.switch(live, start + place);
    }
    /// Deletes the frame that shows; the one before it shows then. The last one stays.
    pub fn delete_frame(&mut self, live: &mut PixBuf) {
        let at = self.frames();
        let Some(now) = self.frame_at().and_then(|f| at.iter().position(|k| *k == f)) else { return };
        if at.len() < 2 {
            return;
        }
        let to = self.list[at[if now > 0 { now - 1 } else { 1 }]].uid;
        self.switch(live, at[now]);
        self.remove(live);
        if let Some(k) = self.index_of(to) {
            self.show_frame(live, k);
        }
    }
    /// Moves the frame that shows one place later or earlier.
    pub fn move_frame(&mut self, live: &mut PixBuf, later: bool) {
        let at = self.frames();
        let Some(now) = self.frame_at().and_then(|f| at.iter().position(|k| *k == f)) else { return };
        let to = if later { at.get(now + 1) } else { now.checked_sub(1).map(|k| &at[k]) };
        if let Some(to) = to {
            self.move_block(live, at[now], *to, if later { Place::Above } else { Place::Below });
        }
    }
    /// The layers of frame `f` mixed into one, which stays in it: a frame turned into a layer would show on them all.
    /// False when `f` is not a frame.
    pub(super) fn flatten_frame(&mut self, live: &mut PixBuf, f: usize) -> bool {
        if !self.is_frame(f) {
            return false;
        }
        let run = self.block(f);
        if run.len() < 2 {
            return true;
        }
        let uid = self.list[f].uid;
        let px = self.in_colours(live.w, live.h, self.composed(live, &self.level_nodes(uid), None));
        self.next += 1;
        let mut layer = Layer::plain(self.next, "Layer 1");
        layer.parent = uid;
        layer.buf = Some(PixBuf::new(live.w, live.h, px));
        self.list.insert(f, layer);
        if self.active >= f {
            self.active += 1;
        }
        self.switch(live, f);
        let gone: Vec<Layer> = self.list.drain(run.start..f).collect();
        self.active = run.start;
        self.keep_removed(vec![(run.start, gone)]);
        self.tidy();
        live.dirty = Some(live.full());
        live.version += 1;
        true
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/layers/frames/tests.rs"]
mod tests;
