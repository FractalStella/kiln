use super::slots::{Recolour, Slots};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl Rect {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    pub fn union(&self, o: &Rect) -> Rect {
        let x0 = self.x.min(o.x);
        let y0 = self.y.min(o.y);
        let x1 = (self.x + self.w).max(o.x + o.w);
        let y1 = (self.y + self.h).max(o.y + o.h);
        Rect::new(x0, y0, x1 - x0, y1 - y0)
    }
    pub fn clip(&self, w: i32, h: i32) -> Rect {
        let x0 = self.x.max(0);
        let y0 = self.y.max(0);
        let x1 = (self.x + self.w).min(w);
        let y1 = (self.y + self.h).min(h);
        Rect::new(x0, y0, (x1 - x0).max(0), (y1 - y0).max(0))
    }
    /// The part of this inside `o` (empty when they do not meet).
    pub fn meet(&self, o: &Rect) -> Rect {
        let (x0, y0) = (self.x.max(o.x), self.y.max(o.y));
        let (x1, y1) = ((self.x + self.w).min(o.x + o.w), (self.y + self.h).min(o.y + o.h));
        Rect::new(x0, y0, (x1 - x0).max(0), (y1 - y0).max(0))
    }
    pub fn is_empty(&self) -> bool {
        self.w <= 0 || self.h <= 0
    }
}

struct Stroke {
    tiles: Vec<(i32, i32, Vec<u8>)>,
    /// Per tile: 0 when not saved yet, otherwise its place in `tiles` plus one (`before` looks tiles up).
    seen: Vec<u32>,
    /// Per tile a soft selection edge crosses, by its place in `tiles`: the pixels as the guard left them. One that
    /// still is as it was left holds its share of the paint already (`guard_tiles`).
    guarded: std::collections::HashMap<usize, Vec<u8>>,
}

pub struct PixBuf {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u8>,
    pub dirty: Option<Rect>,
    /// Where the pixels themselves changed since the GPU layer stack last copied them (`gpu_stack`, which clears
    /// it). `dirty` also grows for changes that only need the picture shown again (opacity, a layer switch).
    pub px_dirty: Option<Rect>,
    /// Where pixels changed since the selection guard last looked (`keep_inside_guard`, which clears it). Not
    /// `dirty`: a frame takes that between pen events, so paint laid on pen press would escape the guard.
    pub unguarded: Option<Rect>,
    pub resized: bool,
    pub version: u64,
    /// The version for the next picture that is only looked at (`peek`), from a range of its own: 0 until the first one.
    peek_version: u64,
    /// Drawn on, though no undo step says so: the step was dropped, or this is a copy of a buffer that was.
    pub drawn: bool,
    undo: Vec<Entry>,
    redo: Vec<Entry>,
    undo_bytes: usize,
    stroke: Option<Stroke>,
    pub guard: Option<super::lasso::Shape>,
    pub lock_alpha: bool,
    /// The slots of an indexed canvas (`Stack::lend_colours`): each stroke's end snaps what it changed to them.
    pub colours: Option<Arc<Slots>>,
    /// The colours the open stroke lays down on an indexed canvas.
    pub inks: Vec<[u8; 3]>,
}

impl PixBuf {

    /// Puts back what the stroke changed outside the selection guard (or, with the alpha locked, in the alpha),
    /// where the picture changed since it was last shown: called after every pen move, so going over every tile of
    /// a long stroke each time made it slower and slower.
    pub fn keep_inside_guard(&mut self) {
        if let Some(d) = self.unguarded.take() {
            self.guard_tiles(Some(d));
            // What the guard itself put back needs no second look.
            self.unguarded = None;
        }
    }
    fn guard_tiles(&mut self, near: Option<Rect>) {
        if self.guard.is_none() && !self.lock_alpha {
            return;
        }
        // Taken out rather than cloned: a lasso's mask is as big as the canvas.
        let guard = self.guard.take();
        let lock = self.lock_alpha;
        let Some(mut s) = self.stroke.take() else {
            self.guard = guard;
            return;
        };
        for (n, (tx, ty, old)) in s.tiles.iter().enumerate() {
            let r = self.tile_rect(*tx, *ty);
            if near.is_some_and(|n| r.x >= n.x + n.w || r.y >= n.y + n.h || r.x + r.w <= n.x || r.y + r.h <= n.y) {
                continue;
            }
            let mut changed = false;
            for y in r.y..r.y + r.h {
                for x in r.x..r.x + r.w {
                    let from = (((y - r.y) * r.w + (x - r.x)) * 4) as usize;
                    let to = ((y * self.w + x) * 4) as usize;
                    let cover = guard.as_ref().map_or(255, |g| g.cover(x, y));
                    let was = [old[from], old[from + 1], old[from + 2], old[from + 3]];
                    let now = [self.px[to], self.px[to + 1], self.px[to + 2], self.px[to + 3]];
                    if now == was {
                        continue;
                    }
                    let kept = match was[3] {
                        _ if cover == 0 => was,
                        _ if !lock => now,
                        0 => was,
                        a => [now[0], now[1], now[2], a],
                    };
                    let out = if cover == 0 || cover == 255 {
                        kept
                    } else {
                        // A soft edge lets through part of the change, once: the tile comes by again on every pen move.
                        let guarded = s.guarded.entry(n).or_insert_with(|| old.clone());
                        if guarded[from..from + 4] == now {
                            continue;
                        }
                        let part = crate::ui::gradient::mix(was, kept, cover as f32 / 255.0);
                        guarded[from..from + 4].copy_from_slice(&part);
                        part
                    };
                    if out != now {
                        self.px[to..to + 4].copy_from_slice(&out);
                        changed = true;
                    }
                }
            }
            if changed {
                self.mark(r);
            }
        }
        self.stroke = Some(s);
        self.guard = guard;
    }
}

impl crate::gfx::brush::live::Canvas for PixBuf {
    fn size(&self) -> (i32, i32) {
        (self.w, self.h)
    }
    fn get(&self, x: i32, y: i32) -> [u8; 4] {
        PixBuf::get(self, x, y)
    }
    fn open(&mut self, parts: &[crate::gfx::brush::live::Span]) -> &mut [[u8; 4]] {
        for (x0, y0, x1, y1) in parts {
            self.touch(Rect::new(*x0, *y0, x1 - x0 + 1, y1 - y0 + 1));
        }
        self.px.as_chunks_mut().0
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/picture/buf/tests.rs"]
mod tests;
