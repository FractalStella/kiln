//! Indexed colour: a palette of numbered slots. On an indexed canvas (`layers/indexed.rs`) every pixel is one of the
//! slots' colours, and no two slots have the same one, so a pixel's colour says which slot it is. Drawing, undo, moving
//! and saving therefore go on as on any canvas, at no cost, and changing a slot's colour changes exactly its pixels
//! (`Slots::changes`), never by which colour is nearest. A slot given a colour another one has gets the colour next to it,
//! which the eye cannot tell apart.
use super::dots::Dot;
use super::links::End;
use super::ops::{Img, apart, map_colours, nearest_of};
use crate::gfx::retro;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Half see-through: a machine shows a pixel at this alpha or more, and drops one under it.
const SOLID: u8 = 128;
/// A colour a stroke mixed may be this much further (squared) from the brush's own slot than from the nearest one and
/// still be the brush's: rounding must not choose between two slots that look the same.
const ROUNDING: i32 = 12;
/// Slots read from a file are numbered below this, so that there are always numbers left.
const TOP: u32 = u32::MAX / 2;
/// A colour of a picture this near (squared) to one a slot began with is that slot's: the main colours of a picture move
/// a little while it is painted.
const SAME: i32 = 48 * 48;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Slots {
    /// What each slot looks like now, all different.
    pub colours: Vec<[u8; 3]>,
    /// The number of each slot, which it keeps wherever it stands in the list.
    #[serde(default)]
    ids: Vec<u32>,
    /// The colour each slot began with: what a picture from outside is matched to, so that it follows the slot.
    #[serde(default)]
    base: Vec<[u8; 3]>,
    /// The number of the next slot. Never one that was used: a pixel in an undo step may still have it.
    #[serde(default)]
    next: u32,
    /// The old hardware whose limits the canvas keeps (`retro::Machine::name`), which also has no half-clear pixels.
    #[serde(default)]
    pub machine: Option<String>,
    /// The dot of the board that a canvas takes these colours from. The canvas holds its wire, as a linked layer does.
    #[serde(default)]
    pub from: Option<(End, Dot)>,
}

/// `c`, or the colour nearest to it that is not in `taken`.
fn free(c: [u8; 3], taken: &[[u8; 3]]) -> [u8; 3] {
    if !taken.contains(&c) {
        return c;
    }
    let taken: HashSet<[u8; 3]> = taken.iter().copied().collect();
    let to = |v: u8, by: i32| u8::try_from(i32::from(v) + by).ok();
    (1..=i32::from(u8::MAX))
        .find_map(|r| {
            let steps = || -r..=r;
            // Blue shows least, green most.
            let all = steps().flat_map(|g| steps().flat_map(move |red| steps().map(move |b| [red, g, b])));
            all.filter_map(|[red, g, b]| Some([to(c[0], red)?, to(c[1], g)?, to(c[2], b)?]))
                .filter(|n| !taken.contains(n))
                .min_by_key(|n| (apart(*n, c), n[1].abs_diff(c[1]), n[0].abs_diff(c[0])))
        })
        .unwrap_or(c)
}

/// `c` as machine `m` shows it.
fn on(c: [u8; 3], m: &retro::Machine) -> [u8; 3] {
    let [r, g, b, _] = retro::on_machine([c[0], c[1], c[2], 255], m);
    [r, g, b]
}

impl Slots {
    fn empty(machine: Option<String>) -> Slots {
        Slots { colours: vec![], ids: vec![], base: vec![], next: 0, machine, from: None }
    }
    fn push(&mut self, c: [u8; 3], id: Option<u32>, base: Option<[u8; 3]>) {
        let id = id.unwrap_or(self.next);
        self.next = self.next.max(id + 1);
        self.ids.push(id);
        self.base.push(base.unwrap_or(c));
        self.colours.push(c);
    }
    /// A slot for each colour of `colours`, one for those that are there twice; None with no colour.
    pub fn new(colours: &[[u8; 3]], machine: Option<&retro::Machine>) -> Option<Arc<Slots>> {
        Slots::empty(machine.map(|m| m.name.to_string())).placed(colours).map(Arc::new)
    }
    /// A slot for each of `colours` by its place, also for those that are there twice.
    pub fn of(colours: &[[u8; 3]]) -> Slots {
        let mut to = Slots::empty(None);
        for c in colours {
            to.push(free(*c, &to.colours), None, Some(*c));
        }
        to
    }
    /// The slots of a picture whose main colours are now `found`, one for each in that order, with the changes made in
    /// these: a changed slot stands for the found colour nearest to the one it began with, and stays, at the end, when
    /// that is gone.
    pub fn with_found(&self, found: &[[u8; 3]]) -> Slots {
        let mut stands: Vec<Option<usize>> = vec![None; found.len()];
        let mut gone = vec![];
        for k in (0..self.colours.len()).filter(|k| self.colours[*k] != self.base[*k]) {
            let near = (0..found.len()).filter(|n| stands[*n].is_none()).min_by_key(|n| apart(found[*n], self.base[k]));
            match near.filter(|n| apart(found[*n], self.base[k]) <= SAME) {
                Some(n) => stands[n] = Some(k),
                None => gone.push(k),
            }
        }
        let mut to = Slots { next: self.next, ..Slots::empty(None) };
        for (c, stands) in found.iter().zip(stands) {
            // One that was there keeps its number, which the canvases on this palette go by.
            let k = stands.or_else(|| self.base.iter().position(|b| b == c).filter(|k| self.colours[*k] == *c));
            let (colour, base) = stands.map_or((*c, *c), |k| (self.colours[k], self.base[k]));
            to.push(free(colour, &to.colours), k.map(|k| self.ids[k]), Some(base));
        }
        for k in gone {
            to.push(free(self.colours[k], &to.colours), Some(self.ids[k]), Some(self.base[k]));
        }
        to
    }
    /// These slots in the colours that `newer` has for them.
    pub fn in_colours_of(mut self, newer: &Slots) -> Slots {
        for k in 0..self.colours.len() {
            if let Some(n) = newer.place_of(&self, k) {
                self.colours[k] = newer.colours[n];
            }
        }
        self
    }
    /// The colours the slots began with, by place.
    pub fn began(&self) -> &[[u8; 3]] {
        &self.base
    }
    /// The slots as a file had them, whatever it said; None without any.
    pub fn sound(self) -> Option<Slots> {
        let mut to = Slots { next: self.next.min(TOP), from: self.from, ..Slots::empty(self.machine) };
        for (k, c) in self.colours.iter().enumerate() {
            let id = self.ids.get(k).copied().filter(|id| *id < TOP && !to.ids.contains(id));
            to.push(free(*c, &to.colours), id, self.base.get(k).copied());
        }
        (!to.colours.is_empty()).then_some(to)
    }
    /// The canvas kept these: read from its saved layers.
    pub fn read(v: &serde_json::Value) -> Option<Arc<Slots>> {
        serde_json::from_value::<Slots>(v.clone()).ok().and_then(Slots::sound).map(Arc::new)
    }
    pub fn machine(&self) -> Option<&'static retro::Machine> {
        retro::machine(self.machine.as_deref()?)
    }

    /// The same slots, taken from the dot `from` of the board or from nothing. No machine makes them.
    pub fn taken_from(self, from: Option<(End, Dot)>) -> Slots {
        Slots { from, machine: None, ..self }
    }

    /// These slots in the colours of `list`, by place: the first slot gets the first colour. A longer list adds slots, a
    /// shorter one takes the last ones out. None when nothing is left.
    pub fn placed(&self, list: &[[u8; 3]]) -> Option<Slots> {
        let m = self.machine();
        let mut to = Slots { colours: vec![], ids: vec![], base: vec![], ..self.clone() };
        for (k, c) in list.iter().enumerate() {
            let c = m.map_or(*c, |m| on(*c, m));
            // A machine has no colour next to it, and a new slot in a colour that is there has no use.
            if (m.is_some() || k >= self.colours.len()) && to.colours.contains(&c) {
                continue;
            }
            to.push(free(c, &to.colours), self.ids.get(k).copied(), self.base.get(k).copied());
        }
        (!to.colours.is_empty()).then_some(to)
    }
    /// Slot `k` in colour `c`; None when there is no such slot, or its machine has no second colour like `c`.
    pub fn with_colour(&self, k: usize, c: [u8; 3]) -> Option<Slots> {
        let m = self.machine();
        let c = m.map_or(c, |m| on(c, m));
        let mut to = self.clone();
        let mut others = to.colours.clone();
        if k >= others.len() {
            return None;
        }
        others.remove(k);
        if m.is_some() && others.contains(&c) {
            return None;
        }
        to.colours[k] = free(c, &others);
        Some(to)
    }
    /// With one more slot; None when a slot has that colour.
    pub fn added(&self, c: [u8; 3]) -> Option<Slots> {
        let c = self.machine().map_or(c, |m| on(c, m));
        let mut to = self.clone();
        (!to.colours.contains(&c)).then(|| {
            to.push(c, None, None);
            to
        })
    }
    /// Without slot `k`; None when it is the last one.
    pub fn without(&self, k: usize) -> Option<Slots> {
        let mut to = self.clone();
        (k < to.colours.len() && to.colours.len() > 1).then(|| {
            to.colours.remove(k);
            to.ids.remove(k);
            to.base.remove(k);
            to
        })
    }
    /// Slot `k` moved to place `to` of the list.
    pub fn moved(&self, k: usize, to: usize) -> Option<Slots> {
        let mut s = self.clone();
        (k < s.colours.len() && to < s.colours.len() && k != to).then(|| {
            let (c, id, base) = (s.colours.remove(k), s.ids.remove(k), s.base.remove(k));
            s.colours.insert(to, c);
            s.ids.insert(to, id);
            s.base.insert(to, base);
            s
        })
    }
    /// The place here of slot `k` of `other`. The number alone does not say it: a canvas numbers the slots it keeps
    /// beside a shared palette itself, and a node whose last change is undone gives the same number again. The colour
    /// the slot began with tells those apart.
    fn place_of(&self, other: &Slots, k: usize) -> Option<usize> {
        (0..self.ids.len()).find(|n| self.ids[*n] == other.ids[k] && self.base[*n] == other.base[k])
    }
    /// Whether every slot of these is in `other` too, so that no pixel loses its slot on the way there.
    pub fn all_in(&self, other: &Slots) -> bool {
        (0..self.ids.len()).all(|k| other.place_of(self, k).is_some())
    }

    /// How a picture in these slots changes when they become `to`: each pixel stays in its slot, and one whose slot is
    /// gone takes the nearest that is left.
    pub fn changes(&self, to: &Slots) -> Recolour {
        let new = |k: usize| match to.place_of(self, k) {
            Some(n) => Some(to.colours[n]),
            None => nearest_of(&to.colours, self.colours[k]).map(|n| to.colours[n]),
        };
        Recolour::of((0..self.colours.len()).filter_map(|k| Some((self.colours[k], new(k)?))))
    }
    /// The slots a canvas in these ones has once it follows `source`: the same as there, and after them those of its own
    /// that `source` no longer has and `used` says it still needs. A shared palette never takes paint away from a canvas,
    /// where nobody may be looking. None when it is that far already.
    pub fn following(&self, source: &Slots, used: impl FnOnce() -> HashSet<[u8; 3]>) -> Option<Slots> {
        let n = source.colours.len();
        let same = self.colours.len() >= n
            && self.colours[..n] == source.colours[..]
            && self.ids[..n] == source.ids[..]
            && self.base[..n] == source.base[..];
        if same || n == 0 {
            return None;
        }
        let mut to = Slots { from: self.from, machine: None, next: source.next.max(self.next), ..source.clone() };
        let used = used();
        for k in (0..self.colours.len()).filter(|k| source.place_of(self, *k).is_none() && used.contains(&self.colours[*k])) {
            to.push(free(self.colours[k], &to.colours), Some(self.ids[k]), Some(self.base[k]));
        }
        Some(to)
    }
    /// The slots of a canvas in these ones that takes the palette `source` instead, and how its picture changes: by
    /// place, the first slot becoming the first. Those `source` has no place for stay after its own when `used`.
    pub fn taking(&self, source: &Slots, used: &HashSet<[u8; 3]>) -> (Slots, Recolour) {
        let n = source.colours.len();
        let mut to = source.clone();
        let mut pairs: Vec<_> = self.colours.iter().copied().zip(source.colours.iter().copied()).collect();
        for k in (n..self.colours.len()).filter(|k| used.contains(&self.colours[*k])) {
            let c = free(self.colours[k], &to.colours);
            to.push(c, None, Some(self.base[k]));
            pairs.push((self.colours[k], c));
        }
        (to, Recolour::of(pairs.into_iter()))
    }

    /// Moves every pixel to its nearest colour.
    pub fn snap(&self, img: &mut Img) {
        self.snap_near(img, &[]);
    }
    /// `snap` for what a stroke in the colours `inks` left.
    pub fn snap_near(&self, img: &mut Img, inks: &[[u8; 3]]) {
        let known: HashSet<[u8; 3]> = self.colours.iter().copied().collect();
        let near = |c: [u8; 3]| {
            if known.contains(&c) {
                return c;
            }
            let Some(best) = nearest_of(&self.colours, c).map(|k| self.colours[k]) else { return c };
            let own = inks.iter().copied().filter(|i| known.contains(i)).min_by_key(|i| apart(*i, c));
            own.filter(|i| apart(*i, c) <= apart(best, c) + ROUNDING).unwrap_or(best)
        };
        map_colours(&mut img.d, near);
        if self.machine.is_some() {
            for p in img.d.chunks_exact_mut(4) {
                p[3] = if p[3] < SOLID { 0 } else { 255 };
            }
        }
    }
    /// A picture from outside in these slots. One in their colours is as it is; other colours go to the slot that began
    /// nearest to them, so they follow it when it changes.
    pub fn take_in(&self, img: &mut Img) {
        let known: HashSet<[u8; 3]> = self.colours.iter().copied().collect();
        map_colours(&mut img.d, |c| if known.contains(&c) { c } else { nearest_of(&self.base, c).map_or(c, |k| self.colours[k]) });
    }
    /// The picture in the slots that began nearest to its colours, in the colours they have now. Unlike `take_in` it does
    /// not know pixels that are in the slots' colours already: `img` was never in them.
    pub fn index(&self, img: &mut Img) {
        map_colours(&mut img.d, |c| nearest_of(&self.base, c).map_or(c, |k| self.colours[k]));
    }
    /// `c` as the canvas will hold it.
    pub fn nearest(&self, c: [u8; 4]) -> [u8; 4] {
        let mut one = Img { w: 1, h: 1, d: c.to_vec() };
        self.snap(&mut one);
        [one.d[0], one.d[1], one.d[2], one.d[3]]
    }
}

/// Which colours become which, all at once: two can change places.
pub struct Recolour(HashMap<[u8; 3], [u8; 3]>);

impl Recolour {
    fn of(pairs: impl Iterator<Item = ([u8; 3], [u8; 3])>) -> Recolour {
        Recolour(pairs.filter(|(from, to)| from != to).collect())
    }
    /// Nothing changes.
    pub fn is_none(&self) -> bool {
        self.0.is_empty()
    }
    pub fn one(&self, c: [u8; 3]) -> [u8; 3] {
        self.0.get(&c).copied().unwrap_or(c)
    }
    pub fn run(&self, px: &mut [u8]) {
        if !self.is_none() {
            map_colours(px, |c| self.one(c));
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/slots/tests.rs"]
mod tests;
