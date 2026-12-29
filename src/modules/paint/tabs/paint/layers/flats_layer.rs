//! Flats layers: rough colour scribbles kept as strokes, and the flat colours `gfx::flats` makes of them from the line
//! art. The strokes are a setting like any other (undo, saving and copying go through `Meta`); the pixels follow them, a
//! moment later, from a worker (`scribbles.rs`).
use super::super::buf::PixBuf;
use super::{Layer, Meta, Remap, Stack};
use crate::gfx::flats::{BACKGROUND, Lines, NONE};
use crate::util::geom::{self, P};
use serde::{Deserialize, Serialize};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

/// A colour, or None for the background: nothing is filled there.
pub type Ink = Option<[u8; 3]>;

/// The most colours one flats layer tells apart; a further one counts as the nearest of these.
const MOST_COLOURS: usize = (NONE - BACKGROUND - 1) as usize;
/// How far apart a kept stroke's points may stray from the pen's, as a part of the stroke's width.
const STRAY: f32 = 0.05;
/// Points at least this close together, as a part of the stroke's width, so rubbing out cuts a stroke near the rubber.
const STEP: f32 = 0.25;
/// From this alpha on a pixel hides what is under it, and a layer with this share of such pixels is a drawing on paper
/// (a scan, a flattened sketch) and not lines on their own.
const SOLID: u8 = 250;
const PAPER: f32 = 0.99;
/// In `MODES`: flats over a drawing colour its paper and leave its lines.
const MULTIPLY: u8 = 1;

/// One scribble. Made whole and never changed, so `mark` always fits.
#[derive(Clone, Debug)]
pub struct Scribble {
    ink: Ink,
    width: f32,
    points: Vec<P>,
    mark: u64,
}

#[derive(Serialize, Deserialize)]
struct Saved {
    ink: Ink,
    width: f32,
    points: Vec<P>,
}

impl Scribble {
    pub fn new(ink: Ink, width: f32, points: Vec<P>) -> Scribble {
        let mut h = DefaultHasher::new();
        (ink, width.to_bits()).hash(&mut h);
        points.iter().for_each(|p| p.map(f32::to_bits).hash(&mut h));
        Scribble { ink, width, points, mark: h.finish() }
    }
    /// The scribble of a pen that went along `path`, with no more points than its shape needs.
    pub fn drawn(ink: Ink, width: f32, path: &[P]) -> Scribble {
        Scribble::new(ink, width, geom::simplify_line(path, width * STRAY))
    }
    pub fn ink(&self) -> Ink {
        self.ink
    }
    pub fn points(&self) -> &[P] {
        &self.points
    }
    /// What is left of it after a rubber `wide` pixels across went along `path`; None when it missed.
    fn rubbed(&self, path: &[P], wide: f32) -> Option<Vec<Scribble>> {
        let reach = (self.width + wide) * 0.5;
        let step = (self.width * STEP).max(1.0);
        let mut left: Vec<Vec<P>> = vec![vec![]];
        let mut missed = true;
        for p in spaced(&self.points, step) {
            if ends(path).any(|(a, b)| geom::segment_distance(p, a, b) < reach) {
                missed = false;
                left.push(vec![]);
            } else if let Some(run) = left.last_mut() {
                run.push(p);
            }
        }
        let left = left.iter().filter(|run| !run.is_empty());
        (!missed).then(|| left.map(|run| Scribble::drawn(self.ink, self.width, run)).collect())
    }
    /// Puts `number` in every pixel of `map` (`w` wide) the scribble covers.
    fn draw(&self, map: &mut [u8], w: usize, h: usize, number: u8) {
        let r = (self.width * 0.5).max(0.5);
        for (a, b) in ends(&self.points) {
            let from = |v: f32, max: usize| (v.floor().max(0.0) as usize).min(max);
            let (x0, x1) = (from(a[0].min(b[0]) - r, w), from(a[0].max(b[0]) + r + 1.0, w));
            let (y0, y1) = (from(a[1].min(b[1]) - r, h), from(a[1].max(b[1]) + r + 1.0, h));
            for y in y0..y1 {
                for x in x0..x1 {
                    if geom::segment_distance([x as f32 + 0.5, y as f32 + 0.5], a, b) <= r {
                        map[y * w + x] = number;
                    }
                }
            }
        }
    }
}

/// The pieces of a line, one of no length for a single point.
fn ends(line: &[P]) -> impl Iterator<Item = (P, P)> {
    let dot = (line.len() == 1).then(|| (line[0], line[0]));
    line.windows(2).map(|p| (p[0], p[1])).chain(dot)
}

/// `line` with points no further than `step` apart.
fn spaced(line: &[P], step: f32) -> Vec<P> {
    let mut out: Vec<P> = line.first().copied().into_iter().collect();
    for (a, b) in line.windows(2).map(|p| (p[0], p[1])) {
        let n = ((b[0] - a[0]).hypot(b[1] - a[1]) / step).ceil().max(1.0) as usize;
        out.extend((1..=n).map(|i| i as f32 / n as f32).map(|t| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]));
    }
    out
}

/// A flats layer's scribbles, oldest first. Made whole and never changed: a new scribble makes a new one, which shares the
/// others.
#[derive(Clone, Debug, Default)]
pub struct Flats {
    scribbles: Vec<Arc<Scribble>>,
    /// The lines are under this layer (a drawing on its own paper), not over it.
    pub below: bool,
}

/// By their marks: undo compares every layer each frame.
impl PartialEq for Flats {
    fn eq(&self, o: &Flats) -> bool {
        self.mark() == o.mark()
    }
}
/// So that `Arc` can tell the same one by its place.
impl Eq for Flats {}

impl Flats {
    pub fn new(scribbles: Vec<Scribble>, below: bool) -> Flats {
        Flats { scribbles: scribbles.into_iter().map(Arc::new).collect(), below }
    }
    pub fn scribbles(&self) -> impl Iterator<Item = &Scribble> {
        self.scribbles.iter().map(|s| &**s)
    }
    /// With one more scribble on top.
    pub fn with(&self, s: Scribble) -> Flats {
        let mut out = self.clone();
        out.scribbles.push(Arc::new(s));
        out
    }
    /// Without what a rubber `wide` pixels across touched on its way along `path`; None when it touched nothing.
    pub fn rubbed(&self, path: &[P], wide: f32) -> Option<Flats> {
        let mut any = false;
        let mut scribbles = vec![];
        for s in &self.scribbles {
            match s.rubbed(path, wide) {
                Some(left) => {
                    any = true;
                    scribbles.extend(left.into_iter().map(Arc::new));
                }
                None => scribbles.push(s.clone()),
            }
        }
        any.then_some(Flats { scribbles, below: self.below })
    }
    /// What `hash` and `==` go by.
    pub fn mark(&self) -> u64 {
        let mut h = DefaultHasher::new();
        self.below.hash(&mut h);
        self.scribbles.iter().for_each(|s| s.mark.hash(&mut h));
        h.finish()
    }
    fn each(&self, f: impl Fn(&Scribble) -> Scribble) -> Flats {
        Flats { scribbles: self.scribbles.iter().map(|s| Arc::new(f(s))).collect(), below: self.below }
    }
    /// The scribbles where a canvas-wide step puts the picture.
    pub fn moved(&self, place: &Remap) -> Flats {
        self.each(|s| Scribble::new(s.ink, s.width * place.size(), s.points.iter().map(|p| place.at((p[0], p[1])).into()).collect()))
    }
    /// The scribbles in the colours `f` makes of theirs.
    pub fn recoloured(&self, f: impl Fn([u8; 3]) -> [u8; 3]) -> Flats {
        self.each(|s| Scribble::new(s.ink.map(&f), s.width, s.points.clone()))
    }
    /// The colours, in the order they were first used: number `n` of the map of `gfx::flats` is the one at `n - 1`.
    fn colours(&self) -> Vec<[u8; 3]> {
        let mut out: Vec<[u8; 3]> = vec![];
        for c in self.scribbles.iter().filter_map(|s| s.ink) {
            if out.len() < MOST_COLOURS && !out.contains(&c) {
                out.push(c);
            }
        }
        out
    }
    /// The layer's pixels over `lines`, which are `w` by `h`.
    pub fn paint(&self, lines: &Lines, w: usize, h: usize) -> Vec<u8> {
        let colours = self.colours();
        let apart = |a: [u8; 3], b: [u8; 3]| (0..3).map(|k| u32::from(a[k].abs_diff(b[k])).pow(2)).sum::<u32>();
        let number = |c: [u8; 3]| (0..colours.len()).min_by_key(|n| apart(colours[*n], c)).map_or(BACKGROUND, |n| n as u8 + BACKGROUND + 1);
        let mut map = vec![NONE; w * h];
        for s in &self.scribbles {
            s.draw(&mut map, w, h, s.ink.map_or(BACKGROUND, number));
        }
        // It never says stop, so there is always an answer.
        let flat = lines.colour(&map, &|| false).unwrap_or_default();
        let mut px = vec![0u8; w * h * 4];
        for (p, n) in px.chunks_exact_mut(4).zip(flat) {
            if let Some(c) = usize::from(n).checked_sub(usize::from(BACKGROUND) + 1).and_then(|n| colours.get(n)) {
                p.copy_from_slice(&[c[0], c[1], c[2], u8::MAX]);
            }
        }
        px
    }
    pub fn json(&self) -> serde_json::Value {
        // A tenth of a pixel is finer than any scribble, and a third of the text.
        let short = |v: f32| (v * 10.0).round() / 10.0;
        let saved = |s: &Scribble| Saved { ink: s.ink, width: s.width, points: s.points.iter().map(|p| p.map(short)).collect() };
        serde_json::json!({ "below": self.below, "scribbles": self.scribbles().map(saved).collect::<Vec<_>>() })
    }
    pub fn from_json(v: &serde_json::Value) -> Option<Arc<Flats>> {
        let saved: Vec<Saved> = serde_json::from_value(v["scribbles"].clone()).ok()?;
        let back = |s: Saved| Scribble::new(s.ink, s.width, s.points);
        Some(Arc::new(Flats::new(saved.into_iter().map(back).collect(), v["below"].as_bool().unwrap_or(false))))
    }
}

/// The line art of a flats layer: the layers it is made of, and a number that changes when they do.
pub struct LineArt {
    at: Vec<usize>,
    pub mark: u64,
}

impl Layer {
    /// Its pixels are the ones its scribbles make.
    pub fn flats_fit(&mut self) {
        self.flats_made = self.flats.clone();
    }
    /// Its pixels are to be made again, though its scribbles stay.
    pub fn flats_stale(&mut self) {
        self.flats_made = None;
    }
    /// Changes its scribbles along with its pixels, so what showed them still does.
    pub(super) fn follow_flats(&mut self, f: impl Fn(&Flats) -> Flats) {
        let due = self.flats_due().is_some();
        self.flats = self.flats.as_ref().map(|now| Arc::new(f(now)));
        if !due {
            self.flats_fit();
        }
    }
    /// The scribbles whose colours its pixels do not show yet.
    pub fn flats_due(&self) -> Option<&Arc<Flats>> {
        self.flats.as_ref().filter(|f| self.flats_made.as_ref() != Some(*f))
    }
}

impl Stack {
    /// The flats layer that scribbles go to: the current layer, or else the topmost one that shows beside it (in the same
    /// folder, so every frame of an animation has its own).
    pub fn flats_target(&self) -> Option<usize> {
        let here = &self.list[self.active];
        if here.flats.is_some() {
            return Some(self.active);
        }
        (0..self.list.len()).rev().find(|k| {
            let l = &self.list[*k];
            l.flats.is_some() && l.shown && l.parent == here.parent
        })
    }
    /// Whether layer `k` covers what is under it all over: a drawing on its own paper.
    fn is_paper(&self, k: usize, live: &PixBuf) -> bool {
        let px = &self.pixels(k, live).px;
        self.list[k].has_pixels() && px.iter().skip(3).step_by(4).filter(|a| **a >= SOLID).count() as f32 >= px.len() as f32 / 4.0 * PAPER
    }
    /// The layers with something to see that layer `k` could have its lines from; a guide only as the reference layer.
    fn line_layers(&self, k: usize, below: bool) -> Vec<usize> {
        let range = if below { 0..k } else { k + 1..self.list.len() };
        range
            .filter(|&j| {
                self.list[j].shown
                    && self.list[j].has_pixels()
                    && self.list[j].flats.is_none()
                    && !self.list[j].guide
                    && !self.hidden_by_folder(j)
            })
            .collect()
    }
    /// The reference layer, which holds the lines when there is one.
    fn line_reference(&self) -> Option<usize> {
        self.reference().filter(|k| self.list[*k].has_pixels() && self.list[*k].flats.is_none())
    }
    /// The lines of the flats layer `k`: the reference layer, else every shown layer over it (or under it, `Flats::below`).
    /// None when there are none.
    pub fn line_art(&self, k: usize, live: &PixBuf) -> Option<LineArt> {
        let below = self.list[k].flats.as_ref()?.below;
        let at = match self.line_reference() {
            Some(r) => vec![r],
            None => self.line_layers(k, below),
        };
        let mut h = DefaultHasher::new();
        (live.w, live.h, self.line_reference()).hash(&mut h);
        at.iter().for_each(|j| self.hash_layer(*j, live, &mut h));
        (!at.is_empty()).then(|| LineArt { at, mark: h.finish() })
    }
    /// The picture of `art`, RGBA.
    pub fn line_picture(&self, art: &LineArt, live: &PixBuf) -> Vec<u8> {
        match (self.line_reference(), &art.at[..]) {
            // As Fill reads it: its pixels alone, shown or not.
            (Some(k), _) => self.pixels(k, live).px.clone(),
            (None, at) => self.picture_of(live, at),
        }
    }
    /// Whether layer `k` shows anything that could be lines.
    fn is_drawn(&self, k: usize, live: &PixBuf) -> bool {
        let l = &self.list[k];
        l.shown
            && l.has_pixels()
            && l.flats.is_none()
            && !l.guide
            && !self.hidden_by_folder(k)
            && self.pixels(k, live).drawn_area().is_some()
    }
    /// The layer a new flats layer takes its lines from: the reference layer, else the nearest one with something drawn,
    /// from the current layer down and then up.
    fn lines_near(&self, live: &PixBuf) -> Option<usize> {
        let drawn = |k: &usize| self.is_drawn(*k, live);
        self.line_reference().or_else(|| (0..=self.active).rev().find(drawn)).or_else(|| (self.active + 1..self.list.len()).find(drawn))
    }
    /// A new flats layer with the scribble `s`, made current. It goes under the lines; where they are drawn on their own
    /// paper it goes over them and multiplies, or it would not be seen. False when nothing is drawn to take lines from.
    pub fn add_flats(&mut self, live: &mut PixBuf, s: Scribble) -> bool {
        self.edit_mask(live, false);
        let Some(lines) = self.lines_near(live) else { return false };
        let paper = self.is_paper(lines, live);
        // Paper with drawings over it is a background: the lines are those drawings.
        let background = paper && self.line_reference().is_none() && (lines + 1..self.list.len()).any(|k| self.is_drawn(k, live));
        self.switch(live, lines);
        if paper {
            self.add(live, None, None);
        } else {
            self.add_below(live);
        }
        let name = self.free_name_like("Flats");
        let below = paper && !background;
        let l = &mut self.list[self.active];
        l.name = name;
        l.mode = if below { MULTIPLY } else { l.mode };
        l.flats = Some(Arc::new(Flats::new(vec![s], below)));
        true
    }
    /// Gives layer `k` other scribbles. Undo finds the change itself (`track`).
    pub fn set_flats(&mut self, k: usize, flats: Flats) {
        self.list[k].flats = Some(Arc::new(flats));
    }
    /// Puts in the pixels `px` that `flats` make, on layer `uid`. Nothing happens when the layer is gone, is no flats layer
    /// any more or has another size.
    pub fn show_flats(&mut self, live: &mut PixBuf, uid: u32, flats: Arc<Flats>, px: Vec<u8>) {
        let Some(k) = self.index_of(uid).filter(|k| self.list[*k].flats.is_some()) else { return };
        if px.len() != self.pixels(k, live).px.len() {
            return;
        }
        if k == self.active && !self.mask_edit {
            live.replace_quiet(px);
        } else if let Some(b) = self.list[k].buf.as_mut() {
            b.replace_quiet(px);
            live.dirty = Some(live.full());
        }
        self.list[k].flats_made = Some(flats);
    }
    /// Turns the current flats layer into ordinary layers, one for each colour it shows, in its place and with its settings.
    pub fn split_flats(&mut self, live: &mut PixBuf) {
        self.edit_mask(live, false);
        let from = self.active;
        let Some(flats) = self.list[from].flats.clone() else { return };
        let (uid, settings) = (self.list[from].uid, Meta::of(&self.list[from]));
        let px = live.px.clone();
        for (n, c) in flats.colours().into_iter().enumerate() {
            let only: Vec<u8> =
                px.chunks_exact(4).flat_map(|p| if p[3] != 0 && p[..3] == c { [p[0], p[1], p[2], p[3]] } else { [0; 4] }).collect();
            if only.iter().all(|v| *v == 0) {
                continue;
            }
            self.add(live, Some(only), Some(format!("{} {}", settings.name, n + 1)));
            let mask = self.mask_copy(from, live);
            let l = &mut self.list[self.active];
            let (name, parent) = (l.name.clone(), l.parent);
            settings.put(l);
            (l.name, l.parent, l.reference, l.flats) = (name, parent, false, None);
            l.copy_mask(mask);
        }
        // Everything was empty: the layer stays.
        if self.active == from {
            return;
        }
        if let Some(k) = self.index_of(uid) {
            self.switch(live, k);
            self.remove(live);
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/layers/flats_layer/tests.rs"]
mod tests;
