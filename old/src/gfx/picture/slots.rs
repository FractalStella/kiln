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

impl Slots {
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

    /// The same slots, taken from the dot `from` of the board or from nothing. No machine makes them.
    pub fn taken_from(self, from: Option<(End, Dot)>) -> Slots {
        Slots { from, machine: None, ..self }
    }

    /// The place here of slot `k` of `other`. The number alone does not say it: a canvas numbers the slots it keeps
    /// beside a shared palette itself, and a node whose last change is undone gives the same number again. The colour
    /// the slot began with tells those apart.
    fn place_of(&self, other: &Slots, k: usize) -> Option<usize> {
        (0..self.ids.len()).find(|n| self.ids[*n] == other.ids[k] && self.base[*n] == other.base[k])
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

    /// The picture in the slots that began nearest to its colours, in the colours they have now. Unlike `take_in` it does
    /// not know pixels that are in the slots' colours already: `img` was never in them.
    pub fn index(&self, img: &mut Img) {
        map_colours(&mut img.d, |c| nearest_of(&self.base, c).map_or(c, |k| self.colours[k]));
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/picture/slots/tests.rs"]
mod tests;
