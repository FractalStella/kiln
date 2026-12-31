//! Line boil (QA-0295): a layer whose picture keeps shaking after it is painted, as if every line were drawn again a few
//! times. The pixels stay as painted, so every tool, undo and still picture works on them; `PICTURES` bent copies are
//! shown one after another. A copy is bent by a grid of points, each pushed its own way: the GPU stack moves the grid's
//! corners (`Bend::positions`), and files bend the pixels the same way here.
use super::super::buf::PixBuf;
use super::super::lasso::{put, sample};
use super::super::warp::Field;
use super::{Layer, Stack};
use crate::gfx::brush::settings::{WIGGLE_MAX, WIGGLE_SIZE, WIGGLE_SIZES};
use crate::gfx::brush::tips::fbm;
use crate::gfx::sprite_sheet::Frames;
use rayon::prelude::*;

/// How many bent copies follow each other: two only jump back and forth, more hardly look different.
pub const PICTURES: u8 = 3;
/// How long each one shows, in milliseconds: about 12 a second, like hand-drawn animation. A GIF counts in steps of 10.
pub const PICTURE_MS: u32 = 80;
/// Points of the grid along one wave: enough for it to look round.
const POINTS: f32 = 3.0;
/// The most cells of the grid along the longer side of the canvas, so a big one stays quick to draw.
const MAX_CELLS: f32 = 128.0;
/// The farthest a point moves, as a part of the wave: any more and the picture would fold over itself.
const FOLD: f32 = 1.0 / 3.0;

/// How a layer shakes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Wiggle {
    pub on: bool,
    /// How far the lines move, in pixels.
    pub amount: u32,
    /// How long one wave along a line is, in pixels: short shivers, long sways.
    pub size: u32,
}
impl Default for Wiggle {
    fn default() -> Self {
        Wiggle { on: false, amount: 3, size: WIGGLE_SIZE }
    }
}

impl Wiggle {
    /// How far past the layer's paint the shaking reaches, in pixels.
    pub fn reach(&self) -> i32 {
        if self.on { self.amount as i32 + 1 } else { 0 }
    }
    /// Copy number `picture` of a `w` by `h` canvas.
    pub fn bend(&self, w: i32, h: i32, picture: u8) -> Bend {
        let (wf, hf) = (w.max(1) as f32, h.max(1) as f32);
        let wave = self.size.max(1) as f32;
        let cell = (wave / POINTS).max(wf.max(hf) / MAX_CELLS);
        let (cols, rows) = ((wf / cell).ceil() as usize, (hf / cell).ceil() as usize);
        let far = (self.amount as f32).min(wave * FOLD);
        let seed = u32::from(picture) * 2;
        let mut moves = Field::new(cols as i32 + 1, rows as i32 + 1);
        for j in 0..=rows {
            for i in 0..=cols {
                let (x, y) = (i as f32 / cols as f32 * wf / wave, j as f32 / rows as f32 * hf / wave);
                // The canvas's edges stay where they are, or a filled layer would pull away from them.
                let dx = if i == 0 || i == cols { 0.0 } else { wave_at(x, y, seed) * far };
                let dy = if j == 0 || j == rows { 0.0 } else { wave_at(x, y, seed + 1) * far };
                moves.set(j * (cols + 1) + i, [dx, dy]);
            }
        }
        Bend { size: (wf, hf), moves }
    }
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({ "on": self.on, "amount": self.amount, "size": self.size })
    }
    /// Reads `json`'s output; anything missing is as in a new layer.
    pub fn from_json(v: &serde_json::Value) -> Wiggle {
        let unset = Wiggle::default();
        let number = |key: &str, or: u32, most: u32| v[key].as_u64().map_or(or, |n| n.min(u64::from(most)) as u32);
        Wiggle {
            on: v["on"].as_bool().unwrap_or(false),
            amount: number("amount", unset.amount, WIGGLE_MAX),
            size: number("size", unset.size, *WIGGLE_SIZES.end()).max(*WIGGLE_SIZES.start()),
        }
    }
}

/// A smooth random value from -1 to 1 at (x, y), one wave per unit.
fn wave_at(x: f32, y: f32, seed: u32) -> f32 {
    fbm(x, y, i32::MAX, seed, 1) * 2.0 - 1.0
}

/// One bent copy: how far each point of a grid over the canvas moves.
pub struct Bend {
    size: (f32, f32),
    moves: Field,
}
impl Bend {
    /// The grid's cells across and down.
    pub fn cells(&self) -> (u32, u32) {
        (self.moves.w as u32 - 1, self.moves.h as u32 - 1)
    }
    /// Where the grid's points go, row by row, in canvas pixels.
    pub fn positions(&self) -> Vec<[f32; 2]> {
        let (cols, rows) = self.cells();
        let across = cols as usize + 1;
        let point = |n: usize| {
            let m = self.moves.get(n);
            [(n % across) as f32 / cols as f32 * self.size.0 + m[0], (n / across) as f32 / rows as f32 * self.size.1 + m[1]]
        };
        (0..across * (rows as usize + 1)).map(point).collect()
    }
    /// How far the picture moves at (x, y).
    fn at(&self, x: f32, y: f32) -> [f32; 2] {
        let (cols, rows) = self.cells();
        // The field's own points are at pixel centres.
        self.moves.sample((x / self.size.0 * cols as f32 + 0.5, y / self.size.1 * rows as f32 + 0.5))
    }
    /// `from` bent; not `smooth` takes whole pixels, so no colour is mixed (an indexed canvas).
    fn picture(&self, from: &PixBuf, smooth: bool) -> PixBuf {
        let image = from.crop(from.full());
        let mut out = vec![0u8; from.px.len()];
        out.par_chunks_mut((from.w as usize * 4).max(1)).enumerate().for_each(|(y, row)| {
            for x in 0..from.w as usize {
                let to = (x as f32 + 0.5, y as f32 + 0.5);
                // What lands here started about as far back as this place moves; asking again there finds it.
                let near = self.at(to.0, to.1);
                let back = self.at(to.0 - near[0], to.1 - near[1]);
                put(row, x * 4, sample(&image, to.0 - back[0], to.1 - back[1], smooth));
            }
        });
        PixBuf::new(from.w, from.h, out)
    }
}

/// One picture of an animated canvas as it plays: a frame (a place in the layer list, None on a canvas without frames),
/// which copy of its wiggly layers, and how long it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub frame: Option<usize>,
    pub picture: u8,
    pub ms: u32,
}

impl Layer {
    /// The layer can shake: it has a picture of its own.
    pub fn may_wiggle(&self) -> bool {
        !self.folder && self.correction.is_none() && self.rulers.is_none()
    }
}

impl Stack {
    /// How each layer shakes, whichever frame shows; None for one that is still or hidden. A clipped layer moves with the layer it is clipped to, whatever its own setting, so
    /// it never leaves it.
    pub(super) fn wiggles(&self) -> Vec<Option<Wiggle>> {
        // Of each folder, how the last layer that others can be clipped to shakes.
        let mut base = std::collections::HashMap::new();
        let own = |l: &Layer| Some(l.effects.wiggle).filter(|w| w.on && l.shown && l.may_wiggle());
        if !self.list.iter().any(|l| own(l).is_some()) {
            return vec![None; self.list.len()];
        }
        let mut out = Vec::with_capacity(self.list.len());
        for (k, l) in self.list.iter().enumerate() {
            if !l.clipped {
                base.insert(l.parent, own(l));
            }
            let moved = base.get(&l.parent).copied().flatten();
            out.push(moved.filter(|_| l.shown && !l.folder && !self.in_hidden_folder(k)));
        }
        out
    }
    /// A layer that shows shakes.
    pub fn moves(&self) -> bool {
        self.wiggles().iter().any(Option::is_some)
    }
    /// How far the canvas changes past what changed on a layer because layers shake, in pixels.
    pub fn wiggle_reach(&self) -> i32 {
        self.wiggles().iter().flatten().map(Wiggle::reach).max().unwrap_or(0)
    }
    /// The layers with copy `picture` of every wiggly one as its pixels.
    fn bent(&self, live: &PixBuf, picture: u8) -> (Stack, PixBuf) {
        let wiggles = self.wiggles();
        let (mut s, mut b) = self.copy(live);
        let smooth = s.colours.is_none();
        for (k, wiggle) in wiggles.into_iter().enumerate() {
            s.list[k].effects.wiggle.on = false;
            let Some(wiggle) = wiggle else { continue };
            let bend = wiggle.bend(b.w, b.h, picture);
            let bent = |from: &PixBuf| bend.picture(from, smooth);
            if k == s.active {
                b = bent(&b);
            }
            let l = &mut s.list[k];
            l.buf = l.buf.as_ref().map(&bent);
            l.masks = l.masks.iter().map(|(id, m)| (*id, bent(m))).collect();
        }
        (s, b)
    }

    /// The pictures the canvas plays, in order; none when it is still. A frame that shows long is split, so its wiggly
    /// layers go on shaking.
    pub fn playing(&self) -> Vec<Shown> {
        let frames: Vec<(Option<usize>, u32)> = match self.frames() {
            f if f.len() > 1 => f.into_iter().map(Some).zip(self.frame_times()).collect(),
            _ if self.moves() => vec![(None, u32::from(PICTURES) * PICTURE_MS)],
            _ => return vec![],
        };
        if !self.moves() {
            return frames.into_iter().map(|(frame, ms)| Shown { frame, picture: 0, ms }).collect();
        }
        let parts = |ms: u32| (ms / PICTURE_MS).max(1);
        // A loop whose length the copies do not divide into would show each frame with the same copies every time.
        let once: u32 = frames.iter().map(|(_, ms)| parts(*ms)).sum();
        let loops = if once % u32::from(PICTURES) == 0 { 1 } else { PICTURES };
        let mut out = vec![];
        for _ in 0..loops {
            for (frame, ms) in &frames {
                let n = parts(*ms);
                for part in 0..n {
                    let picture = (out.len() % usize::from(PICTURES)) as u8;
                    // The last part takes what does not divide.
                    let ms = if part + 1 == n { ms - ms / n * (n - 1) } else { ms / n };
                    out.push(Shown { frame: *frame, picture, ms });
                }
            }
        }
        out
    }
    /// The canvas as `shown` has it.
    pub fn shown_flat(&self, live: &PixBuf, shown: &Shown) -> Vec<u8> {
        let flat = |s: &Stack, b: &PixBuf| shown.frame.or(s.frame_at()).map_or_else(|| s.flat(b), |k| s.frame_flat(b, k, false));
        if !self.moves() {
            return flat(self, live);
        }
        let (s, b) = self.bent(live, shown.picture);
        flat(&s, &b)
    }
    /// Changes when the picture `shown_flat` makes does.
    pub fn shown_key(&self, live: &PixBuf, shown: &Shown) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        match shown.frame.or(self.frame_at()) {
            Some(k) => self.frame_key(live, k, false).hash(&mut h),
            None => self.revision(live, &mut h),
        }
        (self.moves(), shown.picture).hash(&mut h);
        h.finish()
    }
    /// Every picture the canvas plays and its time, for files. None when it is still.
    pub fn animation(&self, live: &PixBuf) -> Option<Frames> {
        let playing = self.playing();
        (!playing.is_empty()).then(|| Frames {
            w: live.w as u32,
            h: live.h as u32,
            pictures: playing.iter().map(|s| self.shown_flat(live, s)).collect(),
            ms: playing.iter().map(|s| s.ms).collect(),
        })
    }

    /// Makes the layer a wiggly brush paints on current: this one or the one right over it when it shakes like that, this
    /// one too while it is still empty, else a new layer over it and the layers clipped with it. True when a layer became wiggly.
    pub fn wiggle_layer(&mut self, live: &mut PixBuf, wiggle: Wiggle) -> bool {
        let same = |l: &Layer| l.effects.wiggle == wiggle && l.may_wiggle() && l.shown && !l.clipped && !l.lock_pixels;
        let here = &self.list[self.active];
        if same(here) {
            return false;
        }
        let empty = here.may_wiggle() && here.nothing_set() && live.px.iter().all(|v| *v == 0);
        // A new layer between a layer and those clipped to it would become what they are clipped to.
        let mut over = (self.active + 1..self.list.len()).filter(|k| self.list[*k].parent == here.parent).peekable();
        let mut top = self.active;
        while let Some(k) = over.next_if(|k| self.list[*k].clipped) {
            top = k;
        }
        let over = over.next();
        if let Some(k) = over.filter(|k| same(&self.list[*k])) {
            self.switch(live, k);
            return false;
        }
        self.track(true);
        if !empty {
            self.switch(live, top);
            let name = self.free_numbered("Wiggle");
            self.add(live, None, Some(name));
        }
        self.list[self.active].effects.wiggle = wiggle;
        self.track(true);
        live.dirty = Some(live.full());
        true
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/picture/layers/wiggle/tests.rs"]
mod tests;
