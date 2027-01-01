//! Lays the stamps of a stroke, on every core when that is worth it.

use kiln_layers::Pixels;

use super::Stroke;
use super::cells::{Cells, Grid, OneTile};
use super::tiles::{Span, TILE, around, overlap, size, union};
use crate::brush::Brush;
use crate::dab::Dab;
use crate::lay::{moves_pixels, paint_on, stamp_reach};

/// Stamps that all reach less far than this are laid on `SMALL_ROWS` rows of a tile at a time (`Stroke::lay_tiles`).
const SMALL_REACH: f32 = 8.0;

const SMALL_ROWS: i32 = 8;

/// Stamps that cover at least this many pixels together are laid on every core.
const PARALLEL_LAY: f32 = 96.0 * 96.0;

/// Whether laying the stamps tile by tile on every core pays, and is allowed: a smearing brush reads the pixels around.
fn worth_sharing(b: &Brush, dabs: &[Dab]) -> bool {
    let work: f32 = dabs.iter().map(|d| (2.0 * d.r + 2.0) * (2.0 * d.r * d.round + 2.0)).sum();
    work >= PARALLEL_LAY && !moves_pixels(b)
}

impl Stroke {
    /// Paints the stamps into the stroke; `show_laid` shows them.
    pub(super) fn lay(&mut self, c: &Pixels, dabs: &[Dab]) {
        if dabs.is_empty() {
            return;
        }
        self.group.with(|g| {
            let (w, h) = size(c);
            g.cells.fit(w, h);
            let touched = if worth_sharing(&self.brush, dabs) {
                self.lay_tiles(&mut g.cells, c, dabs)
            } else {
                let mut store = Cells { cells: &mut g.cells, canvas: c, within: self.setup.within };
                paint_on(&self.brush, &self.pictures, self.setup.paper.as_ref(), &mut store, dabs)
                    .map(|(x0, y0, x1, y1)| (x0 as i32, y0 as i32, x1 as i32, y1 as i32))
                    .into_iter()
                    .collect()
            };
            g.laid.extend(touched);
        });
    }

    /// Lays the stamps on every core, each on its own tile, or on a few rows of one: a small brush's stroke lies on too
    /// few tiles for every core. Each part takes the stamps that reach it in their order, and a pixel only depends on what
    /// was laid on it before, so the paint is the same as laid in one go.
    /// Returns where the paint changed: under a big opaque brush most of it is as it was, and need not be shown again.
    fn lay_tiles(&self, cells: &mut Grid, canvas: &Pixels, dabs: &[Dab]) -> Vec<Span> {
        let reach = stamp_reach(&self.brush);
        let on = |d: &Dab| overlap(around(reach(d), d), (0, 0, cells.w - 1, cells.h - 1));
        let Some(all) = dabs.iter().filter_map(on).reduce(union) else { return vec![] };
        let rows = if dabs.iter().all(|d| reach(d) < SMALL_REACH) { SMALL_ROWS } else { TILE };
        // The stamps that reach each part, by their place in `dabs`.
        let (left, top) = (all.0 / TILE, all.1 / rows);
        let (across, down) = (all.2 / TILE - left + 1, all.3 / rows - top + 1);
        let mut reached: Vec<Vec<u32>> = vec![vec![]; (across * down) as usize];
        for (i, r) in dabs.iter().enumerate().filter_map(|(i, d)| Some((i as u32, on(d)?))) {
            for y in r.1 / rows - top..=r.3 / rows - top {
                for x in r.0 / TILE - left..=r.2 / TILE - left {
                    reached[(y * across + x) as usize].push(i);
                }
            }
        }
        let part = |n: usize| {
            let (x, y) = (n as i32 % across + left, n as i32 / across + top);
            ((y * rows / TILE * cells.across + x) as usize, (y % (TILE / rows)) as usize)
        };
        let parts = reached.into_iter().enumerate().filter(|(_, on)| !on.is_empty()).map(|(n, on)| (part(n), on)).collect();
        let lay = |store: &mut OneTile, on: Vec<u32>| {
            let dabs = on.iter().map(|i| &dabs[*i as usize]);
            paint_on(&self.brush, &self.pictures, self.setup.paper.as_ref(), store, dabs)
        };
        let mut changed: Vec<Span> = vec![];
        for (x0, y0, x1, y1) in cells.on_parts(rows, parts, canvas, self.setup.within, lay).into_iter().flatten().flatten() {
            let r = (x0 as i32, y0 as i32, x1 as i32, y1 as i32);
            // Tiles side by side make one box, and so do the parts of one.
            match changed.last_mut() {
                Some(last) if (last.1, last.2 + 1, last.3) == (r.1, r.0, r.3) => last.2 = r.2,
                Some(last) if rows < TILE && last.0 / TILE == r.0 / TILE && last.3 + 1 == r.1 => *last = union(*last, r),
                _ => changed.push(r),
            }
        }
        changed
    }
}
