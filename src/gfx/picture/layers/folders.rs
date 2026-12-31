//! Layer folders (QA-0149). `Stack::list` stays flat, bottom first; a folder sits right over its contents, which
//! name it as their `parent`. These helpers keep that shape and read it as a tree.
use super::super::buf::PixBuf;
use super::settings::Meta;
use super::{Layer, Stack};
use std::collections::HashMap;
use std::ops::Range;

/// One entry of a level of the tree, bottom first: a layer, or a folder with the entries inside it.
pub(in super::super) enum Node {
    Layer(usize),
    Folder(usize, Vec<Node>),
}
impl Node {
    pub(super) fn index(&self) -> usize {
        match self {
            Node::Layer(k) | Node::Folder(k, _) => *k,
        }
    }
}

/// Where a dragged layer lands next to the row it is dropped on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Above,
    Below,
    /// At the top of a folder's contents.
    Into,
}

impl Stack {
    fn uid_index(&self) -> HashMap<u32, usize> {
        self.list.iter().enumerate().map(|(k, l)| (l.uid, k)).collect()
    }
    /// The index of the layer with `uid`, None for 0 (the top level) or a uid no longer in the list.
    pub(super) fn index_of(&self, uid: u32) -> Option<usize> {
        if uid == 0 { None } else { self.list.iter().position(|l| l.uid == uid) }
    }
    /// True when layer `k` is somewhere inside the folder `folder` (a uid).
    pub fn is_inside(&self, k: usize, folder: u32) -> bool {
        let mut parent = self.list[k].parent;
        // A bound on the walk, in case a broken file loops.
        for _ in 0..self.list.len() {
            if parent == 0 {
                return false;
            }
            if parent == folder {
                return true;
            }
            parent = self.index_of(parent).map_or(0, |p| self.list[p].parent);
        }
        false
    }
    /// The folder layer `k` is in, None at the top level.
    pub fn folder_of(&self, k: usize) -> Option<usize> {
        self.index_of(self.list[k].parent)
    }
    /// The folder whose contents end (at the bottom) with layer `k`, None when `k` is not its folder's last.
    pub fn ends_folder(&self, k: usize) -> Option<usize> {
        self.folder_of(k).filter(|&f| self.block(f).start == self.block(k).start)
    }
    /// True when layer `k` is one of `uids` or inside one of them.
    pub fn holds(&self, uids: &[u32], k: usize) -> bool {
        uids.iter().any(|&uid| self.list[k].uid == uid || self.is_inside(k, uid))
    }
    /// How many folders layer `k` is in.
    pub fn depth(&self, k: usize) -> usize {
        let mut parent = self.list[k].parent;
        let mut depth = 0;
        while parent != 0 && depth < self.list.len() {
            depth += 1;
            parent = self.index_of(parent).map_or(0, |p| self.list[p].parent);
        }
        depth
    }
    /// The indices layer `k` covers: itself, and for a folder everything in it (right under it).
    pub fn block(&self, k: usize) -> Range<usize> {
        let mut start = k;
        if self.list[k].folder {
            let uid = self.list[k].uid;
            while start > 0 && self.is_inside(start - 1, uid) {
                start -= 1;
            }
        }
        start..k + 1
    }
    /// True when a folder layer `k` is in is folded shut, so its row is not listed.
    pub fn folded_away(&self, k: usize) -> bool {
        let mut parent = self.list[k].parent;
        for _ in 0..self.list.len() {
            let Some(p) = self.index_of(parent) else { return false };
            if !self.list[p].open {
                return true;
            }
            parent = self.list[p].parent;
        }
        false
    }
    /// True when a folder layer `k` is in is hidden, or another frame shows, so painting on it would not show.
    pub fn hidden_by_folder(&self, k: usize) -> bool {
        self.other_frame(k) || self.in_hidden_folder(k)
    }
    /// True when a folder layer `k` is in is hidden, whichever frame shows.
    pub(super) fn in_hidden_folder(&self, k: usize) -> bool {
        let mut parent = self.list[k].parent;
        for _ in 0..self.list.len() {
            let Some(p) = self.index_of(parent) else { return false };
            if !self.list[p].shown {
                return true;
            }
            parent = self.list[p].parent;
        }
        false
    }

    /// The stack as a tree, for compositing: of the animation frames only the one that shows.
    pub(super) fn tree(&self) -> Vec<Node> {
        self.frame_tree(self.frame_at())
    }
    fn level(&self, uids: &HashMap<u32, usize>, range: Range<usize>, parent: u32) -> Vec<Node> {
        let mut out = vec![];
        let mut j = range.start;
        while j < range.end {
            // The entry of this level that layer j belongs to: itself, or the folder over it.
            let mut top = j;
            for _ in 0..self.list.len() {
                let p = self.list[top].parent;
                if p == parent {
                    break;
                }
                match uids.get(&p) {
                    Some(&up) if up > top && up < range.end => top = up,
                    _ => break,
                }
            }
            if self.list[top].folder && top > j && self.list[top].parent == parent {
                out.push(Node::Folder(top, self.level(uids, j..top, self.list[top].uid)));
                j = top + 1;
            } else if self.list[j].folder {
                out.push(Node::Folder(j, vec![]));
                j += 1;
            } else {
                out.push(Node::Layer(j));
                j += 1;
            }
        }
        out
    }

    /// Puts layers back in shape after a structural change: a `parent` that is not a folder any more becomes the top
    /// level, and a layer that ended up outside its folder's run joins the folder's own level.
    pub(super) fn tidy(&mut self) {
        for _ in 0..=self.list.len() {
            let mut fixed = false;
            let uids = self.uid_index();
            for k in 0..self.list.len() {
                let p = self.list[k].parent;
                if p != 0 && !uids.get(&p).is_some_and(|&f| self.list[f].folder && f != k) {
                    self.list[k].parent = 0;
                    fixed = true;
                }
            }
            for f in 0..self.list.len() {
                if !self.list[f].folder {
                    continue;
                }
                let (uid, up) = (self.list[f].uid, self.list[f].parent);
                let run = self.block(f);
                for k in (0..run.start).chain(f + 1..self.list.len()) {
                    if self.list[k].parent == uid {
                        self.list[k].parent = up;
                        fixed = true;
                    }
                }
            }
            if !fixed {
                return;
            }
        }
    }

    /// The first "Folder N" no layer is called yet.
    fn free_folder_name(&self) -> String {
        self.free_numbered("Folder")
    }
    /// A new empty folder over the current layer or folder, beside it, and makes it current.
    /// An empty folder in folder `parent`, not yet in the list.
    pub(super) fn new_folder(&mut self, live: &PixBuf, name: String, parent: u32) -> Layer {
        self.next += 1;
        let mut folder = Layer::plain(self.next, name);
        (folder.folder, folder.parent) = (true, parent);
        folder.buf = Some(PixBuf::new(live.w, live.h, vec![0u8; live.px.len()]));
        folder
    }
    pub fn add_folder(&mut self, live: &mut PixBuf) {
        let name = self.free_folder_name();
        let folder = self.new_folder(live, name, self.list[self.active].parent);
        let at = self.active + 1;
        self.list.insert(at, folder);
        self.switch(live, at);
    }
    /// A copy of the current folder and everything in it, over the original.
    pub(super) fn duplicate_folder(&mut self, live: &mut PixBuf) {
        let run = self.block(self.active);
        let mut uids = HashMap::new();
        let mut copies = vec![];
        for k in run.clone() {
            let l = &self.list[k];
            self.next += 1;
            uids.insert(l.uid, self.next);
            let name = if k == self.active { format!("{} copy", l.name) } else { l.name.clone() };
            let mut copy = Layer { buf: Some(PixBuf::new(live.w, live.h, self.pixels(k, live).px.clone())), ..Layer::plain(self.next, "") };
            Meta::of(l).put(&mut copy);
            copy.flats_made = l.flats_made.clone();
            (copy.name, copy.open, copy.reference) = (name, l.open, false);
            copy.copy_mask(self.mask_copy(k, live));
            copies.push(copy);
        }
        for c in &mut copies {
            if let Some(&p) = uids.get(&c.parent) {
                c.parent = p;
            }
        }
        let at = run.end;
        let n = copies.len();
        self.list.splice(at..at, copies);
        self.switch(live, at + n - 1);
    }

    /// Moves layer `from` (a folder with its contents) next to row `to`. The current layer stays current.
    pub fn move_block(&mut self, live: &mut PixBuf, from: usize, to: usize, place: Place) {
        let n = self.list.len();
        if from >= n || to >= n {
            return;
        }
        let run = self.block(from);
        if run.contains(&to) {
            return;
        }
        let target = &self.list[to];
        let into = place == Place::Into && target.folder;
        let (at, parent) = match place {
            _ if into => (to, target.uid),
            Place::Below => (self.block(to).start, target.parent),
            _ => (to + 1, target.parent),
        };
        // The frame that shows stays when the current layer leaves it.
        self.frame = self.frame_uid();
        let current = self.list[self.active].uid;
        let len = run.len();
        let moved: Vec<Layer> = self.list.drain(run.clone()).collect();
        let at = if at > run.start { at - len } else { at };
        self.list.splice(at..at, moved);
        self.list[at + len - 1].parent = parent;
        if into {
            self.list[at + len].open = true;
        }
        self.active = self.list.iter().position(|l| l.uid == current).unwrap_or(0);
        self.tidy();
        live.dirty = Some(live.full());
        live.version += 1;
    }
    /// The row the current layer moves past when shifted up or down inside its folder, if there is one.
    pub fn shift_target(&self, up: bool) -> Option<usize> {
        let run = self.block(self.active);
        let parent = self.list[self.active].parent;
        if up {
            let next = run.end;
            if next >= self.list.len() {
                return None;
            }
            // The entry beside us whose run starts right over ours.
            (next..self.list.len()).find(|&k| self.list[k].parent == parent && self.block(k).start == next)
        } else {
            let below = run.start.checked_sub(1)?;
            (self.list[below].parent == parent).then_some(below)
        }
    }
    /// Delete needs something left over: not the only top-level folder holding every layer.
    pub fn can_remove(&self) -> bool {
        self.block(self.active).len() < self.list.len()
    }
    /// Where a block taken out of folder `parent` (a uid, 0 for the top level) at index `at` goes back, and the
    /// folder it lands in: back in that folder, at `at` when that is still a place between the folder's entries,
    /// else just over the entry `at` falls inside, or at the top of the folder's contents when `at` is outside it
    /// now. A folder that is gone gives the top level.
    pub(super) fn slot_for(&self, at: usize, parent: u32) -> (usize, u32) {
        let (parent, start, end) = match self.index_of(parent).filter(|&f| self.list[f].folder) {
            Some(f) => (parent, self.block(f).start, f),
            None => (0, 0, self.list.len()),
        };
        let mut at = if (start..=end).contains(&at) { at } else { end };
        if at > start {
            let mut j = at - 1;
            for _ in 0..self.list.len() {
                if self.list[j].parent == parent {
                    break;
                }
                match self.index_of(self.list[j].parent) {
                    Some(up) => j = up,
                    None => break,
                }
            }
            at = j + 1;
        }
        (at, parent)
    }
    /// The entries of folder `folder` (a uid, 0 for the top level) as a tree, for compositing.
    pub(super) fn level_nodes(&self, folder: u32) -> Vec<Node> {
        match self.index_of(folder) {
            Some(f) => self.level(&self.uid_index(), self.block(f).start..f, folder),
            None => self.level(&self.uid_index(), 0..self.list.len(), 0),
        }
    }
    /// The deepest folder (a uid, 0 for the top level) that holds every layer of `at`.
    pub(super) fn common_folder(&self, at: &[usize]) -> u32 {
        let Some(&first) = at.first() else { return 0 };
        let mut p = self.list[first].parent;
        for _ in 0..self.list.len() {
            if p == 0 || at.iter().all(|&k| self.is_inside(k, p)) {
                return p;
            }
            p = self.index_of(p).map_or(0, |f| self.list[f].parent);
        }
        0
    }
    /// Turns the current folder into one layer that looks the same (its contents mixed together, with the folder's
    /// own opacity, blend mode, colour and visibility). The folder and its contents go to "Bring back".
    pub fn convert_to_layer(&mut self, live: &mut PixBuf) {
        let f = self.active;
        if !self.list[f].folder || self.flatten_frame(live, f) {
            return;
        }
        let run = self.block(f);
        let px = self.composed(live, &self.level_nodes(self.list[f].uid), self.but_guides().as_ref());
        let px = self.in_colours(live.w, live.h, px);
        self.next += 1;
        let l = &self.list[f];
        let mut layer = Layer { buf: Some(PixBuf::new(live.w, live.h, px)), ..Layer::plain(self.next, l.name.clone()) };
        (layer.shown, layer.opacity, layer.mode, layer.clipped) = (l.shown, l.opacity, l.mode, l.clipped);
        (layer.tint_on, layer.tint, layer.parent) = (l.tint_on, l.tint, l.parent);
        layer.fill = l.fill;
        // The effects follow the new layer's shape, which is what the folder showed: they look the same and stay editable.
        layer.effects = l.effects;
        layer.copy_mask(self.mask_copy(f, live));
        layer.mask_on = l.mask_on;
        self.list.insert(f + 1, layer);
        self.switch(live, f + 1);
        let gone: Vec<Layer> = self.list.drain(run.clone()).collect();
        self.active = run.start;
        self.keep_removed(vec![(run.start, gone)]);
        self.tidy();
        live.dirty = Some(live.full());
        live.version += 1;
    }
}
