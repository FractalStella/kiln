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
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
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

pub const TILE: i32 = 64;
/// Where the next new buffer's `version` range starts (`PixBuf::new`).
static FIRST_VERSION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
const UNDO_BUDGET: usize = 768 << 20;
/// The undo memory of one canvas, every layer and mask together (`Stack::fit_undo`): a per-buffer budget alone let
/// each of many layers on a big canvas keep `UNDO_BUDGET` (B3).
pub const CANVAS_UNDO_BUDGET: usize = UNDO_BUDGET;

/// Drops the oldest undo steps of the buffers holding the most undo memory until together they fit `budget`. Each
/// buffer keeps its newest step.
pub fn fit_undo(bufs: &mut [&mut PixBuf], budget: usize) {
    let mut total: usize = bufs.iter().map(|b| b.undo_bytes).sum();
    while total > budget {
        let Some(b) = bufs.iter_mut().filter(|b| b.undo.len() > 1).max_by_key(|b| b.undo_bytes) else { return };
        let e = b.undo.remove(0);
        b.drawn = true;
        b.undo_bytes -= e.bytes();
        total -= e.bytes();
    }
}

/// An undo step of a buffer: the pixels it puts back, and the slots they are in on an indexed canvas. A palette changes
/// without a step of its own where a canvas follows a node, so older steps are put into the slots of now as they come back.
pub struct Entry {
    what: Kept,
    colours: Option<Arc<Slots>>,
}

enum Kept {
    Tiles(Vec<(i32, i32, Vec<u8>)>),
    Full { w: i32, h: i32, px: Vec<u8> },
}
impl Entry {
    fn bytes(&self) -> usize {
        match &self.what {
            Kept::Tiles(t) => t.iter().map(|x| x.2.len()).sum(),
            Kept::Full { px, .. } => px.len(),
        }
    }
    /// Puts its pixels into the slots `to`.
    fn carry(&mut self, to: &Option<Arc<Slots>>) {
        if self.colours == *to {
            return;
        }
        let was = std::mem::replace(&mut self.colours, to.clone());
        // Before the canvas was indexed, or after, a step has colours of its own.
        let Some(by) = was.zip(to.as_ref()).map(|(was, to)| was.changes(to)) else { return };
        match &mut self.what {
            Kept::Tiles(t) => t.iter_mut().for_each(|t| by.run(&mut t.2)),
            Kept::Full { px, .. } => by.run(px),
        }
    }
}

/// The version a buffer had before `PixBuf::peek`.
pub struct Peeked(u64);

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
    pub fn new(w: i32, h: i32, px: Vec<u8>) -> Self {
        Self {
            w,
            h,
            px,
            dirty: Some(Rect::new(0, 0, w, h)),
            px_dirty: Some(Rect::new(0, 0, w, h)),
            unguarded: None,
            resized: true,
            // Each buffer counts from its own range, so a version (with the pixel storage) names one picture of one
            // buffer: Paint keeps saved PNGs by it (B9). 2^32 buffers of 2^32 versions each: a 40-bit shift wrapped
            // after 16 million buffers, which a long session with many undo steps can make.
            version: FIRST_VERSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed) << 32,
            peek_version: 0,
            drawn: false,
            undo: vec![],
            redo: vec![],
            undo_bytes: 0,
            stroke: None,
            guard: None,
            lock_alpha: false,
            colours: None,
            inks: vec![],
        }
    }
    pub fn full(&self) -> Rect {
        Rect::new(0, 0, self.w, self.h)
    }
    /// The smallest area holding every pixel that is not fully transparent, or None on an empty layer.
    pub fn drawn_area(&self) -> Option<Rect> {
        let (mut x0, mut y0, mut x1, mut y1) = (self.w, self.h, -1, -1);
        for (i, px) in self.px.chunks_exact(4).enumerate() {
            if px[3] != 0 {
                let (x, y) = (i as i32 % self.w, i as i32 / self.w);
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
        (x1 >= 0).then(|| Rect::new(x0, y0, x1 - x0 + 1, y1 - y0 + 1))
    }
    fn tiles_w(&self) -> i32 {
        (self.w + TILE - 1) / TILE
    }
    fn tiles_h(&self) -> i32 {
        (self.h + TILE - 1) / TILE
    }
    fn tile_rect(&self, tx: i32, ty: i32) -> Rect {
        Rect::new(tx * TILE, ty * TILE, TILE.min(self.w - tx * TILE), TILE.min(self.h - ty * TILE))
    }
    pub fn mark(&mut self, r: Rect) {
        let r = r.clip(self.w, self.h);
        if r.is_empty() {
            return;
        }
        self.dirty = Some(self.dirty.map_or(r, |d| d.union(&r)));
        self.px_dirty = Some(self.px_dirty.map_or(r, |d| d.union(&r)));
        self.unguarded = Some(self.unguarded.map_or(r, |d| d.union(&r)));
        self.version += 1;
    }
    #[inline]
    pub fn get(&self, x: i32, y: i32) -> [u8; 4] {
        let i = ((y * self.w + x) * 4) as usize;
        [self.px[i], self.px[i + 1], self.px[i + 2], self.px[i + 3]]
    }
    /// The pixel at (x, y) as it was when the open stroke began, read back from the stroke's saved tiles: the Clone
    /// stamp copies from it without a snapshot of the whole canvas (B4). Transparent outside the canvas.
    pub fn before(&self, x: i32, y: i32) -> [u8; 4] {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return [0; 4];
        }
        if let Some(s) = &self.stroke {
            let at = s.seen[((y / TILE) * self.tiles_w() + x / TILE) as usize];
            if at > 0 {
                let (tx, ty, d) = &s.tiles[at as usize - 1];
                let r = self.tile_rect(*tx, *ty);
                let i = (((y - r.y) * r.w + x - r.x) * 4) as usize;
                return [d[i], d[i + 1], d[i + 2], d[i + 3]];
            }
        }
        self.get(x, y)
    }

    pub fn begin(&mut self) {
        if self.stroke.is_none() {
            let seen = vec![0; (self.tiles_w() * self.tiles_h()) as usize];
            self.stroke = Some(Stroke { tiles: vec![], seen, guarded: Default::default() });
        }
    }
    fn read_region(&self, r: Rect) -> Vec<u8> {
        let mut o = Vec::with_capacity((r.w * r.h * 4) as usize);
        for y in r.y..r.y + r.h {
            let i = ((y * self.w + r.x) * 4) as usize;
            o.extend_from_slice(&self.px[i..i + (r.w * 4) as usize]);
        }
        o
    }
    fn write_region(&mut self, r: Rect, d: &[u8]) {
        for (j, y) in (r.y..r.y + r.h).enumerate() {
            let i = ((y * self.w + r.x) * 4) as usize;
            let n = (r.w * 4) as usize;
            self.px[i..i + n].copy_from_slice(&d[j * n..(j + 1) * n]);
        }
    }
    fn save_tile(&mut self, tx: i32, ty: i32) {
        let idx = (ty * self.tiles_w() + tx) as usize;
        if self.stroke.is_none() {
            self.begin();
        }
        if self.stroke.as_ref().unwrap().seen[idx] > 0 {
            return;
        }
        let data = self.read_region(self.tile_rect(tx, ty));
        let s = self.stroke.as_mut().unwrap();
        s.seen[idx] = s.tiles.len() as u32 + 1;
        s.tiles.push((tx, ty, data));
    }
    pub fn touch(&mut self, r: Rect) {
        for t in self.tiles_in(r) {
            self.save_tile(t.x / TILE, t.y / TILE);
        }
        self.mark(r);
    }
    /// The undo tiles that hold a part of `r`, whole.
    pub fn tiles_in(&self, r: Rect) -> Vec<Rect> {
        let r = r.clip(self.w, self.h);
        if r.is_empty() {
            return vec![];
        }
        let across = r.x / TILE..=(r.x + r.w - 1) / TILE;
        (r.y / TILE..=(r.y + r.h - 1) / TILE)
            .flat_map(|ty| across.clone().map(move |tx| (tx, ty)))
            .map(|(tx, ty)| self.tile_rect(tx, ty))
            .collect()
    }
    /// Whether the open stroke, if there is one, has changed nothing yet.
    pub fn untouched(&self) -> bool {
        self.stroke.as_ref().is_none_or(|s| s.tiles.is_empty())
    }
    #[inline]
    pub fn put(&mut self, x: i32, y: i32, c: [u8; 4]) {
        self.save_tile(x / TILE, y / TILE);
        let i = ((y * self.w + x) * 4) as usize;
        self.px[i..i + 4].copy_from_slice(&c);
        let d = self.dirty.get_or_insert(Rect::new(x, y, 1, 1));
        let (x1, y1) = (d.x + d.w, d.y + d.h);
        d.x = d.x.min(x);
        d.y = d.y.min(y);
        d.w = x1.max(x + 1) - d.x;
        d.h = y1.max(y + 1) - d.y;
        let one = Rect::new(x, y, 1, 1);
        self.px_dirty = Some(self.px_dirty.map_or(one, |d| d.union(&one)));
        self.unguarded = Some(self.unguarded.map_or(one, |d| d.union(&one)));
        self.version += 1;
    }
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
    /// The picture `px` in the canvas's slots, or as it is on a canvas that is not indexed.
    fn in_colours(&self, w: i32, h: i32, px: Vec<u8>) -> Vec<u8> {
        let mut img = super::ops::Img { w, h, d: px };
        if let Some(c) = &self.colours {
            c.snap_near(&mut img, &self.inks);
        }
        img.d
    }
    /// Changes the colours of the whole picture in place, with no undo step.
    pub fn recolour(&mut self, by: &Recolour) {
        if by.is_none() {
            return;
        }
        by.run(&mut self.px);
        self.dirty = Some(self.full());
        self.px_dirty = Some(self.full());
        self.version += 1;
    }
    /// Snaps the tiles the open stroke changed to the slots. The rest of each tile already is in them.
    fn snap_tiles(&mut self) {
        let (Some(_), Some(s)) = (&self.colours, &self.stroke) else { return };
        let tiles: Vec<Rect> = s.tiles.iter().map(|(tx, ty, _)| self.tile_rect(*tx, *ty)).collect();
        for r in tiles {
            let was = self.read_region(r);
            let new = self.in_colours(r.w, r.h, was.clone());
            if new != was {
                self.write_region(r, &new);
                self.mark(r);
            }
        }
    }
    pub fn end(&mut self) -> bool {
        self.guard_tiles(None);
        self.snap_tiles();
        self.inks.clear();
        let Some(s) = self.stroke.take() else { return false };
        if s.tiles.is_empty() {
            return false;
        }
        self.redo.clear();
        let e = Entry { what: Kept::Tiles(s.tiles), colours: self.colours.clone() };
        self.undo_bytes += e.bytes();
        self.undo.push(e);
        self.trim();
        true
    }
    fn trim(&mut self) {
        while self.undo.len() > 1 && (self.undo_bytes > UNDO_BUDGET || self.undo.len() > 100) {
            let e = self.undo.remove(0);
            self.drawn = true;
            self.undo_bytes -= e.bytes();
        }
    }
    pub fn revert(&mut self) {
        let Some(mut s) = self.stroke.take() else { return };
        s.guarded.clear();
        for (tx, ty, d) in &s.tiles {
            let r = self.tile_rect(*tx, *ty);
            self.write_region(r, d);
            self.mark(r);
        }
        self.stroke = Some(s);
    }
    /// `revert` for some `tiles` only (from `tiles_in`).
    pub fn revert_tiles(&mut self, tiles: &[Rect]) {
        let Some(mut s) = self.stroke.take() else { return };
        for r in tiles {
            let Some(n) = s.seen[(r.y / TILE * self.tiles_w() + r.x / TILE) as usize].checked_sub(1) else { continue };
            s.guarded.remove(&(n as usize));
            self.write_region(*r, &s.tiles[n as usize].2);
            self.mark(*r);
        }
        self.stroke = Some(s);
    }
    /// Puts back what the open stroke changed and drops it, leaving no undo step.
    pub fn cancel(&mut self) {
        self.revert();
        self.stroke = None;
    }
    /// Begins a stroke that only the next picture shows; `unpeek` takes it out again. What is made from the pixels
    /// meanwhile must not be taken for the real ones later, so they get versions no other picture has.
    pub fn peek(&mut self) -> Peeked {
        self.begin();
        if self.peek_version == 0 {
            self.peek_version = FIRST_VERSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed) << 32;
        }
        Peeked(std::mem::replace(&mut self.version, self.peek_version))
    }
    /// Takes out what was painted since `peek`, as if it had never been: the version is the old one again, so nothing
    /// counts as changed. Gives the area it covered: the picture shown still has it there, and `dirty` does not say so.
    pub fn unpeek(&mut self, was: Peeked) -> Option<Rect> {
        let area = self.stroke.iter().flat_map(|s| &s.tiles).map(|(tx, ty, _)| self.tile_rect(*tx, *ty)).reduce(|a, b| a.union(&b));
        let (dirty, unguarded) = (self.dirty, self.unguarded);
        self.cancel();
        self.peek_version = self.version + 1;
        (self.version, self.dirty, self.unguarded) = (was.0, dirty, unguarded);
        area
    }
    fn apply(&mut self, mut e: Entry) -> Entry {
        e.carry(&self.colours);
        let what = match e.what {
            Kept::Tiles(t) => Kept::Tiles(
                t.into_iter()
                    .map(|(tx, ty, d)| {
                        let r = self.tile_rect(tx, ty);
                        let cur = self.read_region(r);
                        self.write_region(r, &d);
                        self.mark(r);
                        (tx, ty, cur)
                    })
                    .collect(),
            ),
            Kept::Full { w, h, px } => {
                let old = Kept::Full { w: self.w, h: self.h, px: std::mem::replace(&mut self.px, px) };
                self.w = w;
                self.h = h;
                self.resized = true;
                self.dirty = Some(self.full());
                self.px_dirty = Some(self.full());
                self.version += 1;
                old
            }
        };
        Entry { what, colours: self.colours.clone() }
    }
    pub fn undo(&mut self) -> bool {
        self.end();
        let Some(e) = self.undo.pop() else { return false };
        self.undo_bytes -= e.bytes();
        let r = self.apply(e);
        self.redo.push(r);
        true
    }
    pub fn redo(&mut self) -> bool {
        self.end();
        let Some(e) = self.redo.pop() else { return false };
        let r = self.apply(e);
        self.undo_bytes += r.bytes();
        self.undo.push(r);
        true
    }
    /// Whether anything was drawn here since the buffer was made, leaving out what was undone again.
    pub fn drawn_on(&self) -> bool {
        self.drawn || !self.undo.is_empty()
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    /// How many bytes its undo entries hold.
    pub fn undo_bytes(&self) -> usize {
        self.undo_bytes
    }
    /// How many undo entries this buffer still holds (`trim` drops the oldest).
    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }
    /// Drops the redo entries: a new step elsewhere made them unreachable.
    pub fn drop_redo(&mut self) {
        self.redo.clear();
    }
    /// Drops the whole history: it no longer fits the pixels (`Stack::same_size`).
    pub fn forget(&mut self) {
        self.stroke = None;
        self.drawn = self.drawn_on();
        self.undo.clear();
        self.redo.clear();
        self.undo_bytes = 0;
    }
    /// Puts in a whole new picture, of any size, with no undo entry of its own, and gives back the old one: a
    /// canvas-wide change keeps the old pictures of every layer in its own step (`Stack::reshape`).
    pub fn swap_picture(&mut self, w: i32, h: i32, px: Vec<u8>) -> (i32, i32, Vec<u8>) {
        self.end();
        let old = (self.w, self.h, std::mem::replace(&mut self.px, px));
        self.w = w;
        self.h = h;
        self.resized = true;
        self.dirty = Some(self.full());
        self.px_dirty = Some(self.full());
        self.unguarded = None;
        self.version += 1;
        // The undo and redo entries stay: the canvas step that swaps the picture back comes before or after them.
        old
    }
    pub fn replace_all(&mut self, w: i32, h: i32, px: Vec<u8>) {
        self.end();
        let px = self.in_colours(w, h, px);
        let what = Kept::Full { w: self.w, h: self.h, px: std::mem::replace(&mut self.px, px) };
        let old = Entry { what, colours: self.colours.clone() };
        self.w = w;
        self.h = h;
        self.resized = true;
        self.dirty = Some(self.full());
        self.px_dirty = Some(self.full());
        self.version += 1;
        self.redo.clear();
        self.undo_bytes += old.bytes();
        self.undo.push(old);
        self.trim();
    }
    /// Swaps in new pixels of the same size without an undo step: the keystrokes of one text edit after the first,
    /// and a fill layer's settings while a slider is dragged.
    pub fn replace_quiet(&mut self, px: Vec<u8>) {
        self.end();
        self.px = self.in_colours(self.w, self.h, px);
        self.dirty = Some(self.full());
        self.px_dirty = Some(self.full());
        self.version += 1;
    }
    /// Swaps in new pixels of the same size without an undo step, marking only where they differ; that area, or None
    /// when they are the same.
    pub fn replace_part_quiet(&mut self, px: Vec<u8>) -> Option<Rect> {
        self.end();
        if px.len() != self.px.len() {
            return None;
        }
        let px = self.in_colours(self.w, self.h, px);
        let wide = (self.w * 4) as usize;
        let rows = |y: usize| y * wide..(y + 1) * wide;
        let differs = |y: &usize| self.px[rows(*y)] != px[rows(*y)];
        let top = (0..self.h as usize).find(differs)?;
        let bottom = (top..self.h as usize).rev().find(differs)?;
        let (mut left, mut right) = (wide, 0);
        for y in top..=bottom {
            let (a, b) = (&self.px[rows(y)], &px[rows(y)]);
            if a != b {
                left = left.min(a.iter().zip(b).position(|(a, b)| a != b).unwrap_or(wide));
                right = right.max(a.iter().zip(b).rposition(|(a, b)| a != b).unwrap_or(0));
            }
        }
        let (left, right) = ((left / 4) as i32, (right / 4) as i32);
        let area = Rect::new(left, top as i32, right - left + 1, (bottom - top) as i32 + 1);
        self.px = px;
        self.mark(area);
        Some(area)
    }
    /// Ends the open stroke and keeps what it did without an undo step of its own.
    pub fn end_quiet(&mut self) {
        self.guard_tiles(None);
        self.snap_tiles();
        self.stroke = None;
    }
    /// `end_quiet` that hands over the tiles the stroke changed, as they were before it.
    pub fn end_as_tiles(&mut self) -> Vec<(Rect, Vec<u8>)> {
        self.guard_tiles(None);
        self.snap_tiles();
        let tiles = self.stroke.take().map_or(vec![], |s| s.tiles);
        tiles.into_iter().map(|(x, y, px)| (self.tile_rect(x, y), px)).collect()
    }
    /// Puts back a tile that `end_as_tiles` gave, or its later pixels.
    pub fn put_tile(&mut self, r: Rect, px: &[u8]) {
        self.write_region(r, px);
        self.mark(r);
    }
    /// Puts `d` in the area `r` as an undo step, or with `more` as a part of the last one (the later keystrokes of a text
    /// edit). Only the tiles it touches are kept for undo, so an edit costs what it changes and not a whole canvas.
    pub fn replace_rect(&mut self, r: Rect, d: &[u8], more: bool) {
        self.end();
        if !more || self.undo.is_empty() {
            self.redo.clear();
            self.undo.push(Entry { what: Kept::Tiles(vec![]), colours: self.colours.clone() });
        }
        if let Some(e) = self.undo.last_mut() {
            e.carry(&self.colours);
        }
        if r.is_empty() || d.len() != (r.w * r.h * 4) as usize {
            self.trim();
            return;
        }
        let kept: std::collections::HashSet<(i32, i32)> = match self.undo.last().map(|e| &e.what) {
            Some(Kept::Tiles(t)) => t.iter().map(|t| (t.0, t.1)).collect(),
            _ => Default::default(),
        };
        let new = self.tiles_in(r).into_iter().filter(|t| !kept.contains(&(t.x / TILE, t.y / TILE)));
        let new: Vec<_> = new.map(|t| (t.x / TILE, t.y / TILE, self.read_region(t))).collect();
        // A whole picture kept there already holds every tile.
        if let Some(Kept::Tiles(t)) = self.undo.last_mut().map(|e| &mut e.what) {
            self.undo_bytes += new.iter().map(|t| t.2.len()).sum::<usize>();
            t.extend(new);
        }
        self.trim();
        let px = self.in_colours(r.w, r.h, d.to_vec());
        self.write_region(r, &px);
        self.mark(r);
    }
    pub fn crop(&self, r: Rect) -> super::ops::Img {
        let r = r.clip(self.w, self.h);
        super::ops::Img { w: r.w, h: r.h, d: self.read_region(r) }
    }
    pub fn write_img(&mut self, x: i32, y: i32, img: &super::ops::Img) {
        let r = Rect::new(x, y, img.w, img.h);
        self.touch(r);
        self.write_region(r, &img.d);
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
