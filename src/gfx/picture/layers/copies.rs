//! One picture's layers open in two places: a copy of them goes from the one to the other, and what changed there comes
//! back as one step of undo.
use super::{BlendSpace, Layer, Meta, PixBuf, Stack};
use std::collections::HashMap;

/// A canvas's layers apart from it, without their undo.
pub struct Copied {
    layers: Vec<Layer>,
    active: usize,
    size: (i32, i32),
    blend: BlendSpace,
    /// Which of the receiver's layers each of these is, as far as the sender knows, by their numbers.
    known: HashMap<u32, u32>,
}
impl Copied {
    pub fn size(&self) -> (i32, i32) {
        self.size
    }
    /// A canvas of its own with these layers.
    pub fn open(mut self) -> (Stack, PixBuf, Shares) {
        let (w, h) = self.size;
        let mine = self.layers.iter().map(|l| (l.uid, l.uid)).collect();
        let next = self.layers.iter().map(|l| l.uid).max().unwrap_or(0);
        let live = self.layers[self.active].buf.take().unwrap_or_else(|| clear(w, h));
        let stack = Stack { list: self.layers, active: self.active, next, blend: self.blend, ..Stack::default() };
        (stack, live, Shares { mine })
    }
}

/// Which layers of this canvas are which of the other one's: theirs, then ours.
#[derive(Default)]
pub struct Shares {
    mine: HashMap<u32, u32>,
}

fn clear(w: i32, h: i32) -> PixBuf {
    PixBuf::new(w, h, vec![0; w as usize * h as usize * 4])
}
/// Whether two layers have the same pixels and the same mask.
fn is_same(a: &Layer, b: &Layer) -> bool {
    let is_same = |a: Option<&PixBuf>, b: Option<&PixBuf>| a.map(|b| &b.px) == b.map(|b| &b.px);
    is_same(a.buf.as_ref(), b.buf.as_ref()) && is_same(a.kept_mask(a.mask_id), b.kept_mask(b.mask_id))
}

impl Stack {
    /// Layer `k` once more, as number `uid`, with its own pixels and mask and no undo.
    pub(super) fn copy_of(&self, k: usize, live: &PixBuf, uid: u32) -> Layer {
        let l = &self.list[k];
        let mut copy = Layer { buf: Some(PixBuf::new(live.w, live.h, self.pixels(k, live).px.clone())), ..Layer::plain(uid, "") };
        Meta::of(l).put(&mut copy);
        (copy.flats_made, copy.open) = (l.flats_made.clone(), l.open);
        copy.copy_mask(self.mask_copy(k, live));
        copy
    }
    /// The layers as they are now, for the canvas that `shares` is about.
    pub fn copied(&self, live: &PixBuf, shares: &Shares) -> Copied {
        Copied {
            layers: (0..self.list.len()).map(|k| self.copy_of(k, live, self.list[k].uid)).collect(),
            active: self.active,
            size: (live.w, live.h),
            blend: self.blend,
            known: shares.mine.iter().map(|(theirs, mine)| (*mine, *theirs)).collect(),
        }
    }
    /// Makes the layers those of `from`, which has to be as large. A layer whose pixels are the same stays the one it
    /// was, with its undo; one that was painted on elsewhere is a new layer in its place, so undo brings the old one
    /// back. Says which ones took whose place: the old number, then the new one.
    pub fn take_over(&mut self, live: &mut PixBuf, from: Copied, shares: &mut Shares) -> Vec<(u32, u32)> {
        self.edit_mask(live, false);
        live.end();
        self.list[self.active].buf = Some(std::mem::replace(live, PixBuf::new(1, 1, vec![0; 4])));
        let mut pool = std::mem::take(&mut self.list);
        let (mut uids, mut replaced) = (HashMap::new(), vec![]);
        for mut theirs in from.layers {
            let uid = theirs.uid;
            let own = shares.mine.get(&uid).or(from.known.get(&uid)).copied();
            let at = own.and_then(|own| pool.iter().position(|l| l.uid == own));
            let layer = match at.filter(|at| is_same(&pool[*at], &theirs)) {
                Some(at) => {
                    let mut layer = pool.remove(at);
                    let mask = layer.mask_id;
                    Meta::of(&theirs).put(&mut layer);
                    layer.mask_id = mask;
                    layer
                }
                None => {
                    self.next += 1;
                    theirs.uid = self.next;
                    replaced.extend(own.map(|own| (own, self.next)));
                    theirs
                }
            };
            uids.insert(uid, layer.uid);
            self.list.push(layer);
        }
        for l in &mut self.list {
            l.parent = uids.get(&l.parent).copied().unwrap_or(0);
        }
        shares.mine = uids;
        self.limbo.append(&mut pool);
        self.active = from.active.min(self.list.len() - 1);
        self.solo_was = None;
        let mut incoming = self.list[self.active].buf.take().unwrap_or_else(|| clear(from.size.0, from.size.1));
        incoming.resized = true;
        incoming.dirty = Some(incoming.full());
        *live = incoming;
        self.lend_colours(live);
        replaced
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/picture/layers/copies/tests.rs"]
mod tests;
