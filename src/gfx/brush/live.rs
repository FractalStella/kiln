//! A stroke painted live onto an RGBA picture, one pen move at a time (Paint). The stroke keeps what was under
//! every pixel it touched, so each stamp redraws those pixels from the original and nothing is painted twice.

use super::engine::{self, BEHIND, CLEAR, Finish, Look, Pics, Planner, Pt, Px, Store};
use super::model::Brush;
use super::wet::{Carry, Damp, Flat};
use crate::gfx::brush::settings::key;
use crate::gfx::pigment::Mixer;
use crate::util::color::BlendSpace;

/// The pixels a stroke touched, kept in 64 x 64 tiles that are made when first painted. A hash map (even with a
/// cheap hasher, QA-0213) was the biggest cost of a stroke: it is looked up for every pixel of every stamp and
/// twice more when the stroke is shown.
#[derive(Default)]
struct Grid {
    w: i32,
    h: i32,
    across: i32,
    tiles: Vec<Option<Box<[Option<Cell>]>>>,
    /// Every touched pixel, as (x0, y0, x1, y1) inclusive.
    bounds: Option<(i32, i32, i32, i32)>,
}

const TILE: i32 = 64;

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
    #[inline]
    fn get_mut(&mut self, x: i32, y: i32) -> Option<&mut Cell> {
        let (t, i) = self.slot(x, y)?;
        self.tiles[t].as_mut()?[i].as_mut()
    }
    /// The cell at (x, y), made from `base` when the stroke first reaches it. None outside the canvas.
    #[inline]
    fn entry(&mut self, x: i32, y: i32, base: impl FnOnce() -> [u8; 4]) -> Option<&mut Cell> {
        let (t, i) = self.slot(x, y)?;
        let tile = self.tiles[t].get_or_insert_with(|| vec![None; (TILE * TILE) as usize].into_boxed_slice());
        if tile[i].is_none() {
            tile[i] = Some(Cell { base: base(), px: Px::default() });
            self.bounds = Some(self.bounds.map_or((x, y, x, y), |(a, b, c, d)| (a.min(x), b.min(y), c.max(x), d.max(y))));
        }
        tile[i].as_mut()
    }
}

/// The picture a stroke paints on.
pub trait Canvas {
    fn size(&self) -> (i32, i32);
    fn get(&self, x: i32, y: i32) -> [u8; 4];
    fn put(&mut self, x: i32, y: i32, px: [u8; 4]);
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
        match b.pick(key::PAINTS) {
            1 => Paints::Dither,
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
}

impl Group {
    pub fn new() -> Group {
        use std::sync::atomic::{AtomicU32, Ordering};
        static N: AtomicU32 = AtomicU32::new(0);
        let seed = N.fetch_add(1, Ordering::Relaxed);
        Group(std::sync::Arc::new(std::sync::Mutex::new(Shared { seed, cells: Grid::default() })))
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
    /// How many pieces between `points` are drawn: a piece waits for the point after it (see `walk_curve`).
    drawn: usize,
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

/// Areas of at least this many pixels are shown on every core, `BAND` rows at a time.
const PARALLEL_AREA: usize = 128 * 128;
const BAND: usize = 16;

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
        if !self.started {
            self.started = true;
            self.began = std::time::Instant::now();
            self.points.push(p);
            self.walk(c, p, p, clip);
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

    /// The pen moved. `steady` false skips the steadying, for the first and last points.
    pub fn move_to(&mut self, c: &mut dyn Canvas, to: (f32, f32), pressure: f32, clip: Clip, steady: bool) {
        if !self.started {
            self.dab(c, to, pressure, clip);
            return;
        }
        // A moving pen is not resting: the airbrush waits a whole rate after the last move.
        self.last_rest = std::time::Instant::now();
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
        // A piece is drawn once the point after it is known, so it can bend towards it (one pen event late).
        while self.drawn + 2 < self.points.len() {
            self.walk_curve(c, self.drawn, clip);
            self.drawn += 1;
        }
    }

    /// Draws the pieces still waiting for a next point, ending them straight towards the pen.
    fn flush(&mut self, c: &mut dyn Canvas, clip: Clip) {
        while self.drawn + 1 < self.points.len() {
            self.walk_curve(c, self.drawn, clip);
            self.drawn += 1;
        }
    }

    /// The stroke turns sharply at the pen's point: the curve does not round it (a snapped rectangle's corners).
    pub fn corner(&mut self, c: &mut dyn Canvas, clip: Clip) {
        self.flush(c, clip);
        self.knot = self.points.len().saturating_sub(1);
    }

    /// Draws the piece from point `i` to `i + 1` as a curve through the points around it (centripetal Catmull-Rom),
    /// not a straight line: a pen sends a point every few milliseconds, so a quick curve was drawn as a polygon with
    /// visible corners. Centripetal knots never loop or overshoot at a sharp turn.
    fn walk_curve(&mut self, c: &mut dyn Canvas, i: usize, clip: Clip) {
        let (p1, p2) = (self.points[i], self.points[i + 1]);
        let mirror = |a: Pt, b: Pt| Pt { x: 2.0 * a.x - b.x, y: 2.0 * a.y - b.y, ..a };
        let p0 = if i > self.knot { self.points[i - 1] } else { mirror(p1, p2) };
        let p3 = self.points.get(i + 2).copied().unwrap_or_else(|| mirror(p2, p1));
        let chord = (p2.x - p1.x).hypot(p2.y - p1.y);
        // Pieces of about CURVE_STEP pixels: short enough that the straight bits between them do not show.
        let k = ((chord / CURVE_STEP).ceil() as usize).clamp(1, CURVE_PIECES);
        let mut from = p1;
        let mut dabs = vec![];
        let group = self.group.clone();
        let sample = self.sample.clone();
        group.with(|g| {
            let under = |x: f32, y: f32| under_at(&g.cells, c, sample.as_deref(), x, y);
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
                self.planner.walk(&self.brush, &self.look, from, to, &under, &mut dabs);
                from = to;
            }
        });
        self.lay(c, &dabs, clip);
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
            s.show(c, r, true);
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

    /// Paints the stamps and shows the pixels they changed.
    fn lay(&mut self, c: &mut dyn Canvas, dabs: &[engine::Dab], clip: Clip) {
        if dabs.is_empty() {
            return;
        }
        let touched = self.group.with(|g| {
            let mut store = Cells { cells: &mut g.cells, canvas: &*c, clip };
            engine::paint_on(&self.brush, &self.pics, self.paper.as_ref(), &mut store, dabs)
        });
        if let Some((x0, y0, x1, y1)) = touched {
            self.show(c, (x0 as i32, y0 as i32, x1 as i32, y1 as i32), false);
        }
    }

    /// Every pixel the stroke touched, as (x0, y0, x1, y1) inclusive.
    fn bounds(&self) -> Option<(i32, i32, i32, i32)> {
        self.group.with(|g| g.cells.bounds)
    }

    /// Writes the stroke over what was under it, in the rectangle `r` (inclusive) and as far around it as a wet
    /// edge reaches. With edges, the blur reads a ring twice as wide as it writes, so the written pixels see every
    /// neighbour the blur needs.
    fn show(&mut self, c: &mut dyn Canvas, r: (i32, i32, i32, i32), done: bool) {
        let b = &self.brush;
        let edges = engine::has_edges(b, done);
        let (cw, ch) = c.size();
        let pad = if edges { (b.num(key::WC_RANGE).max(b.num(key::SIZE) * 0.18) + b.num(key::WC_BLUR)).ceil() as i32 * 2 + 2 } else { 0 };
        // Impasto lights a pixel from its neighbours two pixels away (a one-pixel blur, then the slope).
        let pad = if self.relief.is_some() { pad.max(2) } else { pad };
        let blur = engine::blur_radius(b);
        let pad = blur.map_or(pad, |r| pad.max(r as i32));
        let source = self.source.as_ref().filter(|_| self.paints.copies());
        let heal = (source.is_some() && self.paints == Paints::Heal).then(|| heal_reach(b));
        // Two box passes reach twice the radius.
        let pad = heal.map_or(pad, |r| pad.max(r as i32 * 2));
        // A filter brush: the filter and how strong, and how far past its area it reads.
        let filter = (self.paints == Paints::Filter).then(|| (b.pick(key::FILTER_KIND), b.num(key::FILTER_AMOUNT) / 100.0));
        let hooks = super::engines::filters().filter(|_| filter.is_some());
        // Without Paint's filters registered a filter brush lays nothing (not its colour).
        if filter.is_some() && hooks.is_none() {
            return;
        }
        let pad = match (filter, hooks) {
            (Some((kind, amount)), Some(f)) => pad.max((f.reach)(kind, amount)),
            _ => pad,
        };
        let dither = (self.paints == Paints::Dither).then(|| (b.pick(key::DITHER_PAT), b.num(key::DITHER_DENSITY) / 100.0));
        let (second, clear) = (self.look.second, self.clear);
        let window = |p: i32| ((r.0 - p).max(0), (r.1 - p).max(0), (r.2 + p).min(cw - 1), (r.3 + p).min(ch - 1));
        let (x0, y0, x1, y1) = window(pad * 2);
        let (wx0, wy0, wx1, wy1) = window(pad);
        if x0 > x1 || y0 > y1 {
            return;
        }
        let (w, h) = ((x1 - x0 + 1) as usize, (y1 - y0 + 1) as usize);
        let at = |x: usize, y: usize| (x0 + x as i32, y0 + y as i32);
        let fin = &self.fin;
        let relief = self.relief.as_ref();
        let gran = self.granulate;
        let tex = (gran > 0.0).then(|| self.texture());
        let mixer = &mut self.mixer;
        let erase = self.erase;
        let keep_alpha = self.keep_alpha;
        let space = self.space;
        let out: Vec<(i32, i32, [u8; 4])> = self.group.with(|g| {
            let mut a = vec![0.0f32; w * h];
            for y in 0..h {
                for x in 0..w {
                    if let Some(cell) = {
                        let (px, py) = at(x, y);
                        g.cells.get(px, py)
                    } {
                        a[y * w + x] = fin.dual(cell.px.a, cell.px.dual);
                    }
                }
            }
            // The Blur brush softens the picture itself: each pixel moves towards the average of its neighbours.
            let soft = blur.map(|r| {
                let src: Vec<[u8; 4]> = (0..w * h)
                    .map(|i| {
                        let (px, py) = at(i % w, i / w);
                        g.cells.get(px, py).map_or_else(|| c.get(px, py), |cell| cell.base)
                    })
                    .collect();
                engine::blur_pixels(&src, w, h, r)
            });
            // The filter brush: the whole window filtered, as the picture was when the stroke began, premultiplied.
            let filtered: Option<Vec<[f32; 4]>> = match (filter, hooks) {
                (Some((kind, amount)), Some(f)) => {
                    let src: Vec<[u8; 4]> = (0..w * h)
                        .map(|i| {
                            let (px, py) = at(i % w, i / w);
                            g.cells.get(px, py).map_or_else(|| c.get(px, py), |cell| cell.base)
                        })
                        .collect();
                    let done = (f.run)(kind, amount, &src, w, h, [x0, y0]);
                    Some(
                        done.iter()
                            .map(|p| {
                                let a = p[3] as f32 / 255.0;
                                [p[0] as f32 / 255.0 * a, p[1] as f32 / 255.0 * a, p[2] as f32 / 255.0 * a, a]
                            })
                            .collect(),
                    )
                }
                _ => None,
            };
            // Clone and Heal: the copy for every pixel of the window, read as the picture was when the stroke began.
            let copied: Option<Vec<[u8; 4]>> = source.map(|s| {
                let before = |x: i32, y: i32| g.cells.get(x, y).map_or_else(|| c.get(x, y), |cell| cell.base);
                let from = |x: i32, y: i32| {
                    if x < 0 || y < 0 || x >= cw || y >= ch {
                        return [0; 4];
                    }
                    s.all.as_ref().map_or_else(|| before(x, y), |f| f.at(x, y))
                };
                let src: Vec<[u8; 4]> = (0..w * h)
                    .map(|i| {
                        let (px, py) = at(i % w, i / w);
                        from(px + s.off.0, py + s.off.1)
                    })
                    .collect();
                let Some(r) = heal else { return src };
                let here: Vec<[u8; 4]> = (0..w * h)
                    .map(|i| {
                        let (px, py) = at(i % w, i / w);
                        s.all.as_ref().map_or_else(|| before(px, py), |f| f.at(px, py))
                    })
                    .collect();
                let (here, there) = (engine::blur_pixels(&here, w, h, r), engine::blur_pixels(&src, w, h, r));
                src.iter().enumerate().map(|(i, &p)| healed(p, here[i], there[i])).collect()
            });
            let dark = if edges { engine::edges(b, &mut a, w, h, 1.0) } else { vec![0.0; a.len()] };
            let shade = relief.map(|r| r.shade(&a, w, h));
            let cells = &g.cells;
            let row = |y: usize, mut mixer: Option<&mut Mixer>, out: &mut Vec<(i32, i32, [u8; 4])>| {
                for x in 0..w {
                    let (px, py) = at(x, y);
                    if px < wx0 || px > wx1 || py < wy0 || py > wy1 {
                        continue;
                    }
                    let Some(cell) = cells.get(px, py) else { continue };
                    let i = y * w + x;
                    if cell.px.whole {
                        out.push((px, py, whole(cell.px)));
                        continue;
                    }
                    let mut al = a[i].clamp(0.0, 1.0);
                    if let Some(t) = &tex {
                        al = engine::settle(al, gran, t.height(px as f32 + 0.5, py as f32 + 0.5));
                    }
                    if let Some(soft) = &soft {
                        out.push((px, py, softened(cell.base, soft[i], al)));
                        continue;
                    }
                    if let Some(filtered) = &filtered {
                        out.push((px, py, softened(cell.base, filtered[i], al)));
                        continue;
                    }
                    if let Some(copied) = &copied {
                        let s = copied[i];
                        out.push((px, py, over(cell.base, [s[0], s[1], s[2]], al * s[3] as f32 / 255.0, keep_alpha, space)));
                        continue;
                    }
                    let mut col = engine::colour(&cell.px, dark[i]);
                    if let Some((pat, density)) = dither {
                        let main = dither_main(pat, density, px, py);
                        if clear[usize::from(!main)] {
                            out.push((px, py, erased(cell.base, al)));
                            continue;
                        }
                        if !main {
                            col = second;
                        }
                    }
                    if let Some(s) = &shade {
                        col = engine::lit(col, s[i]);
                    }
                    out.push((px, py, onto(cell.base, col, al, fin.blend, erase, keep_alpha, space, mixer.as_deref_mut())));
                }
            };
            // Big areas on every core, in bands of rows; each band mixes with its own Mixer, which only keeps answers.
            if w * h >= PARALLEL_AREA {
                use rayon::prelude::*;
                let mixing = mixer.is_some();
                (0..h.div_ceil(BAND))
                    .into_par_iter()
                    .map(|band| {
                        let mut out = vec![];
                        let mut own = mixing.then(Mixer::default);
                        for y in band * BAND..((band + 1) * BAND).min(h) {
                            row(y, own.as_mut(), &mut out);
                        }
                        out
                    })
                    .collect::<Vec<_>>()
                    .concat()
            } else {
                let mut out = vec![];
                for y in 0..h {
                    row(y, mixer.as_mut(), &mut out);
                }
                out
            }
        });
        for (x, y, v) in out {
            c.put(x, y, v);
        }
    }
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

struct Cells<'a> {
    cells: &'a mut Grid,
    canvas: &'a dyn Canvas,
    clip: Clip,
}
impl Store for Cells<'_> {
    fn size(&self) -> (usize, usize) {
        let (w, h) = self.canvas.size();
        (w.max(0) as usize, h.max(0) as usize)
    }
    fn get(&mut self, x: usize, y: usize) -> Option<Px> {
        let (x, y) = (x as i32, y as i32);
        if self.clip.is_some_and(|[cx, cy, cw, ch]| x < cx || y < cy || x >= cx + cw || y >= cy + ch) {
            return None;
        }
        let canvas = self.canvas;
        let (w, h) = canvas.size();
        self.cells.fit(w, h);
        self.cells.entry(x, y, || canvas.get(x, y)).map(|c| c.px)
    }
    fn set(&mut self, x: usize, y: usize, px: Px) {
        if let Some(cell) = self.cells.get_mut(x as i32, y as i32) {
            cell.px = px;
        }
    }
    fn shown(&mut self, x: usize, y: usize) -> Option<[f32; 4]> {
        self.get(x, y)?;
        let cell = self.cells.get(x as i32, y as i32)?;
        if cell.px.whole {
            return Some([cell.px.c[0], cell.px.c[1], cell.px.c[2], cell.px.a]);
        }
        // Only smearing brushes read the picture back, and they write whole pixels: anything else is the base.
        let a = cell.base[3] as f32 / 255.0;
        let c = |k: usize| cell.base[k] as f32 / 255.0 * a;
        Some([c(0), c(1), c(2), a])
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
    let rgb = col.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8);
    if blend == BEHIND {
        if keep_alpha {
            return under;
        }
        let stroke = [rgb[0], rgb[1], rgb[2], (al * 255.0).round() as u8];
        return over(stroke, [under[0], under[1], under[2]], under[3] as f32 / 255.0, false, space);
    }
    let ua = under[3] as f32 / 255.0;
    if let (Some(mixer), 0) = (mixer, blend) {
        // Over transparent pixels there is nothing to mix with: the paint goes down as it is.
        let m = mixer.over([under[0], under[1], under[2]], col, al);
        let rgb: [u8; 3] = std::array::from_fn(|k| ((col[k] * (1.0 - ua) + m[k] * ua) * 255.0).round().clamp(0.0, 255.0) as u8);
        let out = if keep_alpha { under[3] } else { ((al + ua * (1.0 - al)).clamp(0.0, 1.0) * 255.0).round() as u8 };
        return [rgb[0], rgb[1], rgb[2], out];
    }
    // Kept as working values until the final encode, so a blend in linear light is rounded to 8 bits only once.
    let mixed: [f32; 3] = std::array::from_fn(|k| {
        let (c, ub) = (space.decode_f(col[k]), space.decode(under[k]));
        c * (1.0 - ua) + engine::blend(blend, c, ub) * ua
    });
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
    [c[0], c[1], c[2], (out * 255.0).round() as u8]
}

pub fn erased(under: [u8; 4], amount: f32) -> [u8; 4] {
    let a = (under[3] as f32 * (1.0 - amount.clamp(0.0, 1.0))).round() as u8;
    if a == 0 { [0; 4] } else { [under[0], under[1], under[2], a] }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/brush/live/tests.rs"]
mod tests;
