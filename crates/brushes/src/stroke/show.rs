//! Writes a stroke over the picture.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use kiln_layers::{Pixel, Pixels, SIDE, Square};
use rayon::prelude::*;

use super::Stroke;
use super::brings::{Block, Brings, Brought, Paints, block, block_area, is_first_colour};
use super::cells::{Cell, Grid};
use super::group::Tail;
use super::tiles::{Span, clusters, overlap, size, union};
use crate::blend::{Onto, erased, onto, over, softened, whole};
use crate::edges;
use crate::filter::{Filters, Whole};
use crate::grain::Paper;
use crate::pigment::Mixer;
use crate::settings::key;

/// Areas of at least this many pixels are shown on every core, a tile at a time.
const PARALLEL_AREA: usize = 128 * 128;

/// The part of a tile of the stroke that is written, in the square of the picture that it lies in.
pub(super) struct Written<'a> {
    square: &'a mut Square,
    /// Where the square begins on the canvas.
    corner: [i32; 2],
    pub(super) area: Span,
}

impl Written<'_> {
    /// Gives `f` every pixel with its place on the canvas.
    pub(super) fn each(self, mut f: impl FnMut(i32, i32, &mut Pixel)) {
        let (x0, y0, x1, y1) = self.area;
        for y in y0..=y1 {
            let row = (y - self.corner[1]) as usize * SIDE;
            let from = row + (x0 - self.corner[0]) as usize;
            for (x, pixel) in (x0..=x1).zip(&mut self.square[from..]) {
                f(x, y, pixel);
            }
        }
    }
}

/// Has `write` fill parts of the picture, each a tile of the stroke and what to write of it, on every core when they
/// are big. `write` gets something to keep between parts: `own`, or on other cores what `more` makes.
pub(super) fn write_tiles<T: Send>(
    c: &mut Pixels,
    parts: Vec<(usize, Span)>,
    own: &mut T,
    more: impl Fn() -> T + Sync + Send,
    write: impl Fn(&mut T, usize, Written) + Sync,
) {
    let side = SIDE as i32;
    let area: i32 = parts.iter().map(|(_, r)| (r.2 - r.0 + 1) * (r.3 - r.1 + 1)).sum();
    let mut squares: BTreeMap<[u32; 2], Vec<(usize, Span)>> = BTreeMap::new();
    for (tile, area) in parts {
        // A tile never lies on two squares, as a square is a whole number of tiles wide.
        squares.entry([(area.0 / side) as u32, (area.1 / side) as u32]).or_default().push((tile, area));
    }
    let fill = |own: &mut T, at: [u32; 2], square: &mut Square, tiles: Vec<(usize, Span)>| {
        for (tile, area) in tiles {
            write(own, tile, Written { square, corner: at.map(|v| v as i32 * side), area });
        }
    };
    let squares = squares.into_iter().collect();
    c.change_squares(squares, area as usize >= PARALLEL_AREA, own, more, fill);
}

impl Stroke {
    /// `show` for the copies of one stroke (one `Group`), whose tails are laid and taken out together.
    pub fn show_together(copies: &mut [&mut Stroke], c: &mut Pixels) {
        if copies.is_empty() {
            return;
        }
        Stroke::draw_together(copies, c);
        let first = &copies[0];
        // Tails stand until something else is laid: a frame without a new pen point keeps them.
        let missing = first.group.with(|g| {
            let bounds = g.cells.bounds;
            let missing = g.tail.is_none();
            g.tail.get_or_insert_with(|| Tail { kept: Default::default(), bounds, at: vec![] });
            missing
        });
        if missing {
            copies.iter_mut().for_each(|s| s.lay_tail(c));
        }
        // They share what was laid, so one of them shows it all.
        copies[0].show_laid(c);
    }

    /// Shows what was laid since the last time.
    pub(super) fn show_laid(&mut self, c: &mut Pixels) {
        let laid = self.group.with(|g| std::mem::take(&mut g.laid));
        if !laid.is_empty() {
            self.write(c, &laid, false);
        }
    }

    /// Every pixel the stroke touched, as (x0, y0, x1, y1) inclusive.
    pub(super) fn bounds(&self) -> Option<Span> {
        self.group.with(|g| g.cells.bounds)
    }

    /// Writes the stroke over what was under it, in the rectangles `laid`. A wet edge or impasto light changes with the
    /// paint around it: then the whole box is written, and as far around it as that reaches. Other brushes write each
    /// pixel by itself, tile by tile on every core, so a long quick stroke does not go over the empty box around it.
    /// Boxes apart from each other (mirrored copies share their paint) are written apart for the same reason.
    pub(super) fn write(&mut self, c: &mut Pixels, laid: &[Span], done: bool) {
        let b = &self.brush;
        let edges = edges::has_edges(b, done);
        let pad = if edges { edges::edge_reach(b) } else { 0 };
        // Impasto lights a pixel from its neighbours two pixels away (a one-pixel blur, then the slope).
        let pad = if self.relief.is_some() { pad + 2 } else { pad };
        if pad == 0 {
            return self.write_box(c, laid, edges, 0);
        }
        for near in clusters(laid, pad) {
            self.write_box(c, &[near], edges, pad);
        }
    }

    /// `write` for the box around `laid` and `pad` pixels further.
    fn write_box(&mut self, c: &mut Pixels, laid: &[Span], edges: bool, pad: i32) {
        let (cw, ch) = size(c);
        let Some(all) = laid.iter().copied().reduce(union).and_then(|r| overlap(r, (0, 0, cw - 1, ch - 1))) else { return };
        let filters = self.setup.filters.filter(|_| self.paints == Paints::Filter);
        let known = filters.map(|f| self.whole_picture(c, f));
        let brings = Brings::of(&self.brush, self.paints, self.setup.source.as_ref(), filters.zip(known.as_deref()));
        // Without filters a filter brush lays nothing (not its colour).
        if self.paints == Paints::Filter && brings.is_none() {
            return;
        }
        let whole = (0, 0, cw - 1, ch - 1);
        let grown = |p: i32| overlap((all.0 - p, all.1 - p, all.2 + p, all.3 + p), whole);
        let tex = (self.granulation > 0.0).then(|| self.texture());
        let mut mixer = self.mixer.take();
        self.group.with(|g| {
            let Some(written) = grown(pad) else { return };
            let tiles: Vec<(usize, Span)> =
                g.cells.tiles_in(written).filter(|(_, r)| pad > 0 || laid.iter().any(|l| overlap(*l, *r).is_some())).collect();
            if let Some(brings) = &brings {
                let missing: BTreeSet<Block> = tiles.iter().map(|t| block(t.1)).filter(|b| !g.brought.contains_key(b)).collect();
                let cells = &g.cells;
                let missing: Vec<Block> = missing.into_iter().collect();
                let made: Vec<_> = missing.into_par_iter().map(|b| (b, brings.bring(cells, c, block_area(b, (cw, ch))))).collect();
                g.brought.extend(made);
            }
            // The blur reads a ring twice as wide as it writes, so the written pixels see every neighbour it needs.
            let around = grown(pad * 2).filter(|_| pad > 0).map(|r| self.around(&g.cells, r, edges));
            let row = Row { stroke: self, cells: &g.cells, brought: &g.brought, around: around.as_ref(), tex: tex.as_ref() };
            // Each core mixes with its own Mixer, which only keeps answers.
            let mixing = mixer.is_some();
            let more = || mixing.then(Mixer::default);
            write_tiles(c, tiles, &mut mixer, more, |mixer, tile, written| row.tile(tile, written, mixer.as_mut()));
        });
        self.mixer = mixer;
    }

    /// What filter `f` needs to know of the picture as it was before the stroke.
    fn whole_picture(&self, c: &Pixels, f: &Filters) -> Arc<Whole> {
        /// About how many pixels the colours are picked from.
        const SAMPLED: f32 = 40_000.0;
        let b = &self.brush;
        self.group.with(|g| {
            let (w, h) = size(c);
            let cells = &g.cells;
            let sample = || {
                let step = ((w as f32 * h as f32 / SAMPLED).sqrt().ceil() as usize).max(1);
                let before = |x: i32, y: i32| cells.before(c, x, y);
                (0..h).step_by(step).flat_map(|y| (0..w).step_by(step).map(move |x| (x, y))).map(|(x, y)| before(x, y)).collect()
            };
            let made = || {
                let colours = (f.colours)(b.pick(key::FILTER_KIND), b.num(key::FILTER_AMOUNT) / 100.0, &sample);
                Whole { size: [w, h], colours }.into()
            };
            g.whole.get_or_insert_with(made).clone()
        })
    }

    /// The wet edges and light of the paint in `r`, for brushes that have them.
    fn around(&self, cells: &Grid, r: Span, edges: bool) -> Around {
        let (w, h) = ((r.2 - r.0 + 1) as usize, (r.3 - r.1 + 1) as usize);
        let mut a = vec![0.0f32; w * h];
        a.par_chunks_mut(w).enumerate().with_min_len(edges::ROWS_A_CORE).for_each(|(y, row)| {
            for (x, v) in row.iter_mut().enumerate() {
                if let Some(cell) = cells.get(r.0 + x as i32, r.1 + y as i32) {
                    *v = self.finish.dual(cell.px.a, cell.px.dual);
                }
            }
        });
        let dark = if edges { edges::edges(&self.brush, &mut a, w, h) } else { vec![0.0; a.len()] };
        let shade = self.relief.as_ref().map(|l| l.shade(&a, w, h));
        Around { x: r.0, y: r.1, w, cover: a, dark, shade }
    }
}

/// The stroke's coverage, wet-edge darkening and impasto light in a box, worked out together (`Stroke::around`).
struct Around {
    x: i32,
    y: i32,
    w: usize,
    cover: Vec<f32>,
    dark: Vec<f32>,
    shade: Option<Vec<f32>>,
}

/// What a stroke pixel is written from (`Stroke::show`).
struct Row<'a> {
    stroke: &'a Stroke,
    cells: &'a Grid,
    brought: &'a HashMap<Block, Brought>,
    around: Option<&'a Around>,
    tex: Option<&'a Paper>,
}

impl Row<'_> {
    /// Writes a part of tile `t`.
    fn tile(&self, t: usize, written: Written, mut mixer: Option<&mut Mixer>) {
        let s = self.stroke;
        let Some(tile) = &self.cells.tiles[t] else { return };
        let area = self.cells.tile_area(t);
        let brought = self.brought.get(&block(area));
        let from = block_area(block(area), (self.cells.w, self.cells.h));
        let dither = (s.paints == Paints::Dither).then(|| (s.brush.pick(key::DITHER_PATTERN), s.brush.num(key::DITHER_DENSITY) / 100.0));
        written.each(|x, y, pixel| {
            let Some(cell) = &tile[self.cells.place(x, y)] else { return };
            let brought = brought.map(|brought| (brought, ((y - from.1) * (from.2 - from.0 + 1) + x - from.0) as usize));
            let made = self.pixel(cell, (x, y), brought, dither, mixer.as_deref_mut());
            *pixel = if s.setup.lock_opacity { locked(cell.base, made) } else { made };
        });
    }

    /// What a pixel becomes. `brought` comes with the place in it.
    fn pixel(
        &self,
        cell: &Cell,
        (x, y): (i32, i32),
        brought: Option<(&Brought, usize)>,
        dither: Option<(usize, f32)>,
        mixer: Option<&mut Mixer>,
    ) -> Pixel {
        let s = self.stroke;
        if cell.px.whole {
            return whole(cell.px);
        }
        let near = self.around.map(|n| (n, (y - n.y) as usize * n.w + (x - n.x) as usize));
        let mut al = near.map_or_else(|| s.finish.dual(cell.px.a, cell.px.dual), |(n, i)| n.cover[i]).clamp(0.0, 1.0);
        if let Some(tex) = self.tex {
            al = edges::settle(al, s.granulation, tex.height(x as f32 + 0.5, y as f32 + 0.5));
        }
        let (lock, space) = (s.setup.lock_opacity, s.setup.space);
        match brought {
            Some((Brought::Towards(to), i)) => return softened(cell.base, to[i], al),
            Some((Brought::Over(copied), i)) => {
                let [r, g, b, a] = copied[i];
                return over(cell.base, [r, g, b], al * a as f32 / 255.0, lock, space);
            }
            None => {}
        }
        let mut col = edges::colour(&cell.px, near.map_or(0.0, |(n, i)| n.dark[i]));
        if let Some((pattern, density)) = dither {
            let is_first = is_first_colour(pattern, density, x, y);
            if s.setup.clear[usize::from(!is_first)] {
                return erased(cell.base, al);
            }
            if !is_first {
                col = s.look.second;
            }
        }
        if let Some((n, i)) = near
            && let Some(shade) = &n.shade
        {
            col = edges::lit(col, shade[i]);
        }
        onto(cell.base, col, al, Onto { blend: s.finish.blend, erase: s.setup.erase, keep_alpha: lock, space }, mixer)
    }
}

/// A pixel whose opacity may not change: `made` with the opacity it had, and nothing where nothing was.
fn locked(was: Pixel, made: Pixel) -> Pixel {
    if was[3] == 0 { was } else { [made[0], made[1], made[2], was[3]] }
}
