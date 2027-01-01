//! The pixels that a stroke touched, and the stores that stamps are laid in.

use kiln_layers::{Area, Pixels};
use rayon::prelude::*;

use super::tiles::{Span, TILE, around, overlap, size, span, union};
use crate::dab::Dab;
use crate::lay::{Paint, Shown, Store};
use crate::lifted::Lifted;

/// The pixels a stroke touched, kept in 32 x 32 tiles that are made when first painted. A hash map (even with a
/// cheap hasher) was the biggest cost of a stroke: it is looked up for every pixel of every stamp and
/// twice more when the stroke is shown.
#[derive(Default)]
pub(super) struct Grid {
    pub(super) w: i32,
    pub(super) h: i32,
    pub(super) across: i32,
    pub(super) tiles: Vec<Option<Tile>>,
    /// Every touched pixel, as (x0, y0, x1, y1) inclusive.
    pub(super) bounds: Option<Span>,
}

impl Grid {
    /// Sizes the grid for a `w` × `h` canvas the first time it is used.
    pub(super) fn fit(&mut self, w: i32, h: i32) {
        if self.w == w && self.h == h {
            return;
        }
        let across = (w.max(0) + TILE - 1) / TILE;
        let down = (h.max(0) + TILE - 1) / TILE;
        *self = Grid { w, h, across, tiles: (0..across * down).map(|_| None).collect(), bounds: None };
    }
    /// The tile of a pixel, and its place there. None outside the canvas.
    #[inline]
    pub(super) fn slot(&self, x: i32, y: i32) -> Option<(usize, usize)> {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return None;
        }
        Some((((y / TILE) * self.across + x / TILE) as usize, self.place(x, y)))
    }
    /// The cell of a pixel that the stroke touched.
    #[inline]
    pub(super) fn get(&self, x: i32, y: i32) -> Option<&Cell> {
        let (t, i) = self.slot(x, y)?;
        self.tiles[t].as_ref()?[i].as_ref()
    }
    /// The canvas pixels of tile `t`.
    pub(super) fn tile_area(&self, t: usize) -> Span {
        let (x, y) = (t as i32 % self.across * TILE, t as i32 / self.across * TILE);
        (x, y, (x + TILE).min(self.w) - 1, (y + TILE).min(self.h) - 1)
    }
    /// The tiles stamp `d` can reach.
    pub(super) fn reached(&self, r: f32, d: &Dab) -> impl Iterator<Item = usize> + use<> {
        self.tiles_over(around(r, d))
    }
    /// The tiles `r` lies on, touched or not.
    pub(super) fn tiles_over(&self, r: Span) -> impl Iterator<Item = usize> + use<> {
        let (across, on) = (self.across, overlap(r, (0, 0, self.w - 1, self.h - 1)));
        on.into_iter().flat_map(move |r| {
            (r.1 / TILE..=r.3 / TILE).flat_map(move |ty| (r.0 / TILE..=r.2 / TILE).map(move |tx| (ty * across + tx) as usize))
        })
    }
    /// The touched tiles in `r` (inside the canvas), each with its part of `r`.
    pub(super) fn tiles_in(&self, r: Span) -> impl Iterator<Item = (usize, Span)> + '_ {
        self.tiles_over(r)
            .filter(|t| self.tiles.get(*t).is_some_and(Option::is_some))
            .filter_map(move |t| Some((t, overlap(self.tile_area(t), r)?)))
    }
    /// The place of a canvas pixel in its tile.
    #[inline]
    pub(super) fn place(&self, x: i32, y: i32) -> usize {
        ((y % TILE) * TILE + x % TILE) as usize
    }
    /// The pixel as it was before the stroke.
    pub(super) fn before(&self, c: &Pixels, x: i32, y: i32) -> [u8; 4] {
        self.get(x, y).map_or_else(|| c.get([x, y]), |cell| cell.base)
    }
    /// The same, to change it.
    #[inline]
    fn get_mut(&mut self, x: i32, y: i32) -> Option<&mut Cell> {
        let (t, i) = self.slot(x, y)?;
        self.tiles[t].as_mut()?[i].as_mut()
    }
    /// The cell at (x, y), made from `base` when the stroke first reaches it. None outside the canvas.
    #[inline]
    pub(super) fn entry(&mut self, x: i32, y: i32, base: impl FnOnce() -> [u8; 4]) -> Option<&mut Cell> {
        let (t, i) = self.slot(x, y)?;
        let tile = self.tiles[t].get_or_insert_with(new_tile);
        if tile[i].is_none() {
            tile[i] = Some(Cell { base: base(), px: Paint::default() });
            self.bounds = Some(self.bounds.map_or((x, y, x, y), |(a, b, c, d)| (a.min(x), b.min(y), c.max(x), d.max(y))));
        }
        tile[i].as_mut()
    }
}

impl Grid {
    /// Has `work` paint on each part by itself, on every core, with what goes with it: a part is `rows` rows of a tile,
    /// `(tile, which)` counted from its top. Answers in the parts' order, None for one that stayed as it was.
    pub(super) fn on_parts<J: Send, R: Send>(
        &mut self,
        rows: i32,
        mut parts: Vec<((usize, usize), J)>,
        canvas: &Pixels,
        within: Option<Area>,
        work: impl Fn(&mut OneTile, J) -> R + Sync,
    ) -> Vec<Option<R>> {
        parts.sort_by_key(|(part, _)| *part);
        let mut tiles: Vec<usize> = parts.iter().map(|((t, _), _)| *t).collect();
        tiles.dedup();
        // Each with whether the stroke was there before; new ones are made on every core, as a big stamp needs many.
        let taken: Vec<_> = tiles.iter().map(|t| self.tiles[*t].take()).collect();
        let mut taken: Vec<_> = taken.into_par_iter().map(|t| (t.is_some(), t.unwrap_or_else(new_tile))).collect();
        let mut parts = parts.into_iter().peekable();
        let mut jobs = vec![];
        for (n, (t, (_, tile))) in tiles.iter().zip(&mut taken).enumerate() {
            let (x0, y0, x1, y1) = self.tile_area(*t);
            for (which, cells) in tile.chunks_mut((rows * TILE) as usize).enumerate() {
                if let Some((_, job)) = parts.next_if(|(part, _)| *part == (*t, which)) {
                    let top = y0 + which as i32 * rows;
                    jobs.push((
                        n,
                        OneTile { cells, area: (x0, top, x1, y1.min(top + rows - 1)), canvas, within, bounds: None, changed: false },
                        job,
                    ));
                }
            }
        }
        let done: Vec<_> = jobs
            .into_par_iter()
            .map(|(n, mut store, job)| {
                let answer = work(&mut store, job);
                (n, store.bounds, store.changed.then_some(answer))
            })
            .collect();
        let back = |(n, bounds, answer): (usize, Option<Span>, Option<R>)| {
            taken[n].0 |= bounds.is_some();
            self.bounds = [self.bounds, bounds].into_iter().flatten().reduce(union);
            answer
        };
        let answers = done.into_iter().map(back).collect();
        for (t, (used, tile)) in tiles.into_iter().zip(taken) {
            self.tiles[t] = used.then_some(tile);
        }
        answers
    }
}

/// The cells of a square of pixels, row after row.
pub(super) type Tile = Box<[Option<Cell>]>;

/// A pixel that the stroke touched: as it was before, and the paint on it.
#[derive(Clone, Copy)]
pub(super) struct Cell {
    pub(super) base: [u8; 4],
    pub(super) px: Paint,
}

/// A tile without cells.
pub(super) fn new_tile() -> Tile {
    vec![None; (TILE * TILE) as usize].into_boxed_slice()
}

/// Whether the stroke may paint this pixel.
pub(super) fn inside(within: Option<Area>, x: i32, y: i32) -> bool {
    within.is_none_or(|area| area.contains([x, y]))
}

/// What a smearing brush reads at a pixel, premultiplied: what one left there (`Paint::whole`), else the picture as it was
/// before the stroke, as only smearing brushes read it back.
pub(super) fn shown(cell: Option<&Cell>, under: impl Fn() -> [u8; 4]) -> [f32; 4] {
    if let Some(Cell { px, .. }) = cell.filter(|c| c.px.whole) {
        return [px.c[0], px.c[1], px.c[2], px.a];
    }
    let base = cell.map_or_else(under, |c| c.base);
    let a = base[3] as f32 / 255.0;
    let c = |k: usize| base[k] as f32 / 255.0 * a;
    [c(0), c(1), c(2), a]
}

/// One tile of the stroke, or some rows of it, laid by itself (`Grid::on_parts`).
pub(super) struct OneTile<'a> {
    pub(super) cells: &'a mut [Option<Cell>],
    pub(super) area: Span,
    pub(super) canvas: &'a Pixels,
    pub(super) within: Option<Area>,
    /// The pixels first reached now.
    pub(super) bounds: Option<Span>,
    /// Whether a stamp made the paint here any different.
    pub(super) changed: bool,
}

impl OneTile<'_> {
    /// The place of a pixel.
    #[inline]
    fn at(&self, x: usize, y: usize) -> usize {
        ((y as i32 - self.area.1) * TILE + x as i32 - self.area.0) as usize
    }
    /// The cell at (x, y), made when the stroke first reaches it. None where the stroke may not paint.
    #[inline]
    fn entry(&mut self, x: usize, y: usize) -> Option<&mut Cell> {
        let (px, py) = (x as i32, y as i32);
        if !inside(self.within, px, py) {
            return None;
        }
        let i = self.at(x, y);
        let cell = &mut self.cells[i];
        if cell.is_none() {
            *cell = Some(Cell { base: self.canvas.get([px, py]), px: Paint::default() });
            // Wet edges run into it, even without paint of its own.
            self.changed = true;
            self.bounds = Some(self.bounds.map_or((px, py, px, py), |b| union(b, (px, py, px, py))));
        }
        cell.as_mut()
    }
}

impl Shown for OneTile<'_> {
    fn size(&self) -> (usize, usize) {
        let (w, h) = size(self.canvas);
        (w as usize, h as usize)
    }
    fn shown(&self, x: usize, y: usize) -> Option<[f32; 4]> {
        let (px, py) = (x as i32, y as i32);
        let cell = self.cells[self.at(x, y)].as_ref();
        inside(self.within, px, py).then(|| shown(cell, || self.canvas.get([px, py])))
    }
}

impl Store for OneTile<'_> {
    fn area(&self) -> Option<(usize, usize, usize, usize)> {
        Some((self.area.0 as usize, self.area.1 as usize, self.area.2 as usize, self.area.3 as usize))
    }
    #[inline]
    fn laid(&self, x: usize, y: usize) -> f32 {
        self.cells[self.at(x, y)].as_ref().map_or(0.0, |c| c.px.a)
    }
    #[inline]
    fn get(&mut self, x: usize, y: usize) -> Option<Paint> {
        self.entry(x, y).map(|c| c.px)
    }
    #[inline]
    fn set(&mut self, x: usize, y: usize, px: Paint) {
        let i = self.at(x, y);
        if let Some(cell) = &mut self.cells[i] {
            self.changed |= cell.px != px;
            cell.px = px;
        }
    }
    /// Without `set`'s comparison: a stamp that moves the picture nearly always changes it.
    fn put_back(&mut self, lifted: &Lifted) {
        let Some((x0, y0, x1, y1)) = lifted.changed().and_then(|c| overlap(span(c), self.area)) else { return };
        for y in y0 as usize..=y1 as usize {
            for (x, p) in lifted.moved(y, x0 as usize, x1 as usize) {
                if let Some(cell) = self.entry(x, y) {
                    cell.px = cell.px.moved(p);
                    self.changed = true;
                }
            }
        }
    }
}

/// The cells with the canvas under them, as stamps are laid on them.
pub(super) struct Cells<'a> {
    pub(super) cells: &'a mut Grid,
    pub(super) canvas: &'a Pixels,
    pub(super) within: Option<Area>,
}

impl Shown for Cells<'_> {
    fn size(&self) -> (usize, usize) {
        let (w, h) = size(self.canvas);
        (w as usize, h as usize)
    }
    fn shown(&self, x: usize, y: usize) -> Option<[f32; 4]> {
        let (x, y) = (x as i32, y as i32);
        inside(self.within, x, y).then(|| shown(self.cells.get(x, y), || self.canvas.get([x, y])))
    }
    fn shown_row(&self, x: usize, y: usize, out: &mut [[f32; 4]]) -> bool {
        let (left, y, asked) = (x as i32, y as i32, out.len());
        let (x0, x1) = self.within.map_or((left, left + asked as i32), |area| (left.max(area.x), (left + asked as i32).min(area.end()[0])));
        if x0 >= x1 || !inside(self.within, x0, y) {
            return asked == 0;
        }
        let mut out = &mut out[(x0 - left) as usize..(x1 - left) as usize];
        let all = out.len() == asked;
        let mut x = x0;
        // The part of the row on each tile in turn.
        while let Some((t, i)) = self.cells.slot(x, y).filter(|_| !out.is_empty()) {
            let (part, rest) = out.split_at_mut(out.len().min((TILE - x % TILE) as usize));
            match &self.cells.tiles[t] {
                Some(tile) => {
                    for ((x, out), cell) in (x..).zip(part.iter_mut()).zip(&tile[i..]) {
                        *out = shown(cell.as_ref(), || self.canvas.get([x, y]));
                    }
                }
                None => (x..).zip(part.iter_mut()).for_each(|(x, out)| *out = shown(None, || self.canvas.get([x, y]))),
            }
            x += part.len() as i32;
            out = rest;
        }
        all
    }
}

/// The grid is sized for the canvas before stamps are laid (`Grid::fit`).
impl Store for Cells<'_> {
    fn laid(&self, x: usize, y: usize) -> f32 {
        self.cells.get(x as i32, y as i32).map_or(0.0, |c| c.px.a)
    }
    fn get(&mut self, x: usize, y: usize) -> Option<Paint> {
        let (x, y) = (x as i32, y as i32);
        if !inside(self.within, x, y) {
            return None;
        }
        let canvas = self.canvas;
        self.cells.entry(x, y, || canvas.get([x, y])).map(|c| c.px)
    }
    fn set(&mut self, x: usize, y: usize, px: Paint) {
        if let Some(cell) = self.cells.get_mut(x as i32, y as i32) {
            cell.px = px;
        }
    }
    fn put_back(&mut self, lifted: &Lifted) {
        let Some(r) = lifted.changed().map(span) else { return };
        let tiles = self.cells.tiles_over(r).map(|t| ((t, 0), ())).collect();
        self.cells.on_parts(TILE, tiles, self.canvas, self.within, |store, ()| store.put_back(lifted));
    }
}
