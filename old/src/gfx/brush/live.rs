//! A stroke painted live onto an RGBA picture, one pen move at a time (Paint). The stroke keeps what was under
//! every pixel it touched, so each stamp redraws those pixels from the original and nothing is painted twice.

use super::engine::{self, BEHIND, CLEAR, Finish, Look, Pics, Planner, Pt, Px, Shown, Store};
use super::engines::lifted::Lifted;
use super::model::Brush;
use super::tips::{ceil, floor_rest};
use super::wet::{Carry, Damp, Flat};
use crate::gfx::brush::settings::{Vals, key};
use crate::gfx::pigment::Mixer;
use crate::util::color::{BlendSpace, to_byte};

/// The pixels a stroke touched, kept in 32 x 32 tiles that are made when first painted. A hash map (even with a
/// cheap hasher, QA-0213) was the biggest cost of a stroke: it is looked up for every pixel of every stamp and
/// twice more when the stroke is shown.
#[derive(Default)]
struct Grid {
    w: i32,
    h: i32,
    across: i32,
    tiles: Vec<Option<Tile>>,
    /// Every touched pixel, as (x0, y0, x1, y1) inclusive.
    bounds: Option<Span>,
}

/// Small enough that a quick stroke of a small brush still has tiles for every core; at 16 big brushes got slower.
const TILE: i32 = 32;
/// Stamps that all reach less far than this are laid on `SMALL_ROWS` rows of a tile at a time (`Stroke::lay_tiles`).
const SMALL_REACH: f32 = 8.0;
const SMALL_ROWS: i32 = 8;

impl Grid {
    /// Sizes the grid for a `w` × `h` canvas the first time it is used.
    fn fit(&mut self, w: i32, h: i32) {
        if self.w == w && self.h == h {
            return;
        }
        let across = (w.max(0) + TILE - 1) / TILE;
        let down = (h.max(0) + TILE - 1) / TILE;
        *self = Grid { w, h, across, tiles: (0..across * down).map(|_| None).collect(), bounds: None };
    }
    #[inline]
    fn slot(&self, x: i32, y: i32) -> Option<(usize, usize)> {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return None;
        }
        Some((((y / TILE) * self.across + x / TILE) as usize, ((y % TILE) * TILE + x % TILE) as usize))
    }
    #[inline]
    fn get(&self, x: i32, y: i32) -> Option<&Cell> {
        let (t, i) = self.slot(x, y)?;
        self.tiles[t].as_ref()?[i].as_ref()
    }
    /// The canvas pixels of tile `t`.
    fn tile_area(&self, t: usize) -> Span {
        let (x, y) = (t as i32 % self.across * TILE, t as i32 / self.across * TILE);
        (x, y, (x + TILE).min(self.w) - 1, (y + TILE).min(self.h) - 1)
    }
    /// The tiles stamp `d` can reach.
    fn reached(&self, r: f32, d: &engine::Dab) -> impl Iterator<Item = usize> + use<> {
        self.tiles_over(around(r, d))
    }
    /// The tiles `r` lies on, touched or not.
    fn tiles_over(&self, r: Span) -> impl Iterator<Item = usize> + use<> {
        let (across, on) = (self.across, overlap(r, (0, 0, self.w - 1, self.h - 1)));
        on.into_iter().flat_map(move |r| {
            (r.1 / TILE..=r.3 / TILE).flat_map(move |ty| (r.0 / TILE..=r.2 / TILE).map(move |tx| (ty * across + tx) as usize))
        })
    }
    /// The touched tiles in `r` (inside the canvas), each with its part of `r`.
    fn tiles_in(&self, r: Span) -> impl Iterator<Item = (usize, Span)> + '_ {
        self.tiles_over(r)
            .filter(|t| self.tiles.get(*t).is_some_and(Option::is_some))
            .filter_map(move |t| Some((t, overlap(self.tile_area(t), r)?)))
    }
    #[inline]
    fn get_mut(&mut self, x: i32, y: i32) -> Option<&mut Cell> {
        let (t, i) = self.slot(x, y)?;
        self.tiles[t].as_mut()?[i].as_mut()
    }
    /// The cell at (x, y), made from `base` when the stroke first reaches it. None outside the canvas.
    #[inline]
    fn entry(&mut self, x: i32, y: i32, base: impl FnOnce() -> [u8; 4]) -> Option<&mut Cell> {
        let (t, i) = self.slot(x, y)?;
        let tile = self.tiles[t].get_or_insert_with(new_tile);
        if tile[i].is_none() {
            tile[i] = Some(Cell { base: base(), px: Px::default() });
            self.bounds = Some(self.bounds.map_or((x, y, x, y), |(a, b, c, d)| (a.min(x), b.min(y), c.max(x), d.max(y))));
        }
        tile[i].as_mut()
    }
}

impl Grid {
    /// Has `work` paint on each part by itself, on every core, with what goes with it: a part is `rows` rows of a tile,
    /// `(tile, which)` counted from its top. Answers in the parts' order, None for one that stayed as it was.
    fn on_parts<J: Send, R: Send>(
        &mut self,
        rows: i32,
        mut parts: Vec<((usize, usize), J)>,
        canvas: &dyn Canvas,
        clip: Clip,
        work: impl Fn(&mut OneTile, J) -> R + Sync,
    ) -> Vec<Option<R>> {
        use rayon::prelude::*;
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
                        OneTile { cells, area: (x0, top, x1, y1.min(top + rows - 1)), canvas, clip, bounds: None, changed: false },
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

type Tile = Box<[Option<Cell>]>;
/// A rectangle as (x0, y0, x1, y1), inclusive.
pub type Span = (i32, i32, i32, i32);

/// The pixels stamp `d` can reach, `r` from its middle.
fn around(r: f32, d: &engine::Dab) -> Span {
    (floor_rest(d.x - r).0, floor_rest(d.y - r).0, ceil(d.x + r), ceil(d.y + r))
}
fn span(a: engine::Area) -> Span {
    (a.0 as i32, a.1 as i32, a.2 as i32, a.3 as i32)
}
fn union(a: Span, b: Span) -> Span {
    (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))
}
fn overlap(a: Span, b: Span) -> Option<Span> {
    let r = (a.0.max(b.0), a.1.max(b.1), a.2.min(b.2), a.3.min(b.3));
    (r.0 <= r.2 && r.1 <= r.3).then_some(r)
}

/// `boxes` with those closer than `gap` on both sides joined, so each joined box can be written by itself.
fn clusters(boxes: &[Span], gap: i32) -> Vec<Span> {
    let near = |a: Span, b: Span| overlap((a.0 - gap, a.1 - gap, a.2 + gap, a.3 + gap), (b.0 - gap, b.1 - gap, b.2 + gap, b.3 + gap));
    let mut out: Vec<Span> = vec![];
    for &one in boxes {
        let mut one = one;
        // A joined box is bigger, so it may now be near one it was not near before.
        while let Some(k) = out.iter().position(|o| near(*o, one).is_some()) {
            one = union(one, out.swap_remove(k));
        }
        out.push(one);
    }
    out
}

/// The picture a stroke paints on. It is read from every core at once.
pub trait Canvas: Sync {
    fn size(&self) -> (i32, i32);
    fn get(&self, x: i32, y: i32) -> [u8; 4];
    /// The picture to write to, every pixel row after row. Only pixels in `parts` may change: the canvas keeps those for
    /// undo and knows that they changed.
    fn open(&mut self, parts: &[Span]) -> &mut [[u8; 4]];
}

/// The rows of one part of a picture, to write to.
type Rows<'a> = Vec<&'a mut [[u8; 4]]>;

/// Has `write` fill `parts` of the picture, each a tile of the stroke and what to write of it, on every core when they
/// are big. `write` gets something to keep between parts: `own`, or on other cores what `more` makes.
fn write_tiles<T: Send>(
    c: &mut dyn Canvas,
    mut parts: Vec<(usize, Span)>,
    own: &mut T,
    more: impl Fn() -> T + Sync + Send,
    write: impl Fn(&mut T, usize, Span, Rows) + Sync,
) {
    use rayon::prelude::*;
    let w = c.size().0 as usize;
    // The tiles of a band lie side by side, so each row of the band is handed out from left to right.
    parts.sort_unstable();
    let area: i32 = parts.iter().map(|(_, r)| (r.2 - r.0 + 1) * (r.3 - r.1 + 1)).sum();
    let picture = c.open(&parts.iter().map(|p| p.1).collect::<Vec<_>>());
    let mut rows: Vec<Rows> = parts.iter().map(|(_, r)| Vec::with_capacity((r.3 - r.1 + 1) as usize)).collect();
    let mut left = 0;
    for (ty, band) in picture.chunks_mut(w * TILE as usize).enumerate() {
        let here = left..left + parts[left..].iter().take_while(|(_, r)| r.1 / TILE == ty as i32).count();
        left = here.end;
        if here.is_empty() {
            continue;
        }
        for (y, mut row) in band.chunks_mut(w).enumerate().map(|(y, row)| (ty as i32 * TILE + y as i32, row)) {
            let mut x = 0;
            for k in here.clone() {
                let r = parts[k].1;
                if (r.1..=r.3).contains(&y) {
                    let (mine, rest) = std::mem::take(&mut row)[(r.0 - x) as usize..].split_at_mut((r.2 - r.0 + 1) as usize);
                    rows[k].push(mine);
                    (row, x) = (rest, r.2 + 1);
                }
            }
        }
    }
    let jobs: Vec<_> = parts.into_iter().zip(rows).collect();
    if (area as usize) < PARALLEL_AREA {
        jobs.into_iter().for_each(|((t, r), rows)| write(own, t, r, rows));
    } else {
        jobs.into_par_iter().for_each_init(more, |own, ((t, r), rows)| write(own, t, r, rows));
    }
}

/// What a stroke lays down (the "Paints with" setting): the brush colour, the brush and second colours in a dither
/// pattern, or a copy of another part of the picture (Clone, and Heal, which shifts the copy's colour to match the
/// colour around where it lands). Every kind keeps the engine's tip, grain, pressure and tilt: they shape how much of
/// it goes down at each pixel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Paints {
    Colour,
    Dither,
    Clone,
    Heal,
    /// Runs a filter (the "filter_kind" setting) where the stroke passes.
    Filter,
}

impl Paints {
    pub fn of(b: &Brush) -> Paints {
        Paints::with(&b.vals)
    }
    /// `of` for a brush's settings alone.
    pub fn with(v: &Vals) -> Paints {
        match v.pick(key::PAINTS) {
            super::engines::PAINTS_DITHER => Paints::Dither,
            2 => Paints::Clone,
            3 => Paints::Heal,
            super::engines::PAINTS_FILTER => Paints::Filter,
            _ => Paints::Colour,
        }
    }
    /// Whether the stroke copies the picture, and so needs a `Source`.
    pub fn copies(self) -> bool {
        matches!(self, Paints::Clone | Paints::Heal)
    }
}

/// Where a Clone or Heal stroke copies from: `off` is added to a pixel's place to find the one copied, and `all` is
/// every layer as it showed when the stroke began (None copies the layer itself as it was then, so a stroke never
/// copies its own paint).
#[derive(Clone)]
pub struct Source {
    pub off: (i32, i32),
    pub all: Option<std::sync::Arc<Flat>>,
}

/// The 4 x 4 ordered-dither matrix, and its threshold (0 to 1) at a pixel.
pub const BAYER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
#[inline]
pub fn bayer_t(x: i32, y: i32) -> f32 {
    (BAYER[((y & 3) * 4 + (x & 3)) as usize] as f32 + 0.5) / 16.0
}

/// Whether the dither pattern `pat` (the "dither_pat" setting) puts the brush colour at (x, y); the second colour
/// goes everywhere else. `density` (0 to 1) is the Bayer pattern's share of brush colour.
pub fn dither_main(pat: usize, density: f32, x: i32, y: i32) -> bool {
    match pat {
        1 => bayer_t(x, y) < density,
        2 => y & 1 == 0,
        3 => x & 1 == 0,
        _ => (x + y) & 1 == 0,
    }
}

/// How far around a pixel the Healing brush looks for the colour to match: a quarter of the tip, so the copy keeps
/// its fine texture while its overall colour follows the place it lands.
fn heal_reach(b: &Brush) -> usize {
    ((b.num(key::SIZE) * 0.25).round() as usize).clamp(2, HEAL_MOST)
}
const HEAL_MOST: usize = 32;

/// The copied pixel `p` with its colour moved by the difference between the colour around where it lands (`here`)
/// and around where it came from (`there`), both blurred and premultiplied (0 to 1).
pub fn healed(p: [u8; 4], here: [f32; 4], there: [f32; 4]) -> [u8; 4] {
    if p[3] == 0 || here[3] < 0.01 || there[3] < 0.01 {
        return p;
    }
    let c: [u8; 3] = std::array::from_fn(|k| {
        let shift = (here[k] / here[3] - there[k] / there[3]) * 255.0;
        (p[k] as f32 + shift).round().clamp(0.0, 255.0) as u8
    });
    [c[0], c[1], c[2], p[3]]
}

/// A rectangle (x, y, w, h) the stroke stays inside, such as a selection.
pub type Clip = Option<[i32; 4]>;

/// A hand moving this fast (logical pixels on screen per second) counts as full speed for brushes that follow it.
pub const FAST_HAND: f32 = 1800.0;
/// The speed a stroke has before it hears the hand's: at rest.
const AT_REST: f32 = 0.05;

#[derive(Clone, Copy)]
struct Cell {
    base: [u8; 4],
    px: Px,
}

/// What the copies of one stroke share (Paint's mirror and wrap copies): one random seed, so they match, and one
/// map of touched pixels, so where copies overlap they paint as one stroke and redrawing one never undoes another.
#[derive(Clone)]
pub struct Group(std::sync::Arc<std::sync::Mutex<Shared>>);

struct Shared {
    seed: u32,
    cells: Grid,
    /// Where stamps were laid that the picture does not show yet (`Stroke::show_laid`).
    laid: Vec<Span>,
    tail: Option<Tail>,
    /// Tiles taken out of the paint, to copy into again: new memory for every frame's tail is what costs.
    spare: Vec<Tile>,
    /// What a copying, blurring or filtering brush brings in, worked out once per block (`Brings`).
    brought: std::collections::HashMap<Block, Brought>,
    /// What a filter brush's filter needs to know of the whole picture, from before the stroke.
    whole: Option<std::sync::Arc<super::engines::Whole>>,
}

/// The tails of a stroke's copies shown last (`Stroke::lay_tail`), so they can be taken out again.
struct Tail {
    /// The tiles under them, as they were without them.
    kept: std::collections::HashMap<usize, Option<Tile>>,
    bounds: Option<Span>,
    at: Vec<Span>,
}

impl Drop for Shared {
    fn drop(&mut self) {
        super::engines::drop_spares();
    }
}

impl Shared {
    /// Copies `tiles` before a tail is laid on them. The tail of a mirrored copy may lie on another's: what was there
    /// before both is what counts.
    fn keep(&mut self, mut tiles: Vec<usize>) {
        use rayon::prelude::*;
        let Some(tail) = &mut self.tail else { return };
        tiles.sort_unstable();
        tiles.dedup();
        tiles.retain(|t| !tail.kept.contains_key(t));
        let used: Vec<_> = tiles.iter().map(|t| self.cells.tiles[*t].as_ref().map(|_| self.spare.pop().unwrap_or_else(new_tile))).collect();
        let cells = &self.cells;
        tail.kept.par_extend(tiles.into_par_iter().zip(used).map(|(t, copy)| {
            let copy = copy.zip(cells.tiles[t].as_ref()).map(|(mut copy, tile)| {
                copy.copy_from_slice(tile);
                copy
            });
            (t, copy)
        }));
    }

    /// Takes the tails out again, before anything else is laid or the paint is read. A pixel only they reached goes
    /// back to the picture at once and is forgotten, as wet edges run into every pixel the stroke knows.
    fn drop_tail(&mut self, c: &mut dyn Canvas) {
        let Some(tail) = self.tail.take() else { return };
        let mut with: std::collections::HashMap<usize, Tile> = Default::default();
        for (t, kept) in tail.kept {
            with.extend(std::mem::replace(&mut self.cells.tiles[t], kept).map(|tile| (t, tile)));
        }
        let cells = &self.cells;
        let all = tail.at.iter().copied().reduce(union);
        let parts = with.keys().filter_map(|t| Some((*t, overlap(cells.tile_area(*t), all?)?))).collect();
        write_tiles(
            c,
            parts,
            &mut (),
            || (),
            |_, t, r, mut rows| {
                let (area, kept) = (cells.tile_area(t), cells.tiles[t].as_ref());
                for (y, row) in (r.1..=r.3).zip(&mut rows) {
                    for (x, px) in (r.0..=r.2).zip(row.iter_mut()) {
                        let i = ((y - area.1) * TILE + x - area.0) as usize;
                        if let (Some(cell), None) = (with[&t][i], kept.and_then(|k| k[i])) {
                            *px = cell.base;
                        }
                    }
                }
            },
        );
        // No more than one tail's tiles are kept to use again.
        self.spare = with.into_values().collect();
        self.cells.bounds = tail.bounds;
        self.laid.extend(tail.at);
    }
}

impl Group {
    pub fn new() -> Group {
        use std::sync::atomic::{AtomicU32, Ordering};
        static N: AtomicU32 = AtomicU32::new(0);
        let seed = N.fetch_add(1, Ordering::Relaxed);
        Group(std::sync::Arc::new(std::sync::Mutex::new(Shared {
            seed,
            cells: Grid::default(),
            laid: vec![],
            tail: None,
            spare: vec![],
            brought: Default::default(),
            whole: None,
        })))
    }
    fn with<R>(&self, f: impl FnOnce(&mut Shared) -> R) -> R {
        let mut g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut g)
    }
}
impl Default for Group {
    fn default() -> Self {
        Group::new()
    }
}

pub struct Stroke {
    brush: Brush,
    pics: std::sync::Arc<Pics>,
    look: Look,
    erase: bool,
    keep_alpha: bool,
    /// The numbers the stroke blends in over what is under it (the canvas's setting, card 238).
    space: BlendSpace,
    fin: Finish,
    /// Set when the brush mixes like paint (the "mixing" setting): its colour mixes with what is under it.
    mixer: Option<Mixer>,
    group: Group,
    planner: Planner,
    /// The steadied points so far, to draw the stroke again once its length is known.
    points: Vec<Pt>,
    /// How many pieces between `points` are drawn: a piece waits for the point after it (see `plan_curve`).
    drawn: usize,
    /// The last pen point as it came, before the stabilizer.
    pointer: Pt,
    /// The first point the next pieces may bend through: a sharp corner (`corner`) cuts the curve there.
    knot: usize,
    /// Where the steadied pen is.
    pub pen: (f32, f32),
    /// How the pen leans (tilt 0 upright to 1 flat, direction in radians), for brushes that follow tilt (QA-0145).
    lean: (f32, f32),
    /// How fast the hand moves, 0 at rest to 1 at `FAST_HAND`, for brushes that follow speed.
    pace: f32,
    /// The pen's barrel rotation (a turn, 0 to 1) and tangential pressure (0 to 1); a mouse reports neither.
    barrel: (f32, f32),
    /// The vanishing point the Perspective sensor measures from, when the picture has one.
    vanish: Option<(f32, f32)>,
    /// What the stabilizer needs to remember between pen points.
    stab: Stab,
    /// When the stroke began, for the Time sensor.
    began: std::time::Instant,
    /// When a resting pen last added paint (Build-up airbrush).
    last_rest: std::time::Instant,
    started: bool,
    /// What a wet brush that samples all layers looks at, flattened when the stroke began.
    sample: Option<std::sync::Arc<Flat>>,
    /// The canvas's paper texture, which the stamps catch on (QA-0206).
    paper: Option<engine::Paper>,
    /// Impasto lighting, when the brush has thick paint (QA-0208).
    relief: Option<engine::Relief>,
    /// Watercolour granulation, 0 to 1.
    granulate: f32,
    paints: Paints,
    /// Where a Clone or Heal stroke copies from; without one it lays the brush colour.
    source: Option<Source>,
    /// Whether the brush colour and the second colour are transparent, for Dither, which erases where they are.
    clear: [bool; 2],
}

/// A curved piece between two pen points is drawn as straight bits about this many pixels long, at most CURVE_PIECES.
const CURVE_STEP: f32 = 2.0;
const CURVE_PIECES: usize = 128;

/// The point at `t` (0 at `p1`, 1 at `p2`) on the centripetal Catmull-Rom curve through p0..p3 (Barry and Goldman's
/// form): each knot step is the square root of the distance between the points.
fn catmull_rom(p0: Pt, p1: Pt, p2: Pt, p3: Pt, t: f32) -> (f32, f32) {
    let knot = |a: Pt, b: Pt| (a.x - b.x).hypot(a.y - b.y).sqrt().max(1e-3);
    let (t1, t2, t3) = {
        let t1 = knot(p0, p1);
        let t2 = t1 + knot(p1, p2);
        (t1, t2, t2 + knot(p2, p3))
    };
    let u = t1 + (t2 - t1) * t;
    let mix = |a: (f32, f32), b: (f32, f32), ta: f32, tb: f32| {
        let (wa, wb) = ((tb - u) / (tb - ta), (u - ta) / (tb - ta));
        (a.0 * wa + b.0 * wb, a.1 * wa + b.1 * wb)
    };
    let (q0, q1, q2, q3) = ((p0.x, p0.y), (p1.x, p1.y), (p2.x, p2.y), (p3.x, p3.y));
    let a1 = mix(q0, q1, 0.0, t1);
    let a2 = mix(q1, q2, t1, t2);
    let a3 = mix(q2, q3, t2, t3);
    let b1 = mix(a1, a2, 0.0, t2);
    let b2 = mix(a2, a3, t1, t3);
    mix(b1, b2, t1, t2)
}

/// Areas of at least this many pixels are shown on every core, a tile at a time.
const PARALLEL_AREA: usize = 128 * 128;

/// Below this lean (about 4°) the pen's direction is too unsteady to follow.
const STEADY_TILT: f32 = 0.05;

/// The stabilizer's memory (`Stroke::steadied`).
struct Stab {
    /// The last pen points as they came, newest last (Average).
    tail: Vec<(f32, f32)>,
    /// How fast the Dyna weight moves, in pixels per second.
    vel: (f32, f32),
    /// When the weight was last moved.
    at: std::time::Instant,
}
/// Pen points Average looks back over at most.
const STAB_TAIL: usize = 25;
/// How far from a vanishing point the Perspective sensor reaches half its value, in canvas pixels.
const PERSP_REACH: f32 = 300.0;
/// Dyna moves its weight in steps of this many seconds, so the spring is steady whatever the pen's rate.
const DYNA_STEP: f32 = 1.0 / 240.0;

impl Stroke {
    /// `colour` paints, `second` is the other colour (for brushes that mix towards it).
    pub fn new(brush: &Brush, at: (f32, f32), colour: [u8; 3], second: [u8; 3], erase: bool, keep_alpha: bool, group: &Group) -> Stroke {
        let f = |c: [u8; 3]| c.map(|v| v as f32 / 255.0);
        let seed = group.with(|g| g.seed);
        Stroke {
            brush: brush.clone(),
            pics: pictures(brush),
            look: Look { main: f(colour), second: f(second), bg: 3 },
            erase,
            keep_alpha,
            space: BlendSpace::default(),
            fin: Finish::new(brush),
            mixer: pigment_mixing(brush).then(Mixer::default),
            group: group.clone(),
            planner: Planner::new(brush, 1.0, seed, None, usize::MAX),
            points: vec![],
            drawn: 0,
            pointer: Pt::default(),
            knot: 0,
            pen: at,
            lean: (0.0, 0.0),
            pace: AT_REST,
            barrel: (1.0, 1.0),
            vanish: None,
            stab: Stab { tail: vec![], vel: (0.0, 0.0), at: std::time::Instant::now() },
            began: std::time::Instant::now(),
            last_rest: std::time::Instant::now(),
            started: false,
            sample: None,
            paper: None,
            relief: engine::Relief::new(brush),
            granulate: engine::granulation(brush),
            // An erasing stroke only lifts paint: it neither dithers nor copies, whatever the brush says.
            paints: if erase { Paints::Colour } else { Paints::of(brush) },
            source: None,
            clear: [false; 2],
        }
    }

    /// Blends in `space` from now on (the canvas's blending setting).
    pub fn blend_in(&mut self, space: BlendSpace) {
        self.space = space;
    }

    /// Makes a Clone or Heal brush copy from `source`.
    pub fn copy_from(&mut self, source: Source) {
        self.source = Some(source);
    }

    /// Marks the brush colour and the second colour as transparent: a Dither stroke erases where the pattern puts one.
    pub fn clear_colours(&mut self, main: bool, second: bool) {
        self.clear = [main, second];
    }

    /// Makes a wet brush look at `flat` (every visible layer) instead of the layer it paints on.
    pub fn sample_from(&mut self, flat: std::sync::Arc<Flat>) {
        self.sample = Some(flat);
    }

    /// Makes the stamps catch on a paper texture fixed to the canvas.
    pub fn on_paper(&mut self, paper: engine::Paper) {
        self.paper = Some(paper);
    }

    /// Whether the brush wants the picture flattened (a wet brush set to sample all layers).
    pub fn wants_flat(brush: &Brush) -> bool {
        brush.on(key::WET_ON) && brush.on(key::WET_ALL)
    }

    /// Whether the paint on the bristles goes on to the next stroke (a wet brush that is not cleaned).
    pub fn keeps_paint(brush: &Brush) -> bool {
        brush.on(key::WET_ON) && !brush.on(key::WET_CLEAN)
    }

    /// Starts from the paint a last stroke left on the brush. Call before the first dab.
    pub fn resume(&mut self, c: Carry) {
        self.planner.resume(c);
    }

    /// The paint on the bristles now.
    pub fn carried(&self) -> Option<Carry> {
        self.planner.carried()
    }

    /// How the pen leans from now on: `tilt` 0 upright to 1 flat, `az` which way, in radians. A mouse stays upright.
    pub fn lean(&mut self, tilt: f32, az: f32) {
        // Near upright the direction comes from tilt readings of a degree or two, so it jumps by quarter turns:
        // the last direction is kept there, or a tip that follows it would spin.
        let az = if tilt < STEADY_TILT { self.lean.1 } else { az };
        self.lean = (tilt.clamp(0.0, 1.0), az);
    }

    /// The pen's barrel rotation (a turn, 0 to 1) and tangential pressure (0 to 1) from now on; None keeps what a
    /// mouse has: no rotation and the full wheel.
    pub fn barrel(&mut self, rot: Option<f32>, tang: Option<f32>) {
        self.barrel = (rot.map_or(1.0, |r| r.rem_euclid(1.0)), tang.unwrap_or(1.0).clamp(0.0, 1.0));
    }

    /// Where the picture's vanishing point is, for the Perspective sensor; None means there is none (the sensor then
    /// stays at its full value).
    pub fn vanish(&mut self, at: Option<(f32, f32)>) {
        self.vanish = at;
    }

    /// The Perspective sensor at a point: 0 on the vanishing point, closing on 1 far from it.
    fn persp_at(&self, x: f32, y: f32) -> f32 {
        self.vanish.map_or(1.0, |(vx, vy)| {
            let d = (x - vx).hypot(y - vy);
            d / (d + PERSP_REACH)
        })
    }

    /// Where the steadied pen goes for the pen point `raw`, in the brush's stabilizer mode. Nothing changes while
    /// Stabilization is 0.
    fn steadied(&mut self, raw: (f32, f32)) -> (f32, f32) {
        let b = &self.brush;
        let amount = (b.num(key::STABILIZE) / 100.0).clamp(0.0, 0.95);
        let mode = b.pick(key::STAB_MODE);
        if amount <= 0.0 {
            self.stab.vel = (0.0, 0.0);
            self.stab.tail.clear();
            self.stab.at = std::time::Instant::now();
            return raw;
        }
        let pen = self.pen;
        match mode {
            // The mean of the last pen points: a longer look back as Stabilization rises.
            1 => {
                let tail = &mut self.stab.tail;
                tail.push(raw);
                if tail.len() > STAB_TAIL {
                    tail.remove(0);
                }
                let n = ((1.0 + amount * (STAB_TAIL - 1) as f32).round() as usize).clamp(1, tail.len());
                let last = &tail[tail.len() - n..];
                let sum = last.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0, a.1 + p.1));
                (sum.0 / n as f32, sum.1 / n as f32)
            }
            // The brush is dragged on a string of fixed length: it moves only when the pen pulls it tight.
            2 => {
                let string = b.num(key::STAB_RADIUS).max(0.0);
                let (dx, dy) = (raw.0 - pen.0, raw.1 - pen.1);
                let d = dx.hypot(dy);
                if d <= string || d < 1e-4 {
                    pen
                } else {
                    let pull = (d - string) / d;
                    (pen.0 + dx * pull, pen.1 + dy * pull)
                }
            }
            // A weight on a spring towards the pen (Krita's Dynamic brush): Mass sets how slow it is to follow,
            // Drag how much it overshoots before it settles.
            3 => {
                let mass = b.num(key::STAB_MASS) / 100.0;
                let drag = b.num(key::STAB_DRAG) / 100.0;
                let omega = 1.0 / (0.01 + 0.25 * mass);
                let damping = 2.0 * omega * (0.3 + drag);
                let mut left = self.stab.at.elapsed().as_secs_f32().clamp(0.001, 0.05);
                self.stab.at = std::time::Instant::now();
                let (mut at, mut v) = (pen, self.stab.vel);
                while left > 0.0 {
                    let h = left.min(DYNA_STEP);
                    v.0 += (omega * omega * (raw.0 - at.0) - damping * v.0) * h;
                    v.1 += (omega * omega * (raw.1 - at.1) - damping * v.1) * h;
                    at = (at.0 + v.0 * h, at.1 + v.1 * h);
                    left -= h;
                }
                self.stab.vel = v;
                at
            }
            // The pen follows part of the way each point.
            _ => {
                let follow = 1.0 - amount;
                (pen.0 + (raw.0 - pen.0) * follow, pen.1 + (raw.1 - pen.1) * follow)
            }
        }
    }

    /// How fast the hand moves from now on, in logical pixels on screen per second (`ui::pointer::Pointer::speed`).
    /// It is the hand's speed, not the canvas's: zoom and a slow frame do not change it.
    pub fn pace(&mut self, on_screen: f32) {
        self.pace = (on_screen / FAST_HAND).clamp(AT_REST, 1.0);
    }

    /// A stamp where the pen is: the stroke's first, or one more where the pen rests.
    pub fn dab(&mut self, c: &mut dyn Canvas, at: (f32, f32), pressure: f32, clip: Clip) {
        let p = Pt {
            x: at.0,
            y: at.1,
            p: pressure.clamp(0.0, 1.0),
            tilt: self.lean.0,
            az: self.lean.1,
            speed: self.pace,
            time: self.began.elapsed().as_secs_f32(),
            rot: self.barrel.0,
            tang: self.barrel.1,
            persp: self.persp_at(at.0, at.1),
            ..Pt::default()
        };
        self.pen = at;
        self.group.with(|g| g.drop_tail(c));
        if !self.started {
            self.started = true;
            self.pointer = p;
            self.began = std::time::Instant::now();
            self.points.push(p);
            self.walk(c, p, p, clip);
            self.show_laid(c);
            return;
        }
        // A pen held in place stamps where it is: the piece that led there is drawn first.
        self.flush(c, clip);
        let group = self.group.clone();
        let sample = self.sample.clone();
        let dabs = group.with(|g| {
            let mut dabs = vec![];
            let under = |x: f32, y: f32| under_at(&g.cells, c, sample.as_deref(), x, y);
            self.planner.stamp_at(&self.brush, &self.look, p, &under, &mut dabs);
            dabs
        });
        self.lay(c, &dabs, clip);
        self.show_laid(c);
    }

    /// Called while the pen is down and still: with Build-up (airbrush) on it adds a stamp where the pen is every
    /// Airbrush rate. Returns whether the brush airbrushes, so the caller keeps asking.
    pub fn rest(&mut self, c: &mut dyn Canvas, pressure: f32, clip: Clip) -> bool {
        if !self.started || !self.brush.on(key::BUILD_UP) {
            return false;
        }
        let gap = std::time::Duration::from_millis(self.brush.num(key::AIRBRUSH_RATE).max(10.0) as u64);
        if self.last_rest.elapsed() >= gap {
            self.last_rest = std::time::Instant::now();
            self.dab(c, self.pen, pressure, clip);
        }
        true
    }

    /// The pen moved, and the picture shows it. `steady` false skips the steadying, for the first and last points.
    pub fn move_to(&mut self, c: &mut dyn Canvas, to: (f32, f32), pressure: f32, clip: Clip, steady: bool) {
        self.follow(c, to, pressure, clip, steady);
        self.show_frame(c, clip);
    }

    /// `move_to` without drawing it yet: a frame takes in every pen point it got, then calls `show_frame` once.
    pub fn follow(&mut self, c: &mut dyn Canvas, to: (f32, f32), pressure: f32, clip: Clip, steady: bool) {
        if !self.started {
            self.dab(c, to, pressure, clip);
            return;
        }
        self.group.with(|g| g.drop_tail(c));
        // A moving pen is not resting: the airbrush waits a whole rate after the last move.
        self.last_rest = std::time::Instant::now();
        let pointer = to;
        let to = if steady {
            self.steadied(to)
        } else {
            self.stab.vel = (0.0, 0.0);
            self.stab.tail.clear();
            self.stab.at = std::time::Instant::now();
            to
        };
        self.pen = to;
        if self.points.is_empty() {
            return;
        }
        let p = Pt {
            x: to.0,
            y: to.1,
            p: pressure.clamp(0.0, 1.0),
            tilt: self.lean.0,
            az: self.lean.1,
            speed: self.pace,
            time: self.began.elapsed().as_secs_f32(),
            rot: self.barrel.0,
            tang: self.barrel.1,
            persp: self.persp_at(to.0, to.1),
            ..Pt::default()
        };
        self.points.push(p);
        self.pointer = Pt { x: pointer.0, y: pointer.1, ..p };
    }

    /// Draws every piece whose next point is known, so it can bend towards it, all in one go: a pen or mouse sends
    /// several points a frame, and each alone is too little work to share between the cores.
    /// Mirrored copies that cross take turns piece by piece, so the paint does not depend on what came in which frame.
    fn draw_together(copies: &mut [&mut Stroke], c: &dyn Canvas, clip: Clip) {
        let known = |s: &Stroke| s.points.len().saturating_sub(2);
        let mut dabs = vec![];
        if let [s] = copies {
            dabs = s.plan_curves(c, known(s));
        } else {
            while copies.iter().any(|s| s.drawn < known(s)) {
                for s in copies.iter_mut() {
                    dabs.append(&mut s.plan_curves(c, known(s).min(s.drawn + 1)));
                }
            }
        }
        if let Some(s) = copies.first_mut() {
            s.lay(c, &dabs, clip);
        }
    }

    /// Draws the pieces still waiting for a next point, ending them straight towards the pen.
    fn flush(&mut self, c: &mut dyn Canvas, clip: Clip) {
        self.group.with(|g| g.drop_tail(c));
        let dabs = self.plan_curves(c, self.points.len().saturating_sub(1));
        self.lay(c, &dabs, clip);
    }

    /// The stroke turns sharply at the pen's point: the curve does not round it (a snapped rectangle's corners).
    pub fn corner(&mut self, c: &mut dyn Canvas, clip: Clip) {
        self.flush(c, clip);
        self.show_laid(c);
        self.knot = self.points.len().saturating_sub(1);
    }

    /// Lays what lifting the pen now would add: the piece that waits for its next point, and the way from the steadied
    /// pen to the pointer. Without it the paint trails the pointer with every brush. It is a guess, so the paint under it
    /// is kept and comes back before the next stamp.
    fn lay_tail(&mut self, c: &dyn Canvas, clip: Clip) {
        let (planner, settled, drawn) = (self.planner.clone(), self.points.len(), self.drawn);
        if self.points.last().is_some_and(|p| (p.x, p.y) != (self.pointer.x, self.pointer.y)) {
            self.points.push(self.pointer);
        }
        let dabs = self.plan_curves(c, self.points.len().saturating_sub(1));
        self.points.truncate(settled);
        self.drawn = drawn;
        self.planner = planner;
        let shown = self.group.with(|g| {
            let (w, h) = c.size();
            g.cells.fit(w, h);
            let reach = engine::stamp_reach(&self.brush);
            g.keep(dabs.iter().flat_map(|d| g.cells.reached(reach(d), d)).collect());
            std::mem::take(&mut g.laid)
        });
        self.lay(c, &dabs, clip);
        self.group.with(|g| {
            if let Some(tail) = &mut g.tail {
                tail.at.extend_from_slice(&g.laid);
            }
            g.laid.extend(shown);
        });
    }

    /// Plans the pieces not drawn yet, up to point `end`, as curves through the points around them (centripetal
    /// Catmull-Rom), not straight lines: a pen sends a point every few milliseconds, so a quick curve was drawn as a
    /// polygon with visible corners. Centripetal knots never loop or overshoot at a sharp turn.
    fn plan_curves(&mut self, c: &dyn Canvas, end: usize) -> Vec<engine::Dab> {
        let mut dabs = vec![];
        let group = self.group.clone();
        let sample = self.sample.clone();
        group.with(|g| {
            let under = |x: f32, y: f32| under_at(&g.cells, c, sample.as_deref(), x, y);
            while self.drawn < end {
                self.plan_curve(self.drawn, &under, &mut dabs);
                self.drawn += 1;
            }
            self.planner.lay_hairs(&self.brush, &under, &mut dabs);
        });
        dabs
    }

    /// The piece from point `i` to `i + 1`, but for the hairs of a bristle brush (`Planner::lay_hairs`).
    fn plan_curve(&mut self, i: usize, under: &engine::Under, dabs: &mut Vec<engine::Dab>) {
        let (p1, p2) = (self.points[i], self.points[i + 1]);
        let mirror = |a: Pt, b: Pt| Pt { x: 2.0 * a.x - b.x, y: 2.0 * a.y - b.y, ..a };
        let p0 = if i > self.knot { self.points[i - 1] } else { mirror(p1, p2) };
        let p3 = self.points.get(i + 2).copied().unwrap_or_else(|| mirror(p2, p1));
        let chord = (p2.x - p1.x).hypot(p2.y - p1.y);
        // Pieces of about CURVE_STEP pixels: short enough that the straight bits between them do not show.
        let k = ((chord / CURVE_STEP).ceil() as usize).clamp(1, CURVE_PIECES);
        let mut from = p1;
        for j in 1..=k {
            let t = j as f32 / k as f32;
            let (x, y) = if j == k { (p2.x, p2.y) } else { catmull_rom(p0, p1, p2, p3, t) };
            let m = |a: f32, b: f32| a + (b - a) * t;
            let to = Pt {
                x,
                y,
                p: m(p1.p, p2.p),
                tilt: m(p1.tilt, p2.tilt),
                az: p1.az + crate::util::geom::short_turn(p2.az - p1.az) * t,
                speed: m(p1.speed, p2.speed),
                time: m(p1.time, p2.time),
                rot: (p1.rot + crate::util::geom::short_turn((p2.rot - p1.rot) * std::f32::consts::TAU) / std::f32::consts::TAU * t)
                    .rem_euclid(1.0),
                tang: m(p1.tang, p2.tang),
                persp: m(p1.persp, p2.persp),
                ..Pt::default()
            };
            self.planner.walk_on(&self.brush, &self.look, from, to, under, dabs);
            from = to;
        }
    }

    /// The pen lifted: adds wet edges and lets a watercolour bleed into dry paper. The stroke is never drawn again
    /// here (QA-0167): what the pen drew stays as it was, so taper end and running out of paint use the length the
    /// stroke has so far.
    pub fn finish(&mut self, c: &mut dyn Canvas, clip: Clip) {
        self.finish_on(c, clip, &mut Damp::default(), 0.0);
    }

    /// `finish`, on paper that earlier strokes may have left wet: a bleeding stroke runs further into it, and wets
    /// it in turn until its "Stays wet" time is up. `now` is in seconds, on the same clock as earlier strokes.
    pub fn finish_on(&mut self, c: &mut dyn Canvas, clip: Clip, damp: &mut Damp, now: f64) {
        Stroke::finish_together(&mut [self], c, clip, damp, now);
    }

    /// `finish_on` for the copies of one stroke (one `Group`): each lays its last piece before the paint they share
    /// bleeds, once for all of them.
    pub fn finish_together(copies: &mut [&mut Stroke], c: &mut dyn Canvas, clip: Clip, damp: &mut Damp, now: f64) {
        if let Some(s) = copies.first() {
            s.group.with(|g| g.drop_tail(c));
        }
        Stroke::draw_together(copies, c, clip);
        for s in copies.iter_mut() {
            // The last piece waited for a point after it; there is none now.
            s.flush(c, clip);
            s.tap(c, clip);
        }
        let Some(s) = copies.first_mut() else { return };
        let bled = s.bleed(c, clip, damp, now);
        if (bled || engine::has_edges(&s.brush, true))
            && let Some(r) = s.bounds()
        {
            s.group.with(|g| g.laid.clear());
            s.show(c, &[r], true);
        } else {
            s.show_laid(c);
        }
    }

    /// The pen lifted: a stroke that went nowhere leaves one whole stamp (`Planner::tap`).
    fn tap(&mut self, c: &mut dyn Canvas, clip: Clip) {
        let (group, sample) = (self.group.clone(), self.sample.clone());
        let dabs = group.with(|g| {
            let mut dabs = vec![];
            let under = |x: f32, y: f32| under_at(&g.cells, c, sample.as_deref(), x, y);
            self.planner.tap(&self.brush, &self.look, &under, &mut dabs);
            dabs
        });
        if !dabs.is_empty() {
            self.lay(c, &dabs, clip);
        }
    }

    /// Watercolour bleed (QA-0208): the stroke's paint runs out past its edge, further into wet paper. The
    /// copies of a stroke share their paint, so one of them bleeds it all. True when it changed the stroke.
    fn bleed(&mut self, c: &dyn Canvas, clip: Clip, damp: &mut Damp, now: f64) -> bool {
        let reach = engine::bleed_reach(&self.brush);
        if self.erase || reach < 0.5 {
            return false;
        }
        let Some(r) = self.bounds() else { return false };
        let (cw, ch) = c.size();
        let pad = (reach * engine::WET_REACH).ceil() as i32 * 2 + 2;
        let (x0, y0, x1, y1) = ((r.0 - pad).max(0), (r.1 - pad).max(0), (r.2 + pad).min(cw - 1), (r.3 + pad).min(ch - 1));
        if x0 > x1 || y0 > y1 {
            return false;
        }
        let (w, h) = ((x1 - x0 + 1) as usize, (y1 - y0 + 1) as usize);
        let at = |i: usize| (x0 + (i % w) as i32, y0 + (i / w) as i32);
        let (mut a, mut col) = (vec![0.0f32; w * h], vec![[0.0f32; 3]; w * h]);
        self.group.with(|g| {
            for i in 0..w * h {
                if let Some(cell) = {
                    let (x, y) = at(i);
                    g.cells.get(x, y)
                } {
                    (a[i], col[i]) = (cell.px.a, cell.px.c);
                }
            }
        });
        let wet: Vec<f32> = (0..w * h).map(at).map(|(x, y)| damp.wet(x, y, now)).collect();
        let tex = self.texture();
        let rough: Vec<f32> = (0..w * h).map(at).map(|(x, y)| tex.height(x as f32 + 0.5, y as f32 + 0.5)).collect();
        let was = a.clone();
        let changed = engine::bleed(&mut a, &mut col, w, h, reach, &wet, &rough);
        if changed {
            self.group.with(|g| {
                let mut store = Cells { cells: &mut g.cells, canvas: c, clip };
                for i in 0..w * h {
                    if a[i] <= was[i] {
                        continue;
                    }
                    let (x, y) = at(i);
                    // `get` makes the cell (outside a selection it refuses).
                    if let Some(px) = store.get(x as usize, y as usize) {
                        store.set(x as usize, y as usize, Px { a: a[i], c: col[i], ..px });
                    }
                }
            });
        }
        damp.add(x0, y0, w, h, &a, now, self.brush.num(key::WET_TIME));
        changed
    }

    /// The paper the paint settles into: the canvas's, or the built-in paper grain when the canvas has none.
    fn texture(&self) -> engine::Paper {
        self.paper.clone().unwrap_or_else(|| engine::Paper::builtin(super::tips::GRAINS[0], 1.0, 0.0))
    }

    fn walk(&mut self, c: &mut dyn Canvas, a: Pt, z: Pt, clip: Clip) {
        let group = self.group.clone();
        let sample = self.sample.clone();
        let dabs = group.with(|g| {
            let mut dabs = vec![];
            let under = |x: f32, y: f32| under_at(&g.cells, c, sample.as_deref(), x, y);
            self.planner.walk(&self.brush, &self.look, a, z, &under, &mut dabs);
            dabs
        });
        self.lay(c, &dabs, clip);
    }

    /// Paints the stamps into the stroke; `show_laid` shows them.
    fn lay(&mut self, c: &dyn Canvas, dabs: &[engine::Dab], clip: Clip) {
        if dabs.is_empty() {
            return;
        }
        self.group.with(|g| {
            let (w, h) = c.size();
            g.cells.fit(w, h);
            let touched = if worth_sharing(&self.brush, dabs) {
                self.lay_tiles(&mut g.cells, c, dabs, clip)
            } else {
                let mut store = Cells { cells: &mut g.cells, canvas: c, clip };
                engine::paint_on(&self.brush, &self.pics, self.paper.as_ref(), &mut store, dabs)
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
    fn lay_tiles(&self, cells: &mut Grid, canvas: &dyn Canvas, dabs: &[engine::Dab], clip: Clip) -> Vec<Span> {
        let reach = engine::stamp_reach(&self.brush);
        let on = |d: &engine::Dab| overlap(around(reach(d), d), (0, 0, cells.w - 1, cells.h - 1));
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
            engine::paint_on(&self.brush, &self.pics, self.paper.as_ref(), store, dabs)
        };
        let mut changed: Vec<Span> = vec![];
        for (x0, y0, x1, y1) in cells.on_parts(rows, parts, canvas, clip, lay).into_iter().flatten().flatten() {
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

    /// Draws and shows the points `follow` took in since the last time and, up to the pen, the piece that is still a
    /// guess (`lay_tail`).
    pub fn show_frame(&mut self, c: &mut dyn Canvas, clip: Clip) {
        Stroke::show_together(&mut [self], c, clip);
    }

    /// `show_frame` for the copies of one stroke (one `Group`), whose tails are laid and taken out together.
    pub fn show_together(copies: &mut [&mut Stroke], c: &mut dyn Canvas, clip: Clip) {
        if copies.is_empty() {
            return;
        }
        Stroke::draw_together(copies, c, clip);
        let first = &copies[0];
        // Tails stand until something else is laid: a frame without a new pen point keeps them.
        let missing = first.group.with(|g| {
            let bounds = g.cells.bounds;
            let missing = g.tail.is_none();
            g.tail.get_or_insert_with(|| Tail { kept: Default::default(), bounds, at: vec![] });
            missing
        });
        if missing {
            copies.iter_mut().for_each(|s| s.lay_tail(c, clip));
        }
        // They share what was laid, so one of them shows it all.
        copies[0].show_laid(c);
    }

    /// Shows what was laid since the last time.
    fn show_laid(&mut self, c: &mut dyn Canvas) {
        let laid = self.group.with(|g| std::mem::take(&mut g.laid));
        if !laid.is_empty() {
            self.show(c, &laid, false);
        }
    }

    /// Every pixel the stroke touched, as (x0, y0, x1, y1) inclusive.
    fn bounds(&self) -> Option<Span> {
        self.group.with(|g| g.cells.bounds)
    }

    /// Writes the stroke over what was under it, in the rectangles `laid`. A wet edge or impasto light changes with the
    /// paint around it: then the whole box is written, and as far around it as that reaches. Other brushes write each
    /// pixel by itself, tile by tile on every core, so a long quick stroke does not go over the empty box around it.
    /// Boxes apart from each other (mirrored copies share their paint) are written apart for the same reason.
    fn show(&mut self, c: &mut dyn Canvas, laid: &[Span], done: bool) {
        let b = &self.brush;
        let edges = engine::has_edges(b, done);
        let pad = if edges { engine::edge_reach(b) } else { 0 };
        // Impasto lights a pixel from its neighbours two pixels away (a one-pixel blur, then the slope).
        let pad = if self.relief.is_some() { pad + 2 } else { pad };
        if pad == 0 {
            return self.show_box(c, laid, edges, 0);
        }
        for near in clusters(laid, pad) {
            self.show_box(c, &[near], edges, pad);
        }
    }

    /// `show` for the box around `laid` and `pad` pixels further.
    fn show_box(&mut self, c: &mut dyn Canvas, laid: &[Span], edges: bool, pad: i32) {
        let (cw, ch) = c.size();
        let Some(all) = laid.iter().copied().reduce(union).and_then(|r| overlap(r, (0, 0, cw - 1, ch - 1))) else { return };
        let filters = super::engines::filters().filter(|_| self.paints == Paints::Filter);
        let known = filters.map(|f| self.whole_picture(&*c, f));
        let brings = Brings::of(&self.brush, self.paints, self.source.as_ref(), filters.zip(known.as_deref()));
        // Without Paint's filters registered a filter brush lays nothing (not its colour).
        if self.paints == Paints::Filter && brings.is_none() {
            return;
        }
        let whole = (0, 0, cw - 1, ch - 1);
        let grown = |p: i32| overlap((all.0 - p, all.1 - p, all.2 + p, all.3 + p), whole);
        let tex = (self.granulate > 0.0).then(|| self.texture());
        let mut mixer = self.mixer.take();
        self.group.with(|g| {
            use rayon::prelude::*;
            let Some(written) = grown(pad) else { return };
            let tiles: Vec<(usize, Span)> =
                g.cells.tiles_in(written).filter(|(_, r)| pad > 0 || laid.iter().any(|l| overlap(*l, *r).is_some())).collect();
            if let Some(brings) = &brings {
                let missing: std::collections::BTreeSet<Block> =
                    tiles.iter().map(|t| block(t.1)).filter(|b| !g.brought.contains_key(b)).collect();
                let cells = &g.cells;
                let missing: Vec<Block> = missing.into_iter().collect();
                let made: Vec<_> = missing.into_par_iter().map(|b| (b, brings.bring(cells, &*c, block_area(b, (cw, ch))))).collect();
                g.brought.extend(made);
            }
            // The blur reads a ring twice as wide as it writes, so the written pixels see every neighbour it needs.
            let around = grown(pad * 2).filter(|_| pad > 0).map(|r| self.around(&g.cells, r, edges));
            let row = Row { stroke: self, cells: &g.cells, brought: &g.brought, around: around.as_ref(), tex: tex.as_ref() };
            // Each core mixes with its own Mixer, which only keeps answers.
            let mixing = mixer.is_some();
            let more = || mixing.then(Mixer::default);
            write_tiles(c, tiles, &mut mixer, more, |mixer, t, r, rows| row.tile(t, r, rows, mixer.as_mut()));
        });
        self.mixer = mixer;
    }

    /// What filter `f` needs to know of the picture as it was before the stroke.
    fn whole_picture(&self, c: &dyn Canvas, f: &super::engines::Filters) -> std::sync::Arc<super::engines::Whole> {
        /// About how many pixels the colours are picked from.
        const SAMPLED: f32 = 40_000.0;
        let b = &self.brush;
        self.group.with(|g| {
            let (w, h) = c.size();
            let cells = &g.cells;
            let sample = || {
                let step = ((w as f32 * h as f32 / SAMPLED).sqrt().ceil() as usize).max(1);
                let before = |x: i32, y: i32| cells.get(x, y).map_or_else(|| c.get(x, y), |cell| cell.base);
                (0..h).step_by(step).flat_map(|y| (0..w).step_by(step).map(move |x| (x, y))).map(|(x, y)| before(x, y)).collect()
            };
            let made = || {
                let colours = (f.colours)(b.pick(key::FILTER_KIND), b.num(key::FILTER_AMOUNT) / 100.0, &sample);
                super::engines::Whole { size: [w, h], colours }.into()
            };
            g.whole.get_or_insert_with(made).clone()
        })
    }

    /// The wet edges and light of the paint in `r`, for brushes that have them.
    fn around(&self, cells: &Grid, r: Span, edges: bool) -> Around {
        use rayon::prelude::*;
        let (w, h) = ((r.2 - r.0 + 1) as usize, (r.3 - r.1 + 1) as usize);
        let mut a = vec![0.0f32; w * h];
        a.par_chunks_mut(w).enumerate().with_min_len(engine::ROWS_A_CORE).for_each(|(y, row)| {
            for (x, v) in row.iter_mut().enumerate() {
                if let Some(cell) = cells.get(r.0 + x as i32, r.1 + y as i32) {
                    *v = self.fin.dual(cell.px.a, cell.px.dual);
                }
            }
        });
        let dark = if edges { engine::edges(&self.brush, &mut a, w, h, 1.0) } else { vec![0.0; a.len()] };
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

/// What a blurring, filtering or copying brush puts down instead of its colour. It only depends on the picture as it was
/// when the stroke began, so each block of it is worked out once a stroke, not again on every pen move.
enum Brings<'a> {
    Blur(usize),
    Filter(usize, f32, &'static super::engines::Filters, &'a super::engines::Whole),
    Copy(&'a Source, Option<usize>),
}
/// A block's worth of it, in rows of the block's own width.
enum Brought {
    /// Premultiplied, 0 to 1; the stroke moves the picture towards it.
    Towards(Vec<[f32; 4]>),
    /// Straight colour, painted over the picture.
    Over(Vec<[u8; 4]>),
}

/// Which `BLOCK` x `BLOCK` block of the canvas, across and down. Bigger than the stroke's tiles, because a blur reads a
/// margin around what it works out, and small pieces would read most of it again and again.
type Block = (i32, i32);
const BLOCK: i32 = TILE * 2;
/// The block that the part `r` of one tile lies in.
fn block(r: Span) -> Block {
    (r.0 / BLOCK, r.1 / BLOCK)
}
/// The canvas pixels of a block.
fn block_area((x, y): Block, (w, h): (i32, i32)) -> Span {
    (x * BLOCK, y * BLOCK, ((x + 1) * BLOCK).min(w) - 1, ((y + 1) * BLOCK).min(h) - 1)
}

impl<'a> Brings<'a> {
    fn of(
        b: &Brush,
        paints: Paints,
        source: Option<&'a Source>,
        filter: Option<(&'static super::engines::Filters, &'a super::engines::Whole)>,
    ) -> Option<Brings<'a>> {
        if let Some(r) = engine::blur_radius(b) {
            return Some(Brings::Blur(r));
        }
        match paints {
            Paints::Filter => {
                filter.map(|(f, whole)| Brings::Filter(b.pick(key::FILTER_KIND), b.num(key::FILTER_AMOUNT) / 100.0, f, whole))
            }
            Paints::Clone => source.map(|s| Brings::Copy(s, None)),
            Paints::Heal => source.map(|s| Brings::Copy(s, Some(heal_reach(b)))),
            _ => None,
        }
    }

    /// What it brings to the canvas pixels in `area`.
    fn bring(&self, cells: &Grid, c: &dyn Canvas, area: Span) -> Brought {
        let (cw, ch) = c.size();
        // Two box passes reach twice the radius.
        let reach = match self {
            Brings::Blur(r) => *r as i32 * 2,
            Brings::Filter(kind, amount, f, _) => (f.reach)(*kind, *amount) * 2,
            Brings::Copy(_, heal) => heal.map_or(0, |r| r as i32 * 2),
        };
        let r = overlap((area.0 - reach, area.1 - reach, area.2 + reach, area.3 + reach), (0, 0, cw - 1, ch - 1)).unwrap_or(area);
        let (w, h) = ((r.2 - r.0 + 1) as usize, (r.3 - r.1 + 1) as usize);
        let before = |x: i32, y: i32| cells.get(x, y).map_or_else(|| c.get(x, y), |cell| cell.base);
        let read = |f: &dyn Fn(i32, i32) -> [u8; 4]| -> Vec<[u8; 4]> {
            (0..w * h).map(|i| f(r.0 + (i % w) as i32, r.1 + (i / w) as i32)).collect()
        };
        match self {
            Brings::Blur(radius) => Brought::Towards(cut_out(&engine::blur_pixels(&read(&before), w, h, *radius), w, r, area)),
            Brings::Filter(kind, amount, f, whole) => {
                let done: Vec<[f32; 4]> = (f.run)(*kind, *amount, &read(&before), w, h, [r.0, r.1], whole)
                    .iter()
                    .map(|p| {
                        let a = p[3] as f32 / 255.0;
                        [p[0] as f32 / 255.0 * a, p[1] as f32 / 255.0 * a, p[2] as f32 / 255.0 * a, a]
                    })
                    .collect();
                Brought::Towards(cut_out(&done, w, r, area))
            }
            Brings::Copy(s, heal) => {
                let seen = |x: i32, y: i32| s.all.as_ref().map_or_else(|| before(x, y), |f| f.at(x, y));
                let copied = read(&|x, y| {
                    let (x, y) = (x + s.off.0, y + s.off.1);
                    if x < 0 || y < 0 || x >= cw || y >= ch { [0; 4] } else { seen(x, y) }
                });
                let done = match heal {
                    None => copied,
                    Some(radius) => {
                        let here = engine::blur_pixels(&read(&seen), w, h, *radius);
                        let there = engine::blur_pixels(&copied, w, h, *radius);
                        copied.iter().enumerate().map(|(i, &p)| healed(p, here[i], there[i])).collect()
                    }
                };
                Brought::Over(cut_out(&done, w, r, area))
            }
        }
    }
}

/// The part `area` of `px`, the pixels of `from` in rows of `w`.
fn cut_out<T: Copy>(px: &[T], w: usize, from: Span, area: Span) -> Vec<T> {
    let (x, n) = ((area.0 - from.0) as usize, (area.2 - area.0 + 1) as usize);
    (area.1..=area.3).flat_map(|y| px[(y - from.1) as usize * w + x..][..n].iter().copied()).collect()
}

/// What a stroke pixel is written from (`Stroke::show`).
struct Row<'a> {
    stroke: &'a Stroke,
    cells: &'a Grid,
    brought: &'a std::collections::HashMap<Block, Brought>,
    around: Option<&'a Around>,
    tex: Option<&'a engine::Paper>,
}
impl Row<'_> {
    /// Shows tile `t` in `rows`, the picture's pixels in `r`, a part of it.
    fn tile(&self, t: usize, r: Span, mut rows: Rows, mut mixer: Option<&mut Mixer>) {
        let s = self.stroke;
        let Some(tile) = &self.cells.tiles[t] else { return };
        let area = self.cells.tile_area(t);
        let brought = self.brought.get(&block(area));
        let from = block_area(block(area), (self.cells.w, self.cells.h));
        let dither = (s.paints == Paints::Dither).then(|| (s.brush.pick(key::DITHER_PAT), s.brush.num(key::DITHER_DENSITY) / 100.0));
        for (y, row) in (r.1..=r.3).zip(&mut rows) {
            let line = &tile[((y - area.1) * TILE) as usize..][..TILE as usize];
            for (x, px) in (r.0..=r.2).zip(row.iter_mut()) {
                let Some(cell) = &line[(x - area.0) as usize] else { continue };
                if cell.px.whole {
                    *px = whole(cell.px);
                    continue;
                }
                let near = self.around.map(|n| (n, (y - n.y) as usize * n.w + (x - n.x) as usize));
                let mut al = near.map_or_else(|| s.fin.dual(cell.px.a, cell.px.dual), |(n, i)| n.cover[i]).clamp(0.0, 1.0);
                if let Some(tex) = self.tex {
                    al = engine::settle(al, s.granulate, tex.height(x as f32 + 0.5, y as f32 + 0.5));
                }
                let i = ((y - from.1) * (from.2 - from.0 + 1) + x - from.0) as usize;
                match brought {
                    Some(Brought::Towards(to)) => {
                        *px = softened(cell.base, to[i], al);
                        continue;
                    }
                    Some(Brought::Over(copied)) => {
                        let [r, g, b, a] = copied[i];
                        *px = over(cell.base, [r, g, b], al * a as f32 / 255.0, s.keep_alpha, s.space);
                        continue;
                    }
                    None => {}
                }
                let mut col = engine::colour(&cell.px, near.map_or(0.0, |(n, i)| n.dark[i]));
                if let Some((pat, density)) = dither {
                    let main = dither_main(pat, density, x, y);
                    if s.clear[usize::from(!main)] {
                        *px = erased(cell.base, al);
                        continue;
                    }
                    if !main {
                        col = s.look.second;
                    }
                }
                if let Some((n, i)) = near
                    && let Some(shade) = &n.shade
                {
                    col = engine::lit(col, shade[i]);
                }
                *px = onto(cell.base, col, al, s.fin.blend, s.erase, s.keep_alpha, s.space, mixer.as_deref_mut());
            }
        }
    }
}

/// Stamps that cover at least this many pixels together are laid on every core.
const PARALLEL_LAY: f32 = 96.0 * 96.0;

/// Whether laying the stamps tile by tile on every core pays, and is allowed: a smearing brush reads the pixels around.
fn worth_sharing(b: &Brush, dabs: &[engine::Dab]) -> bool {
    let work: f32 = dabs.iter().map(|d| (2.0 * d.r + 2.0) * (2.0 * d.r * d.round + 2.0)).sum();
    work >= PARALLEL_LAY && !engine::moves_pixels(b)
}

/// The brush's tip, grain and second tip, made once and kept for the next strokes: the built-in grains are
/// generated, which is too slow to do at every pen-down.
fn pictures(b: &Brush) -> std::sync::Arc<Pics> {
    use std::sync::{Arc, Mutex};
    const KEPT: usize = 8;
    static CACHE: Mutex<Vec<(String, Arc<Pics>)>> = Mutex::new(vec![]);
    let key = format!(
        "{:?}|{}|{}|{}|{:?}",
        b.pics.iter().map(|p| (&p.builtin, digest(&p.png), p.frames.iter().map(|f| digest(f)).collect::<Vec<_>>())).collect::<Vec<_>>(),
        b.vals.pick(key::TIP_KIND),
        b.vals.num(key::HARDNESS),
        b.vals.pick(key::TIP_MODE),
        (b.vals.num(key::TIP_SPIKES), b.vals.on(key::TIP_GAUSS))
    );
    let Ok(mut cache) = CACHE.lock() else { return Arc::new(Pics::of(b)) };
    if let Some(p) = cache.iter().find(|(k, _)| *k == key) {
        return p.1.clone();
    }
    let made = Arc::new(Pics::of(b));
    cache.insert(0, (key, made.clone()));
    cache.truncate(KEPT);
    made
}

fn digest(bytes: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

/// Whether the brush mixes its colour like paint.
pub fn pigment_mixing(b: &Brush) -> bool {
    b.pick(key::MIXING) == 1
}

/// The colour under a point before the stroke, for brushes that pick paint up.
fn under_at(cells: &Grid, c: &dyn Canvas, flat: Option<&Flat>, x: f32, y: f32) -> [f32; 4] {
    let (w, h) = c.size();
    let (x, y) = ((x.floor() as i32).clamp(0, (w - 1).max(0)), (y.floor() as i32).clamp(0, (h - 1).max(0)));
    let px = match flat {
        Some(f) => f.at(x, y),
        None => cells.get(x, y).map_or_else(|| c.get(x, y), |cell| cell.base),
    };
    // A clear pixel counts as white paper, like the Brushes module's previews; the fourth value is how much was there.
    let a = px[3] as f32 / 255.0;
    let [r, g, b] = [0, 1, 2].map(|k| px[k] as f32 / 255.0 * a + (1.0 - a));
    [r, g, b, a]
}

fn new_tile() -> Tile {
    vec![None; (TILE * TILE) as usize].into_boxed_slice()
}

fn inside(clip: Clip, x: i32, y: i32) -> bool {
    clip.is_none_or(|[cx, cy, cw, ch]| x >= cx && y >= cy && x < cx + cw && y < cy + ch)
}

/// What a smearing brush reads at a pixel, premultiplied: what one left there (`Px::whole`), else the picture as it was
/// before the stroke, as only smearing brushes read it back.
fn shown(cell: Option<&Cell>, under: impl Fn() -> [u8; 4]) -> [f32; 4] {
    if let Some(Cell { px, .. }) = cell.filter(|c| c.px.whole) {
        return [px.c[0], px.c[1], px.c[2], px.a];
    }
    let base = cell.map_or_else(under, |c| c.base);
    let a = base[3] as f32 / 255.0;
    let c = |k: usize| base[k] as f32 / 255.0 * a;
    [c(0), c(1), c(2), a]
}

/// One tile of the stroke, or some rows of it, laid by itself (`Grid::on_parts`).
struct OneTile<'a> {
    cells: &'a mut [Option<Cell>],
    area: Span,
    canvas: &'a dyn Canvas,
    clip: Clip,
    /// The pixels first reached now.
    bounds: Option<Span>,
    /// Whether a stamp made the paint here any different.
    changed: bool,
}
impl OneTile<'_> {
    #[inline]
    fn at(&self, x: usize, y: usize) -> usize {
        ((y as i32 - self.area.1) * TILE + x as i32 - self.area.0) as usize
    }
    /// The cell at (x, y), made when the stroke first reaches it. None where the stroke may not paint.
    #[inline]
    fn entry(&mut self, x: usize, y: usize) -> Option<&mut Cell> {
        let (px, py) = (x as i32, y as i32);
        if !inside(self.clip, px, py) {
            return None;
        }
        let i = self.at(x, y);
        let cell = &mut self.cells[i];
        if cell.is_none() {
            *cell = Some(Cell { base: self.canvas.get(px, py), px: Px::default() });
            // Wet edges run into it, even without paint of its own.
            self.changed = true;
            self.bounds = Some(self.bounds.map_or((px, py, px, py), |b| union(b, (px, py, px, py))));
        }
        cell.as_mut()
    }
}
impl Shown for OneTile<'_> {
    fn size(&self) -> (usize, usize) {
        let (w, h) = self.canvas.size();
        (w.max(0) as usize, h.max(0) as usize)
    }
    fn shown(&self, x: usize, y: usize) -> Option<[f32; 4]> {
        let (px, py) = (x as i32, y as i32);
        let cell = self.cells[self.at(x, y)].as_ref();
        inside(self.clip, px, py).then(|| shown(cell, || self.canvas.get(px, py)))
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
    fn get(&mut self, x: usize, y: usize) -> Option<Px> {
        self.entry(x, y).map(|c| c.px)
    }
    #[inline]
    fn set(&mut self, x: usize, y: usize, px: Px) {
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

struct Cells<'a> {
    cells: &'a mut Grid,
    canvas: &'a dyn Canvas,
    clip: Clip,
}
impl Shown for Cells<'_> {
    fn size(&self) -> (usize, usize) {
        let (w, h) = self.canvas.size();
        (w.max(0) as usize, h.max(0) as usize)
    }
    fn shown(&self, x: usize, y: usize) -> Option<[f32; 4]> {
        let (x, y) = (x as i32, y as i32);
        inside(self.clip, x, y).then(|| shown(self.cells.get(x, y), || self.canvas.get(x, y)))
    }
    fn shown_row(&self, x: usize, y: usize, out: &mut [[f32; 4]]) -> bool {
        let (left, y, asked) = (x as i32, y as i32, out.len());
        let (x0, x1) = self.clip.map_or((left, left + asked as i32), |c| (left.max(c[0]), (left + asked as i32).min(c[0] + c[2])));
        if x0 >= x1 || !inside(self.clip, x0, y) {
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
                        *out = shown(cell.as_ref(), || self.canvas.get(x, y));
                    }
                }
                None => (x..).zip(part.iter_mut()).for_each(|(x, out)| *out = shown(None, || self.canvas.get(x, y))),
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
    fn get(&mut self, x: usize, y: usize) -> Option<Px> {
        let (x, y) = (x as i32, y as i32);
        if !inside(self.clip, x, y) {
            return None;
        }
        let canvas = self.canvas;
        self.cells.entry(x, y, || canvas.get(x, y)).map(|c| c.px)
    }
    fn set(&mut self, x: usize, y: usize, px: Px) {
        if let Some(cell) = self.cells.get_mut(x as i32, y as i32) {
            cell.px = px;
        }
    }
    fn put_back(&mut self, lifted: &Lifted) {
        let Some(r) = lifted.changed().map(span) else { return };
        let tiles = self.cells.tiles_over(r).map(|t| ((t, 0), ())).collect();
        self.cells.on_parts(TILE, tiles, self.canvas, self.clip, |store, ()| store.put_back(lifted));
    }
}

/// A pixel a smearing brush moved here (premultiplied, 0 to 1), as straight 8-bit colour.
fn whole(px: Px) -> [u8; 4] {
    if px.a <= 0.0 {
        return [0; 4];
    }
    let c = px.c.map(|v| (v / px.a * 255.0).round().clamp(0.0, 255.0) as u8);
    [c[0], c[1], c[2], (px.a * 255.0).round().clamp(0.0, 255.0) as u8]
}

/// `under` moved towards `blurred` (premultiplied, 0 to 1) by `amount`.
fn softened(under: [u8; 4], blurred: [f32; 4], amount: f32) -> [u8; 4] {
    let t = amount.clamp(0.0, 1.0);
    let ua = under[3] as f32 / 255.0;
    let a = ua + (blurred[3] - ua) * t;
    if a <= 0.0 {
        return [0; 4];
    }
    let c: [u8; 3] = std::array::from_fn(|k| {
        let pre = under[k] as f32 / 255.0 * ua;
        ((pre + (blurred[k] - pre) * t) / a * 255.0).round().clamp(0.0, 255.0) as u8
    });
    [c[0], c[1], c[2], (a * 255.0).round() as u8]
}

/// One stroke pixel over what was under it: colour `col` at opacity `al`, in the brush's blend mode.
/// With a `mixer` and the Normal blend mode the colour mixes like paint instead of covering by opacity.
/// Blending happens in `space`; the pigment mixer keeps its own model.
#[allow(clippy::too_many_arguments)]
pub fn onto(
    under: [u8; 4],
    col: [f32; 3],
    al: f32,
    blend: usize,
    erase: bool,
    keep_alpha: bool,
    space: BlendSpace,
    mixer: Option<&mut Mixer>,
) -> [u8; 4] {
    if al <= 0.0 {
        return under;
    }
    if erase || blend == CLEAR {
        return erased(under, al);
    }
    let rgb = col.map(to_byte);
    if al >= 1.0 && blend == 0 && !keep_alpha {
        return [rgb[0], rgb[1], rgb[2], 255];
    }
    if blend == BEHIND {
        if keep_alpha {
            return under;
        }
        let stroke = [rgb[0], rgb[1], rgb[2], to_byte(al)];
        return over(stroke, [under[0], under[1], under[2]], under[3] as f32 / 255.0, false, space);
    }
    let ua = under[3] as f32 / 255.0;
    if let (Some(mixer), 0) = (mixer, blend) {
        // Over transparent pixels there is nothing to mix with: the paint goes down as it is.
        let m = mixer.over([under[0], under[1], under[2]], col, al);
        let rgb: [u8; 3] = std::array::from_fn(|k| to_byte(col[k] * (1.0 - ua) + m[k] * ua));
        let out = if keep_alpha { under[3] } else { to_byte(al + ua * (1.0 - al)) };
        return [rgb[0], rgb[1], rgb[2], out];
    }
    // Kept as working values until the final encode, so a blend in linear light is rounded to 8 bits only once.
    let (c, ub) = (col.map(|v| space.decode_f(v)), [0, 1, 2].map(|k| space.decode(under[k])));
    let made = engine::blend_rgb(blend, c, ub);
    let mixed = [0, 1, 2].map(|k| c[k] * (1.0 - ua) + made[k] * ua);
    over_working(under, mixed, al, keep_alpha, space)
}

/// `colour` at `alpha` over `under` (straight alpha), blended in `space`. `keep_alpha` keeps the pixel's own alpha.
pub fn over(under: [u8; 4], colour: [u8; 3], alpha: f32, keep_alpha: bool, space: BlendSpace) -> [u8; 4] {
    over_working(under, colour.map(|v| space.decode(v)), alpha, keep_alpha, space)
}

/// `over` with the colour already a working value of `space`.
fn over_working(under: [u8; 4], colour: [f32; 3], alpha: f32, keep_alpha: bool, space: BlendSpace) -> [u8; 4] {
    let da = under[3] as f32 / 255.0;
    let sa = alpha.clamp(0.0, 1.0);
    let u = [0, 1, 2].map(|k| space.decode(under[k]));
    if keep_alpha {
        let c = [0, 1, 2].map(|k| space.encode(u[k] + (colour[k] - u[k]) * sa));
        return [c[0], c[1], c[2], under[3]];
    }
    let out = sa + da * (1.0 - sa);
    if out <= 0.0 {
        return [0; 4];
    }
    let c = [0, 1, 2].map(|k| space.encode((colour[k] * sa + u[k] * da * (1.0 - sa)) / out));
    [c[0], c[1], c[2], to_byte(out)]
}

pub fn erased(under: [u8; 4], amount: f32) -> [u8; 4] {
    let a = (under[3] as f32 * (1.0 - amount.clamp(0.0, 1.0))).round() as u8;
    if a == 0 { [0; 4] } else { [under[0], under[1], under[2], a] }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/brush/live/tests.rs"]
mod tests;
