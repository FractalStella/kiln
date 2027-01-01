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

/// One picture of an animated canvas as it plays: a frame (a place in the layer list, None on a canvas without frames),
/// which copy of its wiggly layers, and how long it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub frame: Option<usize>,
    pub picture: u8,
    pub ms: u32,
}

impl Stack {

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
