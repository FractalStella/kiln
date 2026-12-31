//! One picture's layers open on two canvases: each sends the other what changed since they last spoke, which comes in as
//! one step of undo. What changed on one side only is kept, whichever side that is.
use super::super::packed::{self, Key};
use super::{BlendSpace, Layer, Meta, PixBuf, Stack};
use std::{
    collections::{HashMap, HashSet},
    sync::atomic::{AtomicU64, Ordering},
};

/// A layer's name on both canvases, where its number is another. 0 is none.
type Kin = u64;
static NEXT_KIN: AtomicU64 = AtomicU64::new(1);

/// The layers from bottom to top, each with the folder it is in.
type Order = Vec<(Kin, Kin)>;

/// A layer as it was at some time: its settings, and which pixels and mask it had.
#[derive(Clone, PartialEq)]
struct State {
    settings: Meta,
    pixels: (Key, Option<Key>),
}

/// What a canvas knows of the other one that has its layers.
#[derive(Default)]
pub struct Shares {
    /// By layer number. A layer that took another's place has the same name, so undo and redo change nothing here.
    kin: HashMap<u32, Kin>,
    /// Both canvases had this last.
    seen: HashMap<Kin, State>,
    order: Order,
    blend: BlendSpace,
}
impl Shares {
    fn kin(&mut self, uid: u32) -> Kin {
        *self.kin.entry(uid).or_insert_with(|| NEXT_KIN.fetch_add(1, Ordering::Relaxed))
    }
    /// Gives every layer a name of its own: a deleted one can come back while another has taken its name.
    fn name(&mut self, list: &[Layer]) {
        let mut used = HashSet::new();
        for l in list {
            let kin = self.kin(l.uid);
            if !used.insert(kin) {
                self.kin.remove(&l.uid);
                used.insert(self.kin(l.uid));
            }
        }
    }
    fn order_of(&mut self, list: &[Layer]) -> Order {
        list.iter().map(|l| (self.kin(l.uid), if l.parent == 0 { 0 } else { self.kin(l.parent) })).collect()
    }
}

struct Sent {
    kin: Kin,
    settings: Meta,
    is_set: bool,
    is_painted: bool,
    /// There when it was painted, and always in a copy of the whole.
    layer: Option<Layer>,
}

/// Whether layers that are in both orders changed places, or went into other folders. New and deleted ones do not count.
fn has_moves(was: &Order, is: &Order) -> bool {
    let gone = |kin: Kin| !is.iter().any(|(k, _)| *k == kin);
    let was = was.iter().filter(|(k, _)| !gone(*k)).map(|(k, p)| (*k, folder_that(was, *p, |kin| !gone(kin))));
    let old: HashSet<Kin> = was.clone().map(|(k, _)| k).collect();
    !was.eq(is.iter().copied().filter(|(k, _)| old.contains(k)))
}
/// `parent`, or the nearest folder around it that `stays`.
fn folder_that(order: &Order, mut parent: Kin, stays: impl Fn(Kin) -> bool) -> Kin {
    while parent != 0 && !stays(parent) {
        parent = order.iter().find(|(k, _)| *k == parent).map_or(0, |(_, p)| *p);
    }
    parent
}

/// A canvas's layers for the other canvas, without their undo.
pub struct Copied {
    layers: Vec<Sent>,
    order: Order,
    is_moved: bool,
    /// Deleted since.
    gone: HashSet<Kin>,
    active: usize,
    size: (i32, i32),
    blend: BlendSpace,
    is_blend_new: bool,
}
impl Copied {
    pub fn size(&self) -> (i32, i32) {
        self.size
    }
    /// Whether anything changed since the canvases last spoke.
    pub fn is_news(&self) -> bool {
        self.is_moved || self.is_blend_new || !self.gone.is_empty() || self.layers.iter().any(|l| l.is_set || l.is_painted)
    }
    /// Takes in what an `older` one says that was never read.
    pub fn after(mut self, older: Copied) -> Copied {
        let mut was: HashMap<Kin, Sent> = older.layers.into_iter().map(|l| (l.kin, l)).collect();
        for l in &mut self.layers {
            let Some(was) = was.remove(&l.kin) else { continue };
            l.is_set |= was.is_set;
            if !l.is_painted && was.is_painted {
                (l.is_painted, l.layer) = (true, was.layer);
                if let Some(layer) = &mut l.layer {
                    set(layer, &l.settings);
                }
            }
        }
        self.gone.extend(older.gone);
        self.gone.retain(|kin| !self.order.iter().any(|(k, _)| k == kin));
        self.is_moved |= older.is_moved;
        self.is_blend_new |= older.is_blend_new;
        self
    }
    /// A canvas of its own with these layers, from a copy of the whole.
    pub fn open(self) -> (Stack, PixBuf, Shares) {
        let (w, h) = self.size;
        let mut shares = Shares { blend: self.blend, ..Shares::default() };
        let mut list: Vec<Layer> = vec![];
        for sent in self.layers {
            let Some(layer) = sent.layer else { continue };
            shares.kin.insert(layer.uid, sent.kin);
            list.push(layer);
        }
        let active = self.active.min(list.len().saturating_sub(1));
        let next = list.iter().map(|l| l.uid).max().unwrap_or(0);
        let live = list.get_mut(active).and_then(|l| l.buf.take()).unwrap_or_else(|| clear(w, h));
        let stack = Stack { list, active, next, blend: self.blend, ..Stack::default() };
        shares.seen = stack.states(&live, &mut shares);
        shares.order = shares.order_of(&stack.list);
        (stack, live, shares)
    }
}

/// What `Stack::take_over` did.
#[derive(Default, Debug, PartialEq)]
pub struct Taken {
    /// Which new layer took the place of which: the old number, then the new one.
    pub replaced: Vec<(u32, u32)>,
    /// Which new layer is one that was deleted here, by their numbers.
    pub returned: Vec<(u32, u32)>,
    /// One of them was painted on here too: only undo has that now.
    pub is_clash: bool,
}

fn clear(w: i32, h: i32) -> PixBuf {
    PixBuf::new(w, h, vec![0; w as usize * h as usize * 4])
}
/// Whether two layers have the same pixels and the same mask.
fn is_same(a: &Layer, b: &Layer) -> bool {
    let is_same = |a: Option<&PixBuf>, b: Option<&PixBuf>| a.map(|b| &b.px) == b.map(|b| &b.px);
    is_same(a.buf.as_ref(), b.buf.as_ref()) && is_same(a.kept_mask(a.mask_id), b.kept_mask(b.mask_id))
}
/// Gives a layer settings that came from another one; its mask keeps its number.
fn set(l: &mut Layer, to: &Meta) {
    let mask = l.mask_id;
    to.put(l);
    l.mask_id = mask;
}

/// Whether something in folder `parent` can stand at `at`: from there to the folder everything is in it.
fn fits(out: &Order, at: usize, parent: Kin) -> bool {
    let folder_of = |kin: Kin| out.iter().find(|(k, _)| *k == kin).map_or(0, |(_, p)| *p);
    let is_in = |mut kin: Kin| {
        for _ in 0..out.len() {
            if kin == parent || kin == 0 {
                break;
            }
            kin = folder_of(kin);
        }
        kin == parent
    };
    out.iter().position(|(k, _)| *k == parent).is_some_and(|end| at <= end && out[at..end].iter().all(|(_, p)| is_in(*p)))
}
/// `base`, with what only `other` has where it stood there.
fn joined(base: &Order, other: &Order, stays: impl Fn(Kin) -> bool) -> Order {
    // What was in a folder that is gone is in the one around it.
    let both: Order = base.iter().chain(other).copied().collect();
    let place = |(kin, parent): (Kin, Kin)| (kin, folder_that(&both, parent, &stays));
    let mut out: Order = base.iter().copied().filter(|(k, _)| stays(*k)).map(place).collect();
    let extra: HashSet<Kin> = other.iter().map(|(k, _)| *k).filter(|k| stays(*k) && !out.iter().any(|(o, _)| o == k)).collect();
    let mut at = 0;
    for (kin, parent) in other.iter().copied().map(place) {
        if !extra.contains(&kin) {
            at = out.iter().position(|(k, _)| *k == kin).map_or(at, |i| i + 1);
            continue;
        }
        let mut place = parent;
        if !extra.contains(&parent) && (parent == 0 || !fits(&out, at, parent)) {
            // Over the folder that what is under it went into, or else beside that.
            let index = |kin: Kin| out.iter().position(|(k, _)| *k == kin);
            let under = out[..at].iter().rposition(|(k, _)| !extra.contains(k));
            let mut around = under;
            while let Some(i) = around.filter(|i| out[*i].1 != parent) {
                around = index(out[i].1);
            }
            match around {
                Some(i) => at = at.max(i + 1),
                None => place = under.map_or(0, |i| out[i].1),
            }
        }
        out.insert(at, (kin, place));
        at += 1;
    }
    out
}

impl Stack {
    /// Layer `k` once more, as number `uid`, with its own pixels and mask and no undo.
    pub(super) fn copy_of(&self, k: usize, live: &PixBuf, uid: u32) -> Layer {
        let l = &self.list[k];
        let same = |b: &PixBuf| PixBuf::new(b.w, b.h, b.px.clone());
        let mut copy = Layer { buf: Some(same(self.pixels(k, live))), ..Layer::plain(uid, "") };
        Meta::of(l).put(&mut copy);
        (copy.flats_made, copy.open, copy.mask_last) = (l.flats_made.clone(), l.open, l.mask_last);
        copy.masks = self.mask_px(k, live).map(|b| (l.mask_id, same(b))).into_iter().collect();
        copy
    }
    fn states(&self, live: &PixBuf, shares: &mut Shares) -> HashMap<Kin, State> {
        shares.name(&self.list);
        let state = |(k, l): (usize, &Layer)| {
            // Its numbers are this canvas's own, and its place is in the order.
            let settings = Meta { uid: 0, parent: 0, mask_id: 0, ..Meta::of(l) };
            let pixels = (packed::key(self.pixels(k, live)), self.mask_px(k, live).map(packed::key));
            (shares.kin(l.uid), State { settings, pixels })
        };
        self.list.iter().enumerate().map(state).collect()
    }
    /// What changed since the canvas that `shares` is about last heard from here: that one has all of it then. The
    /// `whole` has every layer's pixels, for a canvas that may not be there any more.
    pub fn copied(&self, live: &PixBuf, shares: &mut Shares, whole: bool) -> Copied {
        let now = self.states(live, shares);
        let order = shares.order_of(&self.list);
        let sent = |(k, (kin, _)): (usize, &(Kin, Kin))| {
            let (is, was) = (&now[kin], shares.seen.get(kin));
            let is_painted = was.is_none_or(|was| was.pixels != is.pixels);
            Sent {
                kin: *kin,
                settings: is.settings.clone(),
                is_set: was.is_none_or(|was| was.settings != is.settings),
                is_painted,
                layer: (whole || is_painted).then(|| self.copy_of(k, live, self.list[k].uid)),
            }
        };
        let out = Copied {
            layers: order.iter().enumerate().map(sent).collect(),
            is_moved: has_moves(&shares.order, &order),
            gone: shares.order.iter().map(|(k, _)| *k).filter(|k| !now.contains_key(k)).collect(),
            order: order.clone(),
            active: self.active,
            size: (live.w, live.h),
            blend: self.blend,
            is_blend_new: self.blend != shares.blend,
        };
        (shares.seen, shares.order, shares.blend) = (now, order, self.blend);
        out
    }
    /// Brings in what changed on the other canvas, which has to be as large. A layer that was painted on there is a new
    /// layer in the old one's place, so undo brings the old one back; every other one stays, with its undo. None when
    /// nothing changed there.
    pub fn take_over(&mut self, live: &mut PixBuf, from: Copied, shares: &mut Shares) -> Option<Taken> {
        if !from.is_news() {
            return None;
        }
        if live.end() {
            self.wrote();
        }
        self.edit_mask(live, false);
        if from.is_blend_new {
            self.set_blend(live, from.blend);
            shares.blend = from.blend;
        }
        let here = self.states(live, shares);
        let order = shares.order_of(&self.list);
        let is_painted_here = |shares: &Shares, kin: Kin| shares.seen.get(&kin).map(|was| was.pixels) != here.get(&kin).map(|is| is.pixels);
        let current = order[self.active].0;
        self.list[self.active].buf = Some(std::mem::replace(live, PixBuf::new(1, 1, vec![0; 4])));
        let mut mine: HashMap<Kin, Layer> = order.iter().map(|(k, _)| *k).zip(std::mem::take(&mut self.list)).collect();
        let (mut taken, mut heard) = (Taken::default(), HashMap::new());
        for sent in from.layers {
            let kin = sent.kin;
            let new = sent.layer.filter(|_| sent.is_painted);
            let layer = match (mine.remove(&kin), new) {
                (Some(own), Some(mut new)) if !is_same(&own, &new) => {
                    taken.is_clash |= is_painted_here(shares, kin);
                    if !sent.is_set {
                        set(&mut new, &Meta::of(&own));
                    }
                    self.next += 1;
                    new.uid = self.next;
                    taken.replaced.push((own.uid, new.uid));
                    self.limbo.push(own);
                    new
                }
                (Some(mut own), _) => {
                    if sent.is_set {
                        set(&mut own, &sent.settings);
                    }
                    own
                }
                (None, Some(mut new)) => {
                    self.next += 1;
                    new.uid = self.next;
                    let old = shares.kin.iter().filter(|(_, k)| **k == kin).map(|(uid, _)| *uid).max();
                    taken.returned.extend(old.map(|old| (old, new.uid)));
                    new
                }
                // Deleted here, and not touched there.
                (None, None) => continue,
            };
            shares.kin.insert(layer.uid, kin);
            heard.insert(kin, (sent.is_set, sent.is_painted));
            mine.insert(kin, layer);
        }
        // What was deleted there goes, unless it was painted on here since.
        let is_gone = |kin: Kin| from.gone.contains(&kin) && !is_painted_here(shares, kin);
        let stays = |kin: Kin| mine.contains_key(&kin) && !is_gone(kin);
        let (base, other) = if from.is_moved { (&from.order, &order) } else { (&order, &from.order) };
        let mut to = joined(base, other, stays);
        if to.is_empty() {
            // A canvas always has a layer.
            to.clone_from(&order);
        }
        let uids: HashMap<Kin, u32> = mine.iter().map(|(kin, l)| (*kin, l.uid)).collect();
        for (kin, parent) in &to {
            let Some(mut layer) = mine.remove(kin) else { continue };
            layer.parent = uids.get(parent).copied().unwrap_or(0);
            self.list.push(layer);
        }
        self.tidy();
        self.limbo.extend(mine.into_values());
        let at = to.iter().position(|(k, _)| *k == current);
        self.active = at.unwrap_or(from.active).min(self.list.len() - 1);
        self.solo_was = None;
        let mut incoming = self.list[self.active].buf.take().unwrap_or_else(|| clear(from.size.0, from.size.1));
        incoming.resized = true;
        incoming.dirty = Some(incoming.full());
        *live = incoming;
        self.lend_colours(live);
        // What changed here and was not sent yet still counts as new.
        for (kin, is) in self.states(live, shares) {
            let (set, painted) = heard.get(&kin).copied().unwrap_or_default();
            match (shares.seen.get_mut(&kin), here.get(&kin)) {
                (Some(seen), Some(was)) => {
                    if painted || was.pixels == seen.pixels {
                        seen.pixels = is.pixels;
                    }
                    if set || was.settings == seen.settings {
                        seen.settings = is.settings;
                    }
                }
                _ if set || painted => _ = shares.seen.insert(kin, is),
                _ => {}
            }
        }
        // The other canvas has these, in this order.
        shares.seen.retain(|kin, _| from.order.iter().any(|(k, _)| k == kin));
        shares.order = from.order;
        Some(taken)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/picture/layers/copies/tests.rs"]
mod tests;
