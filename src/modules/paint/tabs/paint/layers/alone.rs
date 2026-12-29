//! One layer or folder on its own: the picture that a wire takes from it, and the list of them a canvas offers.
use super::super::buf::PixBuf;
use super::{Only, Stack};
use std::hash::{Hash, Hasher};

/// A layer as the board lists it.
#[derive(Clone, PartialEq, Debug)]
pub struct Row {
    pub uid: u32,
    pub name: String,
    /// How many folders it is in.
    pub depth: usize,
    pub folder: bool,
    pub shown: bool,
    /// It has a dot of its own on its canvas.
    pub gives: bool,
    /// It has no picture: it changes the colours of what is under it.
    pub corrects: bool,
}

impl Stack {
    /// Brings `rows` up to date with the layers that a wire can go to or come from, top first.
    pub fn list_rows(&self, rows: &mut Vec<Row>) {
        let now = || (0..self.list.len()).rev().filter(|k| self.list[*k].rulers.is_none()).map(|k| (&self.list[k], self.depth(k)));
        let same = |(row, (l, depth)): (&Row, (&super::Layer, usize))| {
            (row.uid, row.name.as_str(), row.depth, row.folder) == (l.uid, l.name.as_str(), depth, l.folder)
                && (row.shown, row.gives, row.corrects) == (l.shown, l.gives, l.correction.is_some())
        };
        // Asked every frame, and mostly nothing is new.
        if rows.len() == now().count() && rows.iter().zip(now()).all(same) {
            return;
        }
        let row = |(l, depth): (&super::Layer, usize)| Row {
            uid: l.uid,
            name: l.name.clone(),
            depth,
            folder: l.folder,
            shown: l.shown,
            gives: l.gives,
            corrects: l.correction.is_some(),
        };
        *rows = now().map(row).collect();
    }
    /// Layer or folder `uid` as it looks with nothing else shown: with its mask, effects and opacity, and cut to the layer
    /// it is clipped to. None when it is gone.
    pub fn alone(&self, live: &PixBuf, uid: u32) -> Option<Vec<u8>> {
        let k = self.index_of(uid)?;
        let l = &self.list[k];
        if l.is_plain() {
            return Some(self.pixels(k, live).px.clone());
        }
        let block = self.block(k);
        let guide = |j: usize| self.list[j].linked.as_ref().is_some_and(|l| l.guide);
        let keep = (0..self.list.len()).map(|j| block.contains(&j) && !guide(j)).collect();
        Some(self.composed(live, &self.level_nodes(l.parent), Some(&Only { keep, open_base: None })))
    }
    /// Changes when the picture `alone` makes does.
    pub fn alone_key(&self, live: &PixBuf, uid: u32) -> Option<u64> {
        let k = self.index_of(uid)?;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (live.w, live.h, self.blend.key()).hash(&mut h);
        let base = self.clip_base_of(k).filter(|_| self.list[k].clipped).map(|b| self.block(b));
        for j in base.into_iter().flatten().chain(self.block(k)) {
            self.hash_layer(j, live, &mut h);
        }
        Some(h.finish())
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/layers/alone/tests.rs"]
mod tests;
