use super::engines::bristle::{self, Hairs};
pub use super::engines::lifted::Area;
use super::engines::lifted::{self, CoverRow, Lifted, Room};
use super::engines::stroke::Other;
use super::engines::{Copied, Deform};
use super::model::Brush;
use super::settings::{
    DIR, DIST, Dyn, ELEV, FADE, FUZZ_STROKE, PERSP, PRESS, PRESS_IN, RAND, ROT, SENSORS, SPEED, TANG, TILT, TILT_DIR, TILT_X, TILT_Y, TIME,
};
use super::tips::{Mask, Mips, ceil, floor_rest};
pub use super::wet::Under;
use super::wet::{Carry, Wet};
use crate::gfx::brush::settings::key;
use crate::util::geom::short_turn;

#[derive(Clone, Copy, Debug)]
pub struct Pt {
    pub x: f32,
    pub y: f32,
    pub p: f32,
    pub tilt: f32,
    pub az: f32,
    pub speed: f32,
    /// Seconds since the stroke began (the Time sensor); 0 where the caller has no clock.
    pub time: f32,
    /// Worked out by the planner for each stamp: the most pressure so far (Pressure in), the length drawn in brush
    /// sizes (Distance, 0 to 1) and the stroke's one random number (Fuzzy stroke).
    pub pin: f32,
    pub dist: f32,
    pub fuzz: f32,
    /// The pen's barrel rotation (a turn, 0 to 1) and tangential pressure (the airbrush wheel, 0 to 1), and how far
    /// the point is from the stroke's vanishing point (0 at it, towards 1 far away; 1 where there is none).
    pub rot: f32,
    pub tang: f32,
    pub persp: f32,
}

impl Default for Pt {
    fn default() -> Pt {
        // A point with no reading of the pen's wheel or a vanishing point is at their full value, so a brush that
        // follows them is not dimmed by a mouse.
        Pt {
            x: 0.0,
            y: 0.0,
            p: 0.0,
            tilt: 0.0,
            az: 0.0,
            speed: 0.0,
            time: 0.0,
            pin: 0.0,
            dist: 0.0,
            fuzz: 0.0,
            rot: 1.0,
            tang: 1.0,
            persp: 1.0,
        }
    }
}

pub fn path(which: u8, w: f32, h: f32) -> Vec<Pt> {
    let band = h * 0.5;
    let cy = band * (which as f32 + 0.5);
    let n = 900;
    (0..=n)
        .map(|i| {
            let u = i as f32 / n as f32;
            let x = w * (0.07 + 0.86 * u);
            let y = cy + (u * std::f32::consts::TAU * 1.0).sin() * band * 0.22 * (1.0 - 0.3 * u);
            let speed = 0.25 + 0.6 * (u * std::f32::consts::PI).sin();
            if which == 0 {
                Pt { x, y, p: (u * std::f32::consts::PI).sin().powf(0.9), tilt: 0.0, az: 0.0, speed, time: u * 1.5, ..Pt::default() }
            } else {
                Pt { x, y, p: 0.65, tilt: u, az: std::f32::consts::FRAC_PI_4 * 3.0, speed, time: u * 1.5, ..Pt::default() }
            }
        })
        .collect()
}

#[derive(Clone, Copy, Debug)]
pub struct Dab {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    /// What one stamp lays down: the flow.
    pub alpha: f32,
    /// The most the stroke covers here (its opacity).
    pub cap: f32,
    pub angle: f32,
    pub round: f32,
    pub fx: bool,
    pub fy: bool,
    pub col: [f32; 3],
    /// The second colour, which gradient tips, textures and colour sources run towards.
    pub col2: [f32; 3],
    pub g: (f32, f32),
    /// How far the grain turns around `g` for this stamp (radians): the tip's angle when the grain turns with the
    /// tip, else 0.
    pub turn: f32,
    pub depth: f32,
    pub stroke: u8,
    pub dual: bool,
    /// The edge's hardness for this stamp, 0 to 1 (the Hardness setting through its dynamics).
    pub hard: f32,
    /// Picks this stamp's random rough edge and speckle, so each stamp breaks up differently.
    pub seed: u32,
    /// From this stamp back to the last one, in pixels: where a smearing brush reads the picture it pushes here.
    pub back: (f32, f32),
    /// Sharpness: the coverage (0 to 1) the tip is cut at, 0 for no cut, and how softly (0 to 1).
    pub sharp: f32,
    pub soft: f32,
    /// Which frame of an animated tip this stamp reads (taken modulo the frame count).
    pub frame: u32,
}

/// The stroke engines' random numbers (xorshift), from a seed, so a stroke drawn again comes out the same.
#[derive(Clone)]
pub(super) struct Rng(pub(super) u32);
impl Rng {
    pub(super) fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }
}

/// A random number 0..1 that only depends on its inputs, for patterns drawn the same every time a stamp is laid.
pub(super) fn hash01(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343) ^ (y as u32).wrapping_mul(0xD816_3841) ^ seed.wrapping_mul(0xCB1A_B31F);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5BD1_E995);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

/// How far a stamp's rough edge pushes out (above 0) or pulls in at the angle `a` (radians), -0.5..0.5 before
/// `amount`: two rings of smooth random bumps that close up around the tip, different for every `seed`.
fn rough_edge(a: f32, seed: u32) -> f32 {
    let ring = |lobes: i32, salt: u32| {
        let t = (a / std::f32::consts::TAU + 0.5) * lobes as f32;
        let (i, f) = super::tips::floor_rest(t);
        let f = f * f * (3.0 - 2.0 * f);
        // The last lobe runs into the first; `a` is never more than one turn, so no remainder is needed.
        let at = |k: i32| hash01(if k >= lobes { k - lobes } else { k }, 0, seed ^ salt);
        at(i) + (at(i + 1) - at(i)) * f - 0.5
    };
    ring(7, 0x51) * 0.7 + ring(29, 0xA3) * 0.3
}

/// How much bigger a rough edge can make a stamp, at full Rough edge.
const ROUGH_REACH: f32 = 0.3;
/// The highest bump of a rough edge, in pixels, that a stamp leaves out.
const UNSEEN_BUMP: f32 = 0.1;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    pub main: [f32; 3],
    pub second: [f32; 3],
    pub bg: u8,
}

pub fn background(bg: u8, x: f32, y: f32, w: f32, h: f32) -> [f32; 3] {
    match bg {
        1 => [0.11, 0.1, 0.1],
        2 => {
            let k = ((x / w * 5.0) as i32 + (y / h * 2.0) as i32 * 0) % 5;
            [[0.95, 0.83, 0.3], [0.33, 0.62, 0.86], [0.92, 0.42, 0.38], [0.45, 0.75, 0.48], [0.96, 0.95, 0.92]][k as usize]
        }
        _ => [0.965, 0.955, 0.94],
    }
}

pub(super) fn hsv_jitter(c: [f32; 3], dh: f32, ds: f32, dv: f32) -> [f32; 3] {
    let (r, g, b) = (c[0], c[1], c[2]);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    if dh == 0.0 && ds == 0.0 {
        // Only lighter or darker, as a bristle's hairs are: the same colour, scaled.
        let v = (mx + dv).clamp(0.0, 1.0);
        return if mx > 0.0 { c.map(|c| c * v / mx) } else { [v; 3] };
    }
    let d = mx - mn;
    let mut h = if d < 1e-5 {
        0.0
    } else if mx == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if mx == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    } / 6.0;
    let mut s = if mx > 0.0 { d / mx } else { 0.0 };
    let mut v = mx;
    h = (h + dh).rem_euclid(1.0);
    s = (s + ds).clamp(0.0, 1.0);
    v = (v + dv).clamp(0.0, 1.0);
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    match i as i32 % 6 {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}

pub fn pressure_size_factor(d: Dyn, p: f32) -> f32 {
    if d.src & PRESS == 0 {
        return 1.0;
    }
    d.min + (1.0 - d.min) * reversed(d, p).powf(d.curve.max(0.05))
}
/// A pen input (0 to 1) as the dynamic reads it: turned round when the dynamic is reversed (QA-0267).
fn reversed(d: Dyn, x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if d.reverse { 1.0 - x } else { x }
}
pub(super) fn dynf(d: Dyn, pt: &Pt, r: f32, idx: usize, fade: f32) -> f32 {
    let src = d.src;
    // Each input answers on its own curve (`Dyn::curve_of`), between the lowest value and 1.
    let k = |bit: u32, x: f32| d.min + (1.0 - d.min) * reversed(d, x).powf(d.curve_of(bit).max(0.05));
    let mut parts = [1.0f32; SENSORS];
    let mut n = 0;
    let mut put = |v: f32| {
        parts[n] = v;
        n += 1;
    };
    if src & PRESS != 0 {
        put(k(PRESS, pt.p));
    }
    if src & TILT != 0 {
        put(k(TILT, pt.tilt));
    }
    if src & SPEED != 0 {
        put(k(SPEED, 1.0 - pt.speed));
    }
    if src & FADE != 0 {
        // Reversed, the setting fades in over the steps instead of out.
        put(1.0 - (1.0 - d.min) * reversed(d, idx as f32 / fade.max(1.0)));
    }
    if src & RAND != 0 {
        put(1.0 - d.jitter * r);
    }
    if src & PRESS_IN != 0 {
        put(k(PRESS_IN, pt.pin));
    }
    if src & DIST != 0 {
        put(k(DIST, 1.0 - pt.dist));
    }
    if src & TIME != 0 {
        put(k(TIME, 1.0 - (pt.time / TIME_SPAN).min(1.0)));
    }
    if src & FUZZ_STROKE != 0 {
        put(1.0 - d.jitter * pt.fuzz);
    }
    // The lean as two numbers, each 0 to 1 with upright in the middle (a mouse leans nowhere).
    if src & TILT_X != 0 {
        put(k(TILT_X, 0.5 + 0.5 * pt.tilt * pt.az.cos()));
    }
    if src & TILT_Y != 0 {
        put(k(TILT_Y, 0.5 + 0.5 * pt.tilt * pt.az.sin()));
    }
    if src & TILT_DIR != 0 {
        put(k(TILT_DIR, pt.az.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU));
    }
    if src & ELEV != 0 {
        put(k(ELEV, 1.0 - pt.tilt));
    }
    if src & ROT != 0 {
        put(k(ROT, pt.rot));
    }
    if src & TANG != 0 {
        put(k(TANG, pt.tang));
    }
    if src & PERSP != 0 {
        put(k(PERSP, pt.persp));
    }
    combine(d.mix, &parts[..n])
}

/// The inputs of a dynamic as one value (`MIXES`); no input at all leaves the setting as it is.
fn combine(mix: u8, parts: &[f32]) -> f32 {
    let Some(&first) = parts.first() else { return 1.0 };
    let (hi, lo) = parts.iter().fold((first, first), |(h, l), &p| (h.max(p), l.min(p)));
    match mix {
        1 => parts.iter().sum::<f32>().min(1.0),
        2 => hi,
        3 => lo,
        4 => hi - lo,
        _ => parts.iter().product(),
    }
}

/// Seconds a stroke takes to run the Time sensor from its start to its end.
const TIME_SPAN: f32 = 3.0;

pub fn plan(b: &Brush, w: f32, h: f32, scale: f32, look: &Look) -> [Vec<Dab>; 2] {
    let mut made = plan_strokes(b, w, h, scale, look, &[path(0, w, h), path(1, w, h)]).into_iter();
    [made.next().unwrap_or_default(), made.next().unwrap_or_default()]
}

/// How far (in pixels) the stroke's direction takes to follow a new heading: it closes about two thirds of the turn
/// over this much line.
const DIR_SPAN: f32 = 6.0;

/// Most stamps a preview stroke gets, so a tiny spacing on a long stroke cannot stall the Brushes module.
const PREVIEW_DABS: usize = 6000;

pub fn plan_strokes(b: &Brush, w: f32, h: f32, scale: f32, look: &Look, strokes: &[Vec<Pt>]) -> Vec<Vec<Dab>> {
    let under = |x: f32, y: f32| {
        let [r, g, b] = background(look.bg, x, y, w, h);
        [r, g, b, 1.0]
    };
    strokes
        .iter()
        .enumerate()
        .map(|(number, pts)| {
            let mut out = vec![];
            if pts.is_empty() {
                return out;
            }
            let total = pts.windows(2).map(|p| (p[1].x - p[0].x).hypot(p[1].y - p[0].y)).sum::<f32>();
            let mut planner = Planner::new(b, scale, number as u32, Some(total), PREVIEW_DABS);
            planner.walk(b, look, pts[0], pts[0], &under, &mut out);
            for p in pts.windows(2) {
                planner.walk(b, look, p[0], p[1], &under, &mut out);
            }
            planner.tap(b, look, &under, &mut out);
            for d in &mut out {
                d.stroke = (number % 2) as u8;
            }
            out
        })
        .collect()
}

/// Lays stamps along a stroke, one piece of the line at a time, so the same code plans a finished stroke (the
/// Brushes module's previews) and a stroke still being drawn (Paint). Settings that need the stroke's whole length
/// (taper end, fall off, charge, colour pick-up) use the length once it is known; while drawing they guess it.
#[derive(Clone)]
pub struct Planner {
    rng: Rng,
    scale: f32,
    total: Option<f32>,
    most: usize,
    /// How far along the stroke the next stamp goes, and the length walked so far.
    at: f32,
    walked: f32,
    idx: usize,
    dual_at: f32,
    dir: f32,
    /// The direction the first stretch of the stroke took, which the tip keeps with Lock angle.
    locked: Option<f32>,
    /// The direction the tip has turned to so far, which Fan corners lets lag behind the line.
    fan_dir: Option<f32>,
    /// Whether `dir` has been set by a piece of line yet.
    has_dir: bool,
    stroke_rand: f32,
    stroke_jit: [f32; 3],
    wet: Option<Wet>,
    /// A bristle brush's hairs, the same for the whole stroke; none for other brushes.
    hairs: Hairs,
    /// The engine that draws the stroke in place of the stamps (Shape, Particles, Sketch), if one is on.
    other: Option<Other>,
    /// The stroke's seed, which with a stamp's number picks its rough edge and speckle without drawing a random
    /// number (other brushes keep their stamps).
    seed: u32,
    /// Where the last stamp went, for a smearing brush.
    last_xy: Option<(f32, f32)>,
    /// The most pressure so far in the stroke (Pressure in).
    p_in: f32,
    /// What the last stamp says of the gap to the next: the spacing dynamics' share, and how wide the tip is along the
    /// line (1 for a round or isotropic one).
    space_k: f32,
    reach: f32,
    /// Where the last stamps went, for the Curve engine's lines.
    trail: Vec<(f32, f32)>,
    /// Whether the stroke turned out to be a tap (`tap`), which has no ends to taper.
    tapped: bool,
    /// The stroke's first point with the firmest pressure so far, and how far the pen has been from it.
    start: Option<Pt>,
    far: f32,
    /// The first pieces of the line, kept while a tip that follows it waits for a heading (see `walk`); `going` once
    /// it has one.
    held: Vec<(Pt, Pt)>,
    going: bool,
}

/// A pen that lifts within this many pixels of where it landed made a tap, not a line.
const TAP_REACH: f32 = DIR_SPAN * 0.5;

/// From the seed of one of a stamp's tips to the next one's.
pub(super) const NEXT_SEED: u32 = 0x6D2B_79F5;

/// The most a bristle brush moves between stamps, as a share of one hair's width.
const HAIR_STEP: f32 = 0.35;

/// The size, in pixels, at which Auto spacing gives the same gap as plain spacing.
const AUTO_REF: f32 = 24.0;

impl Planner {
    /// `seed` picks the stroke's random numbers: mirrored copies of one stroke share it, so they match.
    pub fn new(b: &Brush, scale: f32, seed: u32, total: Option<f32>, most: usize) -> Planner {
        let mut rng = Rng(0x2545_F491 ^ seed.wrapping_add(1).wrapping_mul(0x9E37_79B9));
        let stroke_rand = rng.f();
        // Three draws that change nothing now: they keep every later random number, so saved brushes paint as before.
        for _ in 0..3 {
            rng.f();
        }
        let stroke_jit = [rng.f() - 0.5, rng.f() - 0.5, rng.f() - 0.5];
        let hairs = Hairs::new(b, &mut || rng.f());
        Planner {
            rng,
            scale,
            total,
            most,
            at: 0.0,
            walked: 0.0,
            idx: 0,
            dual_at: 0.0,
            dir: 0.0,
            has_dir: false,
            locked: None,
            fan_dir: None,
            stroke_rand,
            stroke_jit,
            wet: Wet::of(b),
            hairs,
            other: Other::of(b, seed),
            seed,
            last_xy: None,
            p_in: 0.0,
            space_k: 1.0,
            reach: 1.0,
            trail: vec![],
            tapped: false,
            start: None,
            far: 0.0,
            held: vec![],
            going: false,
        }
    }

    /// Lays the stamp of a tap: call it when the pen lifts. A pen that stayed within a hand's shake (`TAP_REACH`) of its
    /// first point has no direction and no ends to taper, so a tip that follows the line had laid nothing and a tapered
    /// brush only specks: it leaves one whole stamp. A bristle brush
    /// lays as many as a line does. Does nothing for a longer stroke, or where the first stamp was whole already.
    pub fn tap(&mut self, b: &Brush, look: &Look, under: &Under, out: &mut Vec<Dab>) {
        let waiting = self.waiting(b);
        let Some(pt) = self.start.filter(|_| self.far < TAP_REACH && !self.tapped) else { return };
        if self.other.is_some() {
            return;
        }
        self.tapped = true;
        // One stamp of thin hairs is a faint print: a line lays this many over each point, and so does a tap.
        let whole = if self.hairs.is_empty() { 1 } else { (1.0 / HAIR_STEP).round() as usize };
        // The stamp laid when the pen landed counts, unless a taper shrank it to a speck.
        let mut laid = usize::from(!waiting && b.num(key::TAPER_START) <= 0.0);
        if waiting {
            self.held.clear();
            // With its second tip's stamps, which nothing has laid yet either.
            self.advance(b, look, pt, pt, under, out);
            laid = 1;
        }
        for _ in laid..whole {
            self.stamp(b, look, pt, under, out);
        }
        self.lay_hairs(b, under, out);
    }

    /// Whether the tip follows the line and the line has no heading yet.
    fn waiting(&self, b: &Brush) -> bool {
        !self.going && self.other.is_none() && b.dynm(key::ANGLE_DYN).src & DIR != 0
    }

    /// Starts a wet brush from the paint a last stroke left on it (a brush that is not cleaned).
    pub fn resume(&mut self, c: Carry) {
        if let Some(w) = &mut self.wet {
            w.resume(c);
        }
    }

    /// The paint on a wet brush's bristles now.
    pub fn carried(&self) -> Option<Carry> {
        self.wet.as_ref().and_then(|w| w.carried())
    }

    /// Stamps for the piece of line from `a` to `z`; the first call gives `a == z` for the stroke's first stamp.
    /// `under` is the colour already under a point, for brushes that pick up paint.
    pub fn walk(&mut self, b: &Brush, look: &Look, a: Pt, z: Pt, under: &Under, out: &mut Vec<Dab>) {
        self.walk_on(b, look, a, z, under, out);
        self.lay_hairs(b, under, out);
    }

    /// The hairs of a bristle brush for every stamp since the last call. A line that comes in many short pieces calls
    /// `walk_on` for each and this once: together they are enough work to share between the cores.
    pub fn lay_hairs(&mut self, b: &Brush, under: &Under, out: &mut Vec<Dab>) {
        self.hairs.lay(b, under, out);
    }

    /// `walk`, without the hairs of a bristle brush yet (`lay_hairs`).
    pub fn walk_on(&mut self, b: &Brush, look: &Look, a: Pt, z: Pt, under: &Under, out: &mut Vec<Dab>) {
        let start = self.start.get_or_insert(a);
        start.p = start.p.max(z.p);
        let (sx, sy) = (start.x, start.y);
        self.far = self.far.max((z.x - sx).hypot(z.y - sy));
        // A tip that follows the line lays nothing until the pen is far enough from its first point to tell the heading
        // from the hand's shake (or lifts, see `tap`). Laid at once, the first stamp faced right whatever way the stroke
        // went, a spur on every flat brush's start.
        if self.waiting(b) {
            if a.x != z.x || a.y != z.y {
                self.held.push((a, z));
            }
            if self.far < TAP_REACH {
                return;
            }
            self.dir = (z.y - sy).atan2(z.x - sx);
            self.has_dir = true;
            for (a, z) in std::mem::take(&mut self.held) {
                self.advance(b, look, a, z, under, out);
            }
            return;
        }
        self.advance(b, look, a, z, under, out);
    }

    /// `walk`, once nothing holds the stroke back.
    fn advance(&mut self, b: &Brush, look: &Look, a: Pt, z: Pt, under: &Under, out: &mut Vec<Dab>) {
        self.going = true;
        let length = (z.x - a.x).hypot(z.y - a.y);
        if let Some(o) = &mut self.other {
            o.walk(b, look, self.scale, a, z, out);
            self.walked += length;
            return;
        }
        if length > 1e-4 {
            let heading = (z.y - a.y).atan2(z.x - a.x);
            // A short piece's heading is mostly the hand's shake: it turns the stroke's direction only in part, so a
            // tip or scatter that follows the line does not spin while the pen crawls.
            // Eased over distance, so the same line turns it the same however finely the pen's moves split it. Until
            // the line has gone a little way, its heading is taken whole: the first sub-pixel shake must not stick.
            let weight = if self.has_dir { 1.0 - (-length / DIR_SPAN).exp() } else { 1.0 };
            self.dir += short_turn(heading - self.dir) * weight;
            self.has_dir |= self.walked + length >= DIR_SPAN * 0.5;
        }
        let (from, to) = (self.walked, self.walked + length);
        let lerp = |at: f32| {
            let t = if length > 1e-4 { ((at - from) / length).clamp(0.0, 1.0) } else { 0.0 };
            let m = |p: f32, q: f32| p + (q - p) * t;
            Pt {
                x: m(a.x, z.x),
                y: m(a.y, z.y),
                p: m(a.p, z.p),
                tilt: m(a.tilt, z.tilt),
                az: a.az + short_turn(z.az - a.az) * t,
                speed: m(a.speed, z.speed),
                time: m(a.time, z.time),
                rot: (a.rot + short_turn(z.rot * std::f32::consts::TAU - a.rot * std::f32::consts::TAU) / std::f32::consts::TAU * t)
                    .rem_euclid(1.0),
                tang: m(a.tang, z.tang),
                persp: m(a.persp, z.persp),
                ..a
            }
        };
        while self.at <= to && self.idx < self.most {
            let pt = lerp(self.at);
            let s = self.stamp(b, look, pt, under, out);
            let spacing = b.num(key::SPACING);
            let mut step = (if b.on(key::SPACING_AUTO) {
                // Its own curve: the gap, in brush sizes, grows with the square root of the size (the plain gap at
                // AUTO_REF px), so a small brush lays its stamps closer than a big one.
                spacing / 100.0 * s * (s / AUTO_REF).sqrt().clamp(0.25, 4.0)
            } else {
                spacing / 100.0 * s
            }) * self.space_k
                * self.reach;
            if !self.hairs.is_empty() {
                // Each hair draws a line: its stamps sit closer than its own width, whatever the brush's spacing.
                step = step.min(s * b.num(key::BRISTLE_SIZE) / 100.0 * HAIR_STEP);
            }
            self.at += step.max(0.5);
            self.idx += 1;
        }
        if b.on(key::DUAL_ON) {
            let ds = (b.num(key::DUAL_SIZE) * self.scale).max(0.6);
            let step = (b.num(key::DUAL_SPACING) / 100.0 * ds).max(0.6);
            while self.dual_at <= to {
                let pt = lerp(self.dual_at);
                let sc = b.num(key::DUAL_SCATTER) / 100.0 * ds;
                let both = b.on(key::DUAL_BOTH);
                let (sin, cos) = self.dir.sin_cos();
                for _ in 0..b.num(key::DUAL_COUNT).max(1.0) as i32 {
                    // Across the line; with Both axes along it too.
                    let o = (self.rng.f() * 2.0 - 1.0) * sc;
                    let along = if both { (self.rng.f() * 2.0 - 1.0) * sc } else { 0.0 };
                    out.push(Dab {
                        x: pt.x - sin * o + cos * along,
                        y: pt.y + cos * o + sin * along,
                        r: ds * 0.5,
                        alpha: 1.0,
                        cap: 1.0,
                        angle: self.rng.f() * std::f32::consts::TAU,
                        round: 1.0,
                        fx: b.on(key::DUAL_FLIP) && self.rng.f() < 0.5,
                        fy: false,
                        col: [0.0; 3],
                        col2: [0.0; 3],
                        g: (0.0, 0.0),
                        turn: 0.0,
                        depth: 0.0,
                        stroke: 0,
                        dual: true,
                        hard: 1.0,
                        seed: 0,
                        back: (0.0, 0.0),
                        sharp: 0.0,
                        soft: 0.0,
                        frame: 0,
                    });
                }
                self.dual_at += step;
            }
        }
        self.walked = to;
    }

    /// One more stamp where the pen rests, without moving along the stroke (Paint: a click held in place).
    pub fn stamp_at(&mut self, b: &Brush, look: &Look, pt: Pt, under: &Under, out: &mut Vec<Dab>) {
        if let Some(o) = &mut self.other {
            // Particles keep moving round a resting pen; the other engines draw nothing new.
            o.walk(b, look, self.scale, pt, pt, out);
            return;
        }
        // Resting before the first move: a tip that follows the line still waits for its heading.
        if !self.waiting(b) {
            self.stamp(b, look, pt, under, out);
            self.lay_hairs(b, under, out);
        }
    }

    /// The direction the tip follows for a line going `dir`: the line's own, or with Lock angle the first one it took,
    /// or with Fan corners the line's turned only part of the way each stamp, so a sharp corner is rounded off into a
    /// fan of tips (Krita's drawing angle options; the angle's offset is the Angle setting itself).
    fn tip_dir(&mut self, b: &Brush, dir: f32) -> f32 {
        if b.on(key::ANGLE_LOCK) {
            if self.has_dir && self.locked.is_none() {
                self.locked = Some(dir);
            }
            return self.locked.unwrap_or(dir);
        }
        let fan = (b.num(key::ANGLE_FAN) / 100.0).clamp(0.0, 0.98);
        if fan <= 0.0 || !self.has_dir {
            return dir;
        }
        let held = self.fan_dir.unwrap_or(dir);
        let now = held + short_turn(dir - held) * (1.0 - fan);
        self.fan_dir = Some(now);
        now
    }

    /// The stamps at one spacing step; returns the stamp size, which sets the gap to the next one. A bristle brush's
    /// hairs only come with `Hairs::lay`.
    fn stamp(&mut self, b: &Brush, look: &Look, pt: Pt, under: &Under, out: &mut Vec<Dab>) -> f32 {
        let (at, idx, dir) = (self.at, self.idx, self.dir);
        let tip_dir = self.tip_dir(b, dir);
        self.p_in = self.p_in.max(pt.p);
        let mut pt = pt;
        pt.pin = self.p_in;
        pt.fuzz = self.stroke_rand;
        pt.dist = (at / (b.num(key::SIZE) * self.scale * 30.0).max(1.0)).min(1.0);
        let back = self.last_xy.map_or((0.0, 0.0), |(x, y)| (x - pt.x, y - pt.y));
        self.last_xy = Some((pt.x, pt.y));
        let size = b.num(key::SIZE) * self.scale;
        // Unknown while drawing: a stroke is guessed at 30 brush sizes, and never shorter than drawn so far.
        let total = self.total.unwrap_or((size * 30.0).max(at));
        let rng = &mut self.rng;
        let flow = b.num(key::FLOW) / 100.0;
        let fade = b.num(key::FADE_STEPS);
        let (sz_d, op_d, fl_d, an_d, ro_d, sc_d, gd_d) = (
            b.dynm(key::SIZE_DYN),
            b.dynm(key::OPACITY_DYN),
            b.dynm(key::FLOW_DYN),
            b.dynm(key::ANGLE_DYN),
            b.dynm(key::ROUNDNESS_DYN),
            b.dynm(key::SCATTER_DYN),
            b.dynm(key::GRAIN_DEPTH_DYN),
        );
        let per_tip = b.on(key::COLOR_PER_TIP);
        let ends = if self.tapped { 0.0 } else { 0.45 / 100.0 };
        let (ts, te) = (b.num(key::TAPER_START) * ends, b.num(key::TAPER_END) * ends);
        let charge = if b.on(key::MIX_ON) { b.num(key::PAINT_AMOUNT) / 100.0 } else { 1.0 };
        let u = at / total.max(1.0);
        let rnd = rng.f();
        let mut s = size * dynf(sz_d, &pt, rnd, idx, fade);
        let k = {
            let a = if ts > 0.0 { (u / ts).min(1.0) } else { 1.0 };
            // The end is only known once the stroke is done: Paint draws it again then.
            let e = if te > 0.0 && self.total.is_some() { ((1.0 - u) / te).min(1.0) } else { 1.0 };
            a.min(e)
        };
        let mut alpha = flow * dynf(fl_d, &pt, rng.f(), idx, fade);
        let strength = dynf(op_d, &pt, rng.f(), idx, fade);
        // Opacity is the most a stroke covers, which flow builds up towards. Build-up folds it into each stamp
        // instead, so nothing caps the stroke. Either way, what fades the paint scales `strength`.
        let wash = b.pick(key::PAINT_MODE) == 0;
        let mut cap = if wash { b.num(key::OPACITY) / 100.0 * strength } else { 1.0 };
        let mut fading = if wash { 1.0 } else { b.num(key::OPACITY) / 100.0 * strength };
        if k < 1.0 {
            if b.on(key::TAPER_SIZE) {
                s *= k;
            }
            if b.on(key::TAPER_OPACITY) {
                fading *= k;
            }
        }
        if charge < 1.0 {
            fading *= (-at / (charge.max(0.02) * total * 0.8)).exp().max(0.0);
        }
        if wash {
            cap *= fading;
        } else {
            alpha *= fading;
        }
        let s = s.max(0.3);
        let mut ang = b.num(key::ANGLE).to_radians();
        let asrc = an_d.src;
        if asrc & DIR != 0 {
            ang += tip_dir;
        }
        if asrc & TILT != 0 {
            ang += pt.az;
        }
        // Pressure, speed and fade turn the tip by up to half a turn (less as Lowest rises) along the curve: a
        // light touch, a fast stroke or the end of the fade turns it most; Reverse turns that round (QA-0267).
        let swing = |x: f32| reversed(an_d, x).powf(an_d.curve.max(0.05)) * std::f32::consts::PI * (1.0 - an_d.min);
        if asrc & PRESS != 0 {
            ang += swing(1.0 - pt.p);
        }
        if asrc & SPEED != 0 {
            ang += swing(pt.speed);
        }
        if asrc & FADE != 0 {
            ang += swing(idx as f32 / fade.max(1.0));
        }
        if asrc & RAND != 0 {
            ang += (rng.f() - 0.5) * std::f32::consts::TAU * an_d.jitter;
        }
        let mut round = b.num(key::ROUNDNESS) / 100.0 * dynf(ro_d, &pt, rng.f(), idx, fade);
        round = round.max(ro_d.min * b.num(key::ROUNDNESS) / 100.0);
        let sd = b.dynm(key::SPACING_DYN);
        self.space_k = if sd.src != 0 { dynf(sd, &pt, rng.f(), idx, fade).max(0.01) } else { 1.0 };
        self.reach = if b.on(key::SPACING_ISO) {
            1.0
        } else {
            // How far the flattened tip reaches along the line (a unit circle's 1 when it is round).
            let (sin, cos) = (ang - dir).sin_cos();
            (cos * cos + round * round * sin * sin).sqrt().max(0.05)
        };
        let fx = b.on(key::FLIP_X);
        let fy = b.on(key::FLIP_Y);
        let mut col = look.main;
        let fg = b.dynm(key::FGBG_DYN);
        if fg.src != 0 {
            let t = 1.0 - dynf(fg, &pt, rng.f(), idx, fade);
            col = [0, 1, 2].map(|c| col[c] + (look.second[c] - col[c]) * t);
        }
        if b.pick(key::COLOR_SRC) == super::settings::SRC_GRADIENT {
            // Krita's gradient colour source: the brush colour runs to the second one as the sensor moves.
            let t = 1.0 - dynf(b.dynm(key::COLOR_GRAD_DYN), &pt, rng.f(), idx, fade);
            col = [0, 1, 2].map(|c| look.main[c] + (look.second[c] - look.main[c]) * t.clamp(0.0, 1.0));
        }
        let j = if per_tip { [rng.f() - 0.5, rng.f() - 0.5, rng.f() - 0.5] } else { self.stroke_jit };
        let dh = j[0] * b.num(key::HUE_JIT) / 100.0;
        let ds = j[1] * b.num(key::SAT_JIT) / 100.0 * 2.0;
        let dv = j[2] * b.num(key::BRI_JIT) / 100.0 * 2.0;
        // One draw that changes nothing now, to keep the random numbers after it where they were.
        rng.f();
        if dh != 0.0 || ds != 0.0 || dv != 0.0 {
            col = hsv_jitter(col, dh, ds, dv);
        }
        let dk = b.num(key::DARKEN) / 100.0;
        if dk > 0.0 {
            let dd = b.dynm(key::DARKEN_DYN);
            // The colour ends up black at 100 %; a sensor takes the amount from 0 up to it.
            let amount = dk * if dd.src != 0 { dynf(dd, &pt, rng.f(), idx, fade) } else { 1.0 };
            col = col.map(|v| v * (1.0 - amount.clamp(0.0, 1.0)));
        }
        let pick = if b.on(key::MIX_ON) {
            (1.0 - b.num(key::PAINT_AMOUNT) / 100.0 * 0.8) * dynf(b.dynm(key::WET_DYN), &pt, rng.f(), idx, fade)
        } else {
            0.0
        };
        if pick > 0.0 {
            let bgc = under(pt.x, pt.y);
            col = [0, 1, 2].map(|c| col[c] + (bgc[c] - col[c]) * pick.min(1.0) * (at / total).min(1.0).sqrt());
        }
        let mut dry = 0.0;
        if let Some(w) = &mut self.wet {
            let wd = b.dynm(key::WET_DYN);
            // Only a Wetness with a source draws a random number, so other wet brushes keep their stamps.
            if wd.src != 0 {
                w.set_pickup(dynf(wd, &pt, rng.f(), idx, fade));
            }
            let ld = b.dynm(key::WET_LOAD_DYN);
            if ld.src != 0 {
                w.set_feed(dynf(ld, &pt, rng.f(), idx, fade));
            }
            let out = w.step(col, under, (pt.x, pt.y), s * 0.5, at);
            col = out.colour;
            cap *= out.cover;
            dry = out.dry;
        }
        if super::engines::kind(b) == super::engines::NORMAL {
            col = super::engines::normal_colour(b.pick(key::NORMAL_SRC) == 1, b.num(key::NORMAL_FLAT) / 100.0, dir, pt.tilt, pt.az);
        }
        let depth = (b.num(key::GRAIN_DEPTH) / 100.0 * dynf(gd_d, &pt, rng.f(), idx, fade)).max(dry);
        let mut n = b.num(key::COUNT).round().max(1.0) as i32;
        let cj = b.num(key::COUNT_JITTER) / 100.0;
        if cj > 0.0 {
            n = (n as f32 * (1.0 - cj * rng.f())).round().max(1.0) as i32;
        }
        let (nx_, ny_) = (-dir.sin(), dir.cos());
        let moving = b.on(key::GRAIN_MOVING);
        // A grain fixed to the canvas cannot turn per stamp: it would tear where two stamps overlap.
        let turns = moving && b.on(key::GRAIN_TURN);
        let hd = b.dynm(key::HARDNESS_DYN);
        // Only a Hardness dynamic with a source draws a random number, so other brushes keep their stamps.
        let hard = b.num(key::HARDNESS) / 100.0 * if hd.src != 0 { dynf(hd, &pt, rng.f(), idx, fade) } else { 1.0 };
        let sh = b.num(key::SHARPNESS) / 100.0;
        let sharp = if sh > 0.0 {
            let sd = b.dynm(key::SHARPNESS_DYN);
            (sh * if sd.src != 0 { dynf(sd, &pt, rng.f(), idx, fade) } else { 1.0 }).clamp(0.0, 0.99)
        } else {
            0.0
        };
        let soft = b.num(key::SHARP_SOFTEN) / 100.0;
        // An animated tip steps to its next frame each stamp, or picks one by chance, pressure or direction. Only an
        // animated brush draws a random number, so other brushes keep their stamps.
        let frames = if b.pics[0].frames.is_empty() { 1 } else { b.pics[0].frames.len() + 1 };
        let at_frame = |t: f32| ((t.clamp(0.0, 1.0) * frames as f32) as u32).min(frames as u32 - 1);
        let frame = match if frames > 1 { b.pick(key::TIP_ANIM) } else { 0 } {
            1 => (idx % frames) as u32,
            2 => at_frame(rng.f()),
            3 => at_frame(pt.p),
            4 => at_frame(dir.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU),
            _ => 0,
        };
        let first_seed = self.seed.wrapping_mul(0x2C1B_3C6D) ^ (idx as u32).wrapping_mul(0x9E37_79B9);
        let mut seed = first_seed;
        // Spray particles share one grain centre, so they all turn it by the stamp's angle, not each its own.
        let grain_turn = if turns { ang } else { 0.0 };
        let mut dab = |x: f32, y: f32, r: f32, angle: f32, g: (f32, f32)| Dab {
            x,
            y,
            r,
            alpha,
            cap,
            angle,
            round,
            fx,
            fy,
            col,
            col2: look.second,
            g,
            turn: grain_turn,
            depth,
            stroke: 0,
            dual: false,
            hard,
            back,
            sharp,
            soft,
            frame,
            seed: {
                seed = seed.wrapping_add(NEXT_SEED);
                seed
            },
        };
        if let Some(curve) = super::engines::CurveLines::of(b) {
            // The Curve engine lays no tip: it joins this stamp to the last few with lines.
            let base = dab(pt.x, pt.y, s * 0.5, ang, (0.0, 0.0));
            curve.lines(&self.trail, (pt.x, pt.y), s, &base, out);
            self.trail.push((pt.x, pt.y));
            if self.trail.len() > curve.history {
                let extra = self.trail.len() - curve.history;
                self.trail.drain(..extra);
            }
            return s;
        }
        for i in 0..n {
            let (mut x, mut y) = (pt.x, pt.y);
            let sc = b.num(key::SCATTER) / 100.0 * dynf(sc_d, &pt, rng.f(), idx, fade);
            let o = (rng.f() * 2.0 - 1.0) * sc * s;
            x += nx_ * o;
            y += ny_ * o;
            let g = if moving { (x, y) } else { (0.0, 0.0) };
            if b.on(key::SPRAY_ON) {
                let sd = b.dynm(key::SPRAY_DENSITY_DYN);
                let k = (b.num(key::SPRAY_DENSITY) * dynf(sd, &pt, rng.f(), idx, fade)).round().max(1.0) as i32;
                let ps = s * b.num(key::SPRAY_SIZE) / 100.0 * dynf(b.dynm(key::SPRAY_SIZE_DYN), &pt, rng.f(), idx, fade);
                let ex = 0.5 + b.num(key::SPRAY_DEV) / 100.0 * 2.0;
                for _ in 0..k {
                    let (a, rr) = (rng.f() * std::f32::consts::TAU, rng.f().powf(ex) * s * 0.5);
                    let pa = match b.pick(key::SPRAY_DIR) {
                        1 => rng.f() * std::f32::consts::TAU,
                        2 => dir,
                        _ => ang,
                    };
                    out.push(dab(x + a.cos() * rr, y + a.sin() * rr, (ps * 0.5).max(0.3), pa, g));
                }
            } else if !self.hairs.is_empty() {
                let dab = Dab { seed: first_seed, ..dab(x, y, s * 0.5, ang, g) };
                self.hairs.stamp(bristle::Stamp { x, y, s, ang, round, size, at, p: pt.p, col, dab, goes_on: i > 0 });
            } else {
                out.push(dab(x, y, s * 0.5, ang, g));
            }
        }
        s
    }
}

/// What a stroke has laid down at one pixel: coverage, colour (premultiplied by the coverage), and the second
/// tip's coverage for dual brushes.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Px {
    pub a: f32,
    pub c: [f32; 3],
    pub dual: f32,
    /// The pixel holds the whole picture there, not paint laid over it: a smearing brush moved it here, so `a` and
    /// `c` replace what was under the stroke.
    pub whole: bool,
}

impl Px {
    /// The pixel once a smearing brush moved the picture `p` (premultiplied) onto it.
    #[inline]
    pub fn moved(self, [r, g, b, a]: [f32; 4]) -> Px {
        Px { a, c: [r, g, b], whole: true, ..self }
    }
}

/// Where `paint` lays a stroke down: a whole picture (`Buf`) or only the pixels a stroke touches (Paint).
pub trait Store: Shown {
    /// The part this store holds, as (x0, y0, x1, y1) inclusive: stamps are cut to it. The whole picture, unless a
    /// stroke is laid tile by tile. None when it is empty.
    fn area(&self) -> Option<(usize, usize, usize, usize)> {
        let (w, h) = self.size();
        (w > 0 && h > 0).then(|| (0, 0, w - 1, h - 1))
    }
    /// How much of the stroke's opacity a pixel has, without making the pixel part of the stroke as `get` does (a wet
    /// edge runs into every pixel that is).
    fn laid(&self, x: usize, y: usize) -> f32;
    /// None where the stroke may not paint (outside a selection).
    fn get(&mut self, x: usize, y: usize) -> Option<Px>;
    fn set(&mut self, x: usize, y: usize, px: Px);
    /// The stroke takes over what smearing stamps moved.
    fn put_back(&mut self, lifted: &Lifted) {
        let Some((x0, y0, x1, y1)) = lifted.changed() else { return };
        for (y, (x, p)) in (y0..=y1).flat_map(|y| lifted.moved(y, x0, x1).map(move |p| (y, p))) {
            if let Some(px) = self.get(x, y) {
                self.set(x, y, px.moved(p));
            }
        }
    }
}

/// A picture that brushes read, from every core at once.
pub trait Shown: Sync {
    fn size(&self) -> (usize, usize);
    /// The picture at (x, y) as it stands now, stroke included, premultiplied: what a smearing brush pushes along.
    /// None where the stroke may not paint.
    fn shown(&self, x: usize, y: usize) -> Option<[f32; 4]>;
    /// `shown` for each pixel from (`x`, `y`) to the right, into `out`. Returns whether the stroke may paint on all of
    /// them; what `out` holds where it may not is up to the picture.
    fn shown_row(&self, x: usize, y: usize, out: &mut [[f32; 4]]) -> bool {
        let mut all = true;
        for (x, out) in (x..).zip(out) {
            match self.shown(x, y) {
                Some(p) => *out = p,
                None => all = false,
            }
        }
        all
    }
}

#[derive(Clone)]
pub struct Buf {
    pub w: usize,
    pub h: usize,
    pub a: Vec<f32>,
    pub c: Vec<[f32; 3]>,
    pub dual: Vec<f32>,
}
impl Buf {
    pub fn new(w: usize, h: usize) -> Buf {
        Buf { w, h, a: vec![0.0; w * h], c: vec![[0.0; 3]; w * h], dual: vec![0.0; w * h] }
    }
}
impl Shown for Buf {
    fn size(&self) -> (usize, usize) {
        (self.w, self.h)
    }
    fn shown(&self, x: usize, y: usize) -> Option<[f32; 4]> {
        let i = y * self.w + x;
        let c = self.c[i];
        Some([c[0], c[1], c[2], self.a[i]])
    }
}
impl Store for Buf {
    fn laid(&self, x: usize, y: usize) -> f32 {
        self.a[y * self.w + x]
    }
    fn get(&mut self, x: usize, y: usize) -> Option<Px> {
        let i = y * self.w + x;
        Some(Px { a: self.a[i], c: self.c[i], dual: self.dual[i], whole: false })
    }
    fn set(&mut self, x: usize, y: usize, px: Px) {
        let i = y * self.w + x;
        (self.a[i], self.c[i], self.dual[i]) = (px.a, px.c, px.dual);
    }
}

/// A brush's pictures, each with its smaller copies so stamps of any size read them without aliasing.
pub struct Pics {
    pub tip: Mips,
    pub grain: Mips,
    pub dual: Mips,
    /// The tip's own colours and alpha, for a Colour image, Lightness map or Gradient map tip with a picture.
    pub tint: Option<Tint>,
    /// An animated tip's frames (frame 0 first), at least two; empty for a still tip. A stamp reads `Dab::frame` of them.
    pub anim: Vec<Mips>,
}

/// A coloured tip picture, one plane per channel so each reads through its own mip chain.
pub struct Tint {
    pub r: Mips,
    pub g: Mips,
    pub b: Mips,
    pub a: Mips,
}
impl Tint {
    fn of(b: &Brush) -> Option<Tint> {
        let pic = &b.pics[0];
        if b.vals.pick(key::TIP_MODE) == 0 || pic.png.is_empty() || b.vals.pick(key::TIP_KIND) == super::settings::ROUND_TIP {
            return None;
        }
        let (w, h, px) = crate::imgfmt::decode_rgba(&pic.png)?;
        let plane = |k: usize| Mips::new(Mask { w: w as usize, h: h as usize, a: px.chunks_exact(4).map(|c| c[k]).collect() });
        Some(Tint { r: plane(0), g: plane(1), b: plane(2), a: plane(3) })
    }
}
impl Pics {
    pub fn new(tip: Mask, grain: Mask, dual: Mask) -> Pics {
        Pics { tip: Mips::new(tip), grain: Mips::new(grain), dual: Mips::new(dual), tint: None, anim: Vec::new() }
    }
    pub fn of(b: &Brush) -> Pics {
        let mut p = Pics { tint: Tint::of(b), ..Pics::new(b.tip_picture(), b.mask(1), b.mask(2)) };
        if b.vals.pick(key::TIP_KIND) != crate::gfx::brush::settings::ROUND_TIP {
            let frames = super::tips::frames_of(&b.pics[0]);
            if frames.len() > 1 {
                p.anim = frames.into_iter().map(Mips::new).collect();
            }
        }
        p
    }
}

/// The brush colour `col` made lighter (`l` above a half) or darker (below), by `strength`.
fn lightened(col: [f32; 3], l: f32, strength: f32) -> [f32; 3] {
    let k = ((l - 0.5) * 2.0 * strength).clamp(-1.0, 1.0);
    col.map(|v| if k < 0.0 { v * (1.0 + k) } else { v + (1.0 - v) * k })
}
/// `a` towards `b` by `t`.
fn mixed(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t.clamp(0.0, 1.0))
}

/// How far the round tip's edge reaches at the direction of (lx, ly), as a share of its radius: 1 for a circle, a star
/// with `spikes` points for more than 2 (the points reach the full radius, the notches 40 % of it).
pub fn spike_reach(lx: f32, ly: f32, spikes: f32) -> f32 {
    if spikes < 2.5 {
        return 1.0;
    }
    0.4 + 0.6 * (spikes * ly.atan2(lx) * 0.5).cos().abs().powi(2)
}

/// A round tip's coverage at distance `rr` (0 centre, 1 edge) with `hard` the share that stays solid: the straight
/// ramp Kiln has always used, or a bell curve (Krita's Gaussian fade).
pub fn round_fall(rr: f32, hard: f32, gauss: bool) -> f32 {
    if gauss {
        let u = ((rr - hard) / (1.0 - hard).max(0.001)).clamp(0.0, 1.0);
        let end = (-5.0f32).exp();
        ((-5.0 * u * u).exp() - end) / (1.0 - end)
    } else {
        ((1.0 - rr) / (1.0 - hard).max(0.001)).clamp(0.0, 1.0).powf(1.4)
    }
}

/// A paper texture fixed to the canvas that every stroke catches on (QA-0206): the paint settles on the paper's peaks and skips its valleys, the same place for
/// every brush and stroke. `depth` 0 is smooth paper, 1 lets nothing into the deepest valleys.
#[derive(Clone)]
pub struct Paper {
    pub mask: std::sync::Arc<Mask>,
    /// Texture size, 1 = one texture pixel per canvas pixel.
    pub scale: f32,
    pub depth: f32,
}
impl Paper {
    /// A built-in grain (`tips::GRAINS`) as paper. The grains are generated, so each is made once and kept.
    pub fn builtin(name: &str, scale: f32, depth: f32) -> Paper {
        use std::sync::{Arc, Mutex};
        static MADE: Mutex<Vec<(String, Arc<Mask>)>> = Mutex::new(vec![]);
        let make = || Arc::new(super::tips::builtin_grain(name));
        let mask = match MADE.lock() {
            Ok(mut made) => match made.iter().find(|(n, _)| n == name) {
                Some((_, m)) => m.clone(),
                None => {
                    let m = make();
                    made.push((name.to_string(), m.clone()));
                    m
                }
            },
            Err(_) => make(),
        };
        Paper { mask, scale, depth }
    }
    /// The paper's height at canvas point (x, y), 0 (valley) to 1 (peak).
    pub fn height(&self, x: f32, y: f32) -> f32 {
        let s = self.scale.max(0.01);
        self.mask.sample(x / (self.mask.w as f32 * s), y / (self.mask.h as f32 * s), true)
    }
    /// How much of coverage `m` stays at (x, y) on this paper.
    pub fn catch(&self, m: f32, x: f32, y: f32) -> f32 {
        paper_catch(m, self.height(x, y), self.depth)
    }
}

/// Coverage `m` on paper of height `h` (0 valley to 1 peak) and `depth`: the valleys take away up to `depth` of the
/// coverage, so a light stroke only touches the peaks and a full one fills in all but the deepest valleys.
pub fn paper_catch(m: f32, h: f32, depth: f32) -> f32 {
    let depth = depth.clamp(0.0, 1.0);
    (m - (1.0 - h.clamp(0.0, 1.0)) * depth).max(0.0)
}

/// The grain settings, read once per batch of stamps rather than for every pixel.
struct Grain {
    scale: f32,
    sin: f32,
    cos: f32,
    invert: bool,
    contrast: f32,
    brightness: f32,
    /// Krita's soft texturing: read the texture from a blurrier copy.
    blur: f32,
    /// The texture cut at its low and high points, when the cutoff is set to the texture.
    cut: Option<(f32, f32)>,
}
impl Grain {
    fn new(b: &Brush) -> Grain {
        let (sin, cos) = b.num(key::GRAIN_ROTATION).to_radians().sin_cos();
        Grain {
            scale: (b.num(key::GRAIN_SCALE) / 100.0).max(0.01),
            sin,
            cos,
            invert: b.on(key::GRAIN_INVERT),
            contrast: 1.0 + b.num(key::GRAIN_CONTRAST) / 50.0,
            // The neutral point moves the grey that counts as the middle (50 % leaves the texture as it is).
            brightness: b.num(key::GRAIN_BRIGHTNESS) / 300.0 + 0.5 - b.num(key::GRAIN_NEUTRAL) / 100.0,
            blur: if b.on(key::GRAIN_SOFT) { 3.0 } else { 1.0 },
            cut: (b.pick(key::GRAIN_CUTOFF) == 1).then(|| cutoff_range(b)),
        }
    }
    /// The grain's (sin, cos) for stamp `d`: the brush's grain rotation plus the stamp's own turn.
    fn turned(&self, d: &Dab) -> (f32, f32) {
        if d.turn == 0.0 {
            return (self.sin, self.cos);
        }
        // The tip's pixels are read through a turn by minus its angle; the grain's through the same, after its own.
        let (s, c) = d.turn.sin_cos();
        (self.sin * c - self.cos * s, self.cos * c + self.sin * s)
    }
    /// The grain picture `g` at this scale, to read with `at`.
    fn read<'a>(&self, g: &'a Mips) -> GrainRead<'a> {
        let full = g.full();
        // Below 100 % scale one canvas pixel spans several grain pixels.
        GrainRead { drawn: g.drawn(self.blur / self.scale), size: (full.w as f32 * self.scale, full.h as f32 * self.scale) }
    }
    /// The grain at canvas pixel (x, y) under stamp `d`, with `(sin, cos)` from `turned`.
    fn at(&self, g: &GrainRead, x: f32, y: f32, d: &Dab, (sin, cos): (f32, f32)) -> f32 {
        let (px, py) = (x - d.g.0, y - d.g.1);
        let (rx, ry) = (px * cos - py * sin, px * sin + py * cos);
        let mut v = g.drawn.sample(rx / g.size.0, ry / g.size.1, true);
        if self.invert {
            v = 1.0 - v;
        }
        let v = ((v - 0.5) * self.contrast + 0.5 + self.brightness).clamp(0.0, 1.0);
        match self.cut {
            Some(range) => cut(v, range),
            None => v,
        }
    }
}

/// The grain picture at the brush's scale, and its size there in canvas pixels.
struct GrainRead<'a> {
    drawn: super::tips::Drawn<'a>,
    size: (f32, f32),
}

/// The low and high cutoff points, 0 to 1, with the high one kept above the low one.
fn cutoff_range(b: &Brush) -> (f32, f32) {
    let lo = b.num(key::GRAIN_CUT_LO) / 100.0;
    (lo, (b.num(key::GRAIN_CUT_HI) / 100.0).max(lo + 0.01))
}
/// `v` stretched so `lo` is 0 and `hi` is 1, clamped.
fn cut(v: f32, (lo, hi): (f32, f32)) -> f32 {
    ((v - lo) / (hi - lo)).clamp(0.0, 1.0)
}

/// Below this short radius, a round tip's edge is worked out from 4 × 4 points per pixel instead of
/// one: a one-point edge on a brush a few pixels wide looks stepped (QA-0008).
const SAMPLED_RADIUS: f32 = 2.5;
const SAMPLES: usize = 4;
/// How far past its radius a tip covers pixels at most: its half-pixel edge, or the furthest sample of a small tip.
const TIP_EDGE: f32 = 0.54;

/// How much of the pixel whose centre is (dx, dy) from the stamp's centre the round tip covers, 0 to 1.
/// `radius` is half the tip's length; `roundness` below 1 makes it a flat tip turned by an angle, `turn` its (sin, cos).
pub fn tip_cover(dx: f32, dy: f32, radius: f32, roundness: f32, turn: (f32, f32), hardness: f32) -> f32 {
    let roundness = roundness.clamp(0.05, 1.0);
    let minor = radius * roundness;
    if minor >= SAMPLED_RADIUS {
        return edge(signed_distance(dx, dy, radius, roundness, turn), minor, hardness);
    }
    // Small tips: the share of points inside, each weighed by the softness.
    if let Some(tip) = SmallTip::of(radius, roundness, turn, hardness) {
        return tip.row(0.5 - dx, dy).share(0);
    }
    let mut sum = 0.0;
    for j in 0..SAMPLES {
        for i in 0..SAMPLES {
            let (ox, oy) = ((i as f32 + 0.5) / SAMPLES as f32 - 0.5, (j as f32 + 0.5) / SAMPLES as f32 - 0.5);
            let s = signed_distance(dx + ox, dy + oy, radius, roundness, turn);
            if s < 0.0 {
                sum += softness(-s, minor, hardness);
            }
        }
    }
    sum / (SAMPLES * SAMPLES) as f32
}

/// `tip_cover` of a tip that is not small (`SAMPLED_RADIUS`), for (dx, dy) and a pixel further right for each of `out`.
fn tip_cover_row((dx, dy): (f32, f32), radius: f32, roundness: f32, turn: (f32, f32), hardness: f32, out: &mut [f32]) {
    let roundness = roundness.clamp(0.05, 1.0);
    for (i, out) in out.iter_mut().enumerate() {
        *out = edge(signed_distance(dx + i as f32, dy, radius, roundness, turn), radius * roundness, hardness);
    }
}

/// A small tip without a soft band, as `tip_cover` reads it: which of each pixel's `SAMPLES` x `SAMPLES` points lie inside.
/// A bristle brush lays a hundred thousand of these a frame, each on a few pixels, so it works out where each row of
/// points enters and leaves the tip instead of trying every point.
struct SmallTip {
    /// The tip's edge: the (x, y) from the middle where a x² + 2 b x y + c y² is `r2`.
    a: f32,
    b: f32,
    c: f32,
    r2: f32,
}
/// The points of a pixel row inside a `SmallTip`: the first and last of each of its rows of points, counted from the
/// left edge of a pixel.
struct Inside([(i32, i32); SAMPLES]);

impl SmallTip {
    /// None for a tip that is big or has a soft band.
    fn of(radius: f32, roundness: f32, (sin, cos): (f32, f32), hardness: f32) -> Option<SmallTip> {
        let roundness = roundness.clamp(0.05, 1.0);
        let minor = radius * roundness;
        if minor >= SAMPLED_RADIUS || softness(0.0, minor, hardness) < 1.0 {
            return None;
        }
        let flat = if roundness >= 0.999 { 1.0 } else { 1.0 / (roundness * roundness) };
        let (a, c) = (cos * cos + sin * sin * flat, sin * sin + cos * cos * flat);
        Some(SmallTip { a, b: sin * cos * (1.0 - flat), c, r2: radius * radius })
    }
    /// The points inside in the pixel row whose centre is `dy` below the tip's middle, which is `x` right of the edge
    /// the points are counted from.
    fn row(&self, x: f32, dy: f32) -> Inside {
        const N: f32 = SAMPLES as f32;
        Inside(std::array::from_fn(|j| {
            let y = dy + (j as f32 + 0.5) / N - 0.5;
            let left = self.b * self.b * y * y - self.a * (self.c * y * y - self.r2);
            if left <= 0.0 {
                return (0, -1);
            }
            let (middle, half) = (x - self.b * y / self.a, left.sqrt() / self.a);
            let ((first, _), (last, rest)) = (floor_rest((middle - half) * N - 0.5), floor_rest((middle + half) * N - 0.5));
            (first + 1, if rest > 0.0 { last } else { last - 1 })
        }))
    }
}
impl Inside {
    /// The pixels with points inside, counted from the same edge, last one not included.
    fn pixels(&self) -> std::ops::Range<i32> {
        let some = || self.0.iter().filter(|(first, last)| first <= last);
        let n = SAMPLES as i32;
        some().map(|s| s.0.div_euclid(n)).min().unwrap_or(0)..some().map(|s| s.1.div_euclid(n) + 1).max().unwrap_or(0)
    }
    /// The share of pixel `x`'s points that are inside.
    #[inline]
    fn share(&self, x: i32) -> f32 {
        let (left, n) = (x * SAMPLES as i32, SAMPLES as i32);
        let inside: i32 = self.0.iter().map(|(first, last)| ((*last).min(left + n - 1) - (*first).max(left) + 1).max(0)).sum();
        inside as f32 / (SAMPLES * SAMPLES) as f32
    }
}

/// The distance in pixels from the tip's edge, negative inside, for a round or flat (elliptic) tip.
#[inline]
fn signed_distance(dx: f32, dy: f32, radius: f32, roundness: f32, (sin, cos): (f32, f32)) -> f32 {
    if roundness >= 0.999 {
        return (dx * dx + dy * dy).sqrt() - radius;
    }
    let (u, v) = (dx * cos + dy * sin, -dx * sin + dy * cos);
    // The distance on the ellipse scaled to a circle, brought back to pixels along the same ray (close enough
    // near the edge, which is all the anti-aliasing needs).
    let scaled = (u * u + (v / roundness) * (v / roundness)).sqrt();
    if scaled < 1e-4 {
        return -radius * roundness;
    }
    (scaled - radius) * (u * u + v * v).sqrt() / scaled
}

/// Coverage from the signed distance: a one-pixel anti-aliased edge, faded by the softness inside it.
#[inline]
fn edge(signed: f32, minor: f32, hardness: f32) -> f32 {
    (0.5 - signed).clamp(0.0, 1.0) * softness((-signed).max(0.0), minor, hardness)
}

/// 1 deep inside, fading to 0 at the edge over the soft band. The band is (1 - hardness)² of the radius, so high
/// hardness stays crisp on big brushes (85 % on a 130 px brush was a 10 px blur before, QA-0008) and low hardness
/// still fades all the way in.
#[inline]
pub(super) fn softness(depth: f32, minor: f32, hardness: f32) -> f32 {
    let h = 1.0 - hardness.clamp(0.0, 1.0);
    let band = minor * h * h;
    if band <= 1.0 {
        return 1.0;
    }
    let t = (depth / band).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Marks a pixel a stamp lays nothing on, in the coverage `paint_on` works out before laying a stamp.
pub(super) const SKIP: f32 = -1.0;

/// Lays the stamps into `buf`. Returns the pixels it may have changed, as (x0, y0, x1, y1) inclusive, or None.
/// How close to its opacity a stroke's coverage must get at the middle of a stamp to count as covering.
const NEARLY_COVERED: f32 = 0.02;

/// Where a round tip surely covers a pixel fully or not at all, wherever its rough edge runs, so only the pixels
/// between need the edge worked out. A bristle brush lays thousands of small stamps, and their edges were most of its work.
struct SureParts {
    roundness: f32,
    /// The squared distances, on the ellipse scaled to a circle, below which it covers fully and past which not at all.
    whole: f32,
    none: f32,
    /// The squared distance past which a pixel is out of reach whatever the tip's shape: tighter for a tiny flat tip.
    reach: f32,
}
impl SureParts {
    fn of(radius: f32, roundness: f32, rough: f32, hardness: f32) -> SureParts {
        // As `tip_cover` and `signed_distance` read them.
        let roundness = if roundness >= 0.999 { 1.0 } else { roundness.max(0.05) };
        let crisp = softness(0.0, radius * roundness, hardness) >= 1.0;
        let (edge, bumps) = ((TIP_EDGE + 0.01) / roundness, rough * ROUGH_REACH);
        let whole = if crisp { ((radius - edge) * (1.0 - bumps)).max(0.0).powi(2) } else { 0.0 };
        SureParts {
            roundness,
            whole,
            none: ((radius + edge) * (1.0 + bumps)).powi(2),
            reach: ((radius + TIP_EDGE) * (1.0 + bumps)).powi(2),
        }
    }
    /// How far to each side the tip can reach in the row `dy` from its middle; below 0 when it does not reach it.
    fn half_row(&self, dy: f32) -> f32 {
        let left = self.reach - dy * dy;
        if left < 0.0 { -1.0 } else { left.sqrt() }
    }
    /// Whether the pixel (dx, dy) from the middle is covered fully (true) or not at all; None near the edge.
    #[inline]
    fn at(&self, dx: f32, dy: f32, (sin, cos): (f32, f32)) -> Option<bool> {
        if dx * dx + dy * dy > self.reach {
            return Some(false);
        }
        let (u, v) = (dx * cos + dy * sin, (dy * cos - dx * sin) / self.roundness);
        let far = u * u + v * v;
        if far < self.whole { Some(true) } else { (far > self.none).then_some(false) }
    }
}

pub fn paint<S: Store>(b: &Brush, pics: &Pics, buf: &mut S, dabs: &[Dab]) -> Option<(usize, usize, usize, usize)> {
    paint_on(b, pics, None, buf, dabs)
}

/// `paint`, with the stamps catching on `paper` (canvas pixels in `buf`).
pub fn paint_on<'a, S: Store>(
    b: &Brush,
    pics: &Pics,
    paper: Option<&Paper>,
    buf: &mut S,
    dabs: impl IntoIterator<Item = &'a Dab>,
) -> Option<(usize, usize, usize, usize)> {
    let round_tip = b.pick(key::TIP_KIND) == super::settings::ROUND_TIP;
    let rough = b.num(key::EDGE_ROUGH) / 100.0;
    let speckle = b.num(key::SPECKLE) / 100.0;
    let smudge = super::engines::Smudge::of(b);
    let deform = Deform::of(b);
    let hatch = super::engines::Hatch::of(b);
    let grid = super::engines::Grid::of(b);
    let grain_on = b.on(key::GRAIN_ON);
    let grain = Grain::new(b);
    let grain_pic = grain.read(&pics.grain);
    let tblend = b.pick(key::GRAIN_BLEND);
    let spikes = b.num(key::TIP_SPIKES).round();
    let gauss = b.on(key::TIP_GAUSS);
    let density = b.num(key::TIP_DENSITY) / 100.0;
    let tip_mode = b.pick(key::TIP_MODE);
    let strength = b.num(key::TIP_LIGHTNESS) / 100.0;
    let pattern = b.pick(key::COLOR_SRC) == super::settings::SRC_PATTERN;
    let tex_tint = grain_on && tblend >= super::settings::TEX_TINT;
    // Some stamps colour each pixel on its own (a coloured tip, a texture that tints, a pattern colour source).
    let colourful = tip_mode > 0 || tex_tint || pattern;
    let smear_colour = if smudge.amount > 0.0 && colourful { b.num(key::SMEAR_COLOUR) / 100.0 } else { 0.0 };
    let cut_brush = (grain_on && b.pick(key::GRAIN_CUTOFF) == 2).then(|| cutoff_range(b));
    let area = buf.area()?;
    let mut touched: Option<(usize, usize, usize, usize)> = None;
    let dabs: Vec<&Dab> = dabs.into_iter().collect();
    // Smearing and deforming stamps move a part of the picture that is taken out for a run of them at a time.
    let moving = deform.is_some() || smudge.amount > 0.0;
    // Whether the tip is a plain round or oval one. Spikes and a Gaussian fade are worked out per pixel, which its
    // smooth edge does not do.
    let smooth_round = |d: &Dab| round_tip && !d.dual && spikes < 2.5 && !gauss;
    // Half the box around the tip turned by its angle (for a round tip, `SureParts` knows its reach).
    let half_box = |d: &Dab, sure: &SureParts, rough: f32, (s, c): (f32, f32)| {
        if smooth_round(d) {
            return (sure.half_row(0.0), sure.half_row(0.0));
        }
        let (ry, grow) = ((d.r * d.round).max(0.3), 1.0 + rough * ROUGH_REACH);
        ((d.r * c.abs() + ry * s.abs()) * grow + 1.0, (d.r * s.abs() + ry * c.abs()) * grow + 1.0)
    };
    // How far from its middle a moving stamp reads or writes.
    let far = |d: &Dab| {
        let half = half_box(d, &SureParts::of(d.r.max(0.4), d.round, rough, d.hard), rough, d.angle.sin_cos());
        let half = half.0.max(half.1);
        let reads = if deform.is_some() { Deform::reach(d, half) } else { smudge.reach(d.r) };
        half + reads + d.back.0.abs().max(d.back.1.abs()) + 5.0
    };
    let mut runs = if moving { lifted::runs(dabs.iter().copied().filter(|d| !d.dual), far) } else { vec![] }.into_iter();
    let mut lifted: Option<(usize, Lifted)> = None;
    // The last stamp's angle and its sine and cosine: a bristle brush's hairs share theirs.
    let mut turn = (0.0f32, (0.0f32, 1.0f32));
    for d in dabs {
        if moving && !d.dual {
            if lifted.as_ref().is_none_or(|(left, _)| *left == 0) {
                if let Some((_, done)) = lifted.take() {
                    buf.put_back(&done);
                }
                lifted = runs.next().map(|(n, from, to)| (n, Lifted::of(buf, from, to)));
            }
            if let Some((left, _)) = &mut lifted {
                *left -= 1;
            }
        }
        let smooth_round = smooth_round(d);
        let hard = d.hard;
        let speck = (d.r / 24.0).max(1.0) as i32;
        // Bumps this small do not show, and working them out cost a hair-thin bristle more than the rest of it.
        let rough = if d.dual || d.r * rough * ROUGH_REACH < UNSEEN_BUMP { 0.0 } else { rough };
        if turn.0 != d.angle {
            turn = (d.angle, d.angle.sin_cos());
        }
        let (s, c) = turn.1;
        let ry = (d.r * d.round).max(0.3);
        let sure = SureParts::of(d.r.max(0.4), d.round, rough, hard);
        let (ex, ey) = half_box(d, &sure, rough, (s, c));
        let (x0, x1) = (floor_rest(d.x - ex).0.max(area.0 as i32), ceil(d.x + ex).min(area.2 as i32));
        let (y0, y1) = (floor_rest(d.y - ey).0.max(area.1 as i32), ceil(d.y + ey).min(area.3 as i32));
        if x0 > x1 || y0 > y1 {
            continue;
        }
        let (x0, x1, y0, y1) = (x0 as usize, x1 as usize, y0 as usize, y1 as usize);
        touched = Some(touched.map_or((x0, y0, x1, y1), |t| (t.0.min(x0), t.1.min(y0), t.2.max(x1), t.3.max(y1))));
        let tip = if d.dual {
            &pics.dual
        } else if pics.anim.len() > 1 {
            &pics.anim[d.frame as usize % pics.anim.len()]
        } else {
            &pics.tip
        };
        // How many tip pixels one canvas pixel spans, along the tip's more squeezed side.
        let tip_texels = if smooth_round && pics.tint.is_none() {
            1.0
        } else {
            (tip.full().w as f32 / (2.0 * d.r.max(0.1))).max(tip.full().h as f32 / (2.0 * ry))
        };
        let tip_pic = tip.drawn(tip_texels);
        let turned = grain.turned(d);
        // How much the stamp covers at a pixel after tip, grain and paper, or SKIP where it lays nothing. It reads
        // only the stamp and the pictures, so a big stamp's pixels are worked out on every core.
        // The pixel's place in the stamp: its offset from the middle, and in the tip's own unit square (-1 to 1).
        let local = |x: usize, y: usize| -> (f32, f32, f32, f32) {
            let (mut dx, mut dy) = (x as f32 + 0.5 - d.x, y as f32 + 0.5 - d.y);
            if rough > 0.0 {
                // A rough edge reads the tip nearer its middle where the edge pushes out, further where it pulls in.
                // The bumps are placed in the tip's own turn, so a mirrored stamp mirrors them.
                let (tx, ty) = (dx * c + dy * s, -dx * s + dy * c);
                let a = ty.atan2(tx) * if d.fx != d.fy { -1.0 } else { 1.0 };
                let k = 1.0 / (1.0 + rough_edge(a, d.seed) * rough * ROUGH_REACH * 2.0);
                dx *= k;
                dy *= k;
            }
            let mut lx = (dx * c + dy * s) / d.r;
            let mut ly = (-dx * s + dy * c) / ry;
            if d.fx {
                lx = -lx;
            }
            if d.fy {
                ly = -ly;
            }
            (dx, dy, lx, ly)
        };
        // Many brushes have none of these settings on.
        let round_specks = round_tip && density < 0.999;
        let plain = !(round_specks || hatch.is_some() || grid.is_some() || speckle > 0.0 || d.sharp > 0.0 || grain_on || paper.is_some());
        // What the brush's texture settings and the paper make of the tip's coverage `m` at a pixel, or SKIP.
        let textured = |mut m: f32, x: usize, y: usize| -> f32 {
            if round_specks && hash01(x as i32, y as i32, d.seed ^ 0x5DEE_CE66) > density {
                return SKIP;
            }
            if let Some(h) = &hatch {
                m *= h.at(x as f32 + 0.5, y as f32 + 0.5, d.r);
            }
            if let Some(g) = &grid {
                m *= g.at(x as f32 + 0.5, y as f32 + 0.5, d.r);
            }
            if m <= 0.002 {
                return SKIP;
            }
            // Specks a pixel wide on small stamps, a little bigger on big ones, so they read as texture, not noise.
            if speckle > 0.0 && hash01(x as i32 / speck, y as i32 / speck, d.seed) < speckle * 0.85 {
                return SKIP;
            }
            if d.sharp > 0.0 {
                // A threshold over the tip; Soften edge widens the step it makes.
                m = ((m - d.sharp) / (d.soft + 0.02) + 0.5).clamp(0.0, 1.0);
                if m <= 0.002 {
                    return SKIP;
                }
            }
            if grain_on {
                let g = grain.at(&grain_pic, x as f32, y as f32, d, turned);
                let dep = d.depth.min(1.0);
                m = match tblend {
                    1 => (m - (1.0 - g) * dep).max(0.0),
                    2 => m.min(1.0 - dep + g * dep),
                    3 => {
                        let o = if g < 0.5 { 2.0 * m * g } else { 1.0 - 2.0 * (1.0 - m) * (1.0 - g) };
                        m + (o - m) * dep
                    }
                    4 => (m / (1.0 - g * 0.9 * dep)).min(1.0),
                    5 => (1.0 - (1.0 - m) / (g * dep + (1.0 - dep)).max(0.05)).max(0.0),
                    6 => (m + g * dep - dep).max(0.0),
                    7 | 8 | 9 => (((m + g) - 1.0) * (1.0 + 3.0 * dep) + 0.5 - 0.5 * (1.0 - dep)).clamp(0.0, 1.0),
                    10 => {
                        if g * dep > (1.0 - m) {
                            m
                        } else {
                            m * (1.0 - dep)
                        }
                    }
                    // Linear dodge adds the texture's light to the stroke.
                    11 => (m + g * dep).min(1.0),
                    // Hard mix, halfway back towards the stroke (Krita's Hard mix softer, reimplemented from its docs;
                    // the exact curve is not checked against Krita yet).
                    12 => {
                        let hard = (((m + g) - 1.0) * (1.0 + 3.0 * dep) + 0.5 - 0.5 * (1.0 - dep)).clamp(0.0, 1.0);
                        m + (hard - m) * 0.5
                    }
                    // These two only tint the colour (see `tone`); the stroke's shape stays as it is.
                    15 | 16 => m,
                    // Height (Photoshop): like Subtract, but the strength is stretched, so 0.1 is as strong as Subtract
                    // at 1 and the stroke can cover fully in one pass (Krita docs; the exact curve is unchecked).
                    13 => (m - (1.0 - g) * (dep * 10.0).min(1.0)).max(0.0),
                    // Linear height (Photoshop): the same, with Multiply for softer steps.
                    14 => (m - (1.0 - g) * (dep * 10.0).min(1.0)).max(0.0) * (1.0 - dep + g * dep),
                    _ => m * (1.0 - dep + g * dep),
                };
            }
            if let Some(range) = cut_brush {
                m = cut(m, range);
                if m <= 0.002 {
                    return SKIP;
                }
            }
            if let Some(p) = paper {
                m = p.catch(m, x as f32 + 0.5, y as f32 + 0.5);
                if m <= 0.0 {
                    return SKIP;
                }
            }
            m
        };
        let at = |x: usize, y: usize| -> f32 {
            let (px, py) = (x as f32 + 0.5 - d.x, y as f32 + 0.5 - d.y);
            let part = if smooth_round { sure.at(px, py, (s, c)) } else { None };
            if part == Some(false) {
                return SKIP;
            }
            let whole = part == Some(true);
            let (dx, dy, lx, ly) = if whole { (px, py, 0.0, 0.0) } else { local(x, y) };
            if !smooth_round && (lx.abs() > 1.0 || ly.abs() > 1.0) {
                return SKIP;
            }
            let m = if whole {
                1.0
            } else if smooth_round {
                tip_cover(dx, dy, d.r.max(0.4), d.round, (s, c), hard)
            } else if round_tip && !d.dual {
                let rr = (lx * lx + ly * ly).sqrt() / spike_reach(lx, ly, spikes);
                let edge = 1.0 / d.r.max(0.5);
                if gauss && hard < 0.999 {
                    round_fall(rr, hard, true) * ((1.0 - rr) / edge + 0.5).clamp(0.0, 1.0)
                } else if hard >= 0.999 {
                    ((1.0 - rr) / edge + 0.5).clamp(0.0, 1.0)
                } else {
                    ((1.0 - rr) / (1.0 - hard).max(edge)).clamp(0.0, 1.0).powf(1.4)
                }
            } else if let (Some(t), true) = (&pics.tint, tip_mode > 0 && !d.dual) {
                // A coloured tip is as solid as its own alpha.
                t.a.sample(lx * 0.5 + 0.5, ly * 0.5 + 0.5, false, tip_texels)
            } else {
                tip_pic.sample(lx * 0.5 + 0.5, ly * 0.5 + 0.5, false)
            };
            if m <= 0.002 {
                return SKIP;
            }
            if d.dual || plain { m } else { textured(m, x, y) }
        };
        // The colour of the pixel the stamp covers by `m`: the brush colour, or what a coloured tip, a tinting texture
        // or a pattern colour source makes of it.
        let tone = |x: usize, y: usize, m: f32| -> [f32; 3] {
            let mut col = d.col;
            if !colourful {
                return col;
            }
            if tip_mode > 0 && !d.dual {
                let (_, _, lx, ly) = local(x, y);
                let (u, v) = (lx * 0.5 + 0.5, ly * 0.5 + 0.5);
                let (rgb, light) = match &pics.tint {
                    Some(t) => {
                        let s = |p: &Mips| p.sample(u, v, false, tip_texels);
                        let c = [s(&t.r), s(&t.g), s(&t.b)];
                        (Some(c), c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11)
                    }
                    // A tip without a picture of its own reads its soft edge as the lightness.
                    None => (None, m),
                };
                match (tip_mode, rgb) {
                    (1, Some(c)) => col = c,
                    (2, _) => col = lightened(col, light, strength),
                    (3, _) => col = mixed(col, mixed(d.col, d.col2, light), strength),
                    _ => {}
                }
            }
            if tex_tint || pattern {
                let g = grain.at(&grain_pic, x as f32, y as f32, d, turned);
                if pattern {
                    col = mixed(col, d.col2, g);
                }
                if tex_tint {
                    let dep = d.depth.min(1.0);
                    col =
                        if tblend == super::settings::TEX_TINT { lightened(col, g, dep) } else { mixed(col, mixed(d.col, d.col2, g), dep) };
                }
            }
            col
        };
        if let Some((_, pic)) = lifted.as_mut().filter(|_| !d.dual) {
            // A tip that is a picture, or a big smooth round one, is worked out a row at a time.
            let pictured = !round_tip && rough <= 0.0 && !(pics.tint.is_some() && tip_mode > 0);
            let round = smooth_round && rough <= 0.0 && ry >= SAMPLED_RADIUS;
            let cover = |y: usize, line: &mut [f32]| {
                if round {
                    tip_cover_row((x0 as f32 + 0.5 - d.x, y as f32 + 0.5 - d.y), d.r, d.round, (s, c), hard, line);
                } else if pictured {
                    let place = |x: usize| {
                        let (_, _, lx, ly) = local(x, y);
                        (lx * 0.5 + 0.5, ly * 0.5 + 0.5)
                    };
                    tip_pic.sample_row(place(x0), place(x1), line);
                } else {
                    (x0..).zip(line).for_each(|(x, v)| *v = at(x, y));
                    return;
                }
                for (x, v) in (x0..).zip(line) {
                    *v = if *v <= 0.002 {
                        SKIP
                    } else if plain {
                        *v
                    } else {
                        textured(*v, x, y)
                    };
                }
            };
            if let Some(df) = deform {
                df.stamp(pic, d, &cover, (x0, y0, x1, y1));
            } else {
                // Gradient smudge: the tip's colours are smeared in as well, at the Smear colour rate.
                smear_stamp(pic, d, &cover, (x0, y0, x1, y1), &smudge, (&tone, smear_colour));
            }
            continue;
        }
        let small = if smooth_round && rough <= 0.0 { SmallTip::of(d.r.max(0.4), d.round, (s, c), hard) } else { None };
        for y in y0..=y1 {
            let inside = small.as_ref().map(|tip| tip.row(d.x - x0 as f32, y as f32 + 0.5 - d.y));
            let (from, to) = if let Some(inside) = &inside {
                let on = inside.pixels();
                (x0 + on.start.max(0) as usize, (x1 + 1).min(x0 + on.end.max(0) as usize))
            } else if smooth_round {
                let half = sure.half_row(y as f32 + 0.5 - d.y);
                (x0.max((d.x - half - 0.5).max(0.0) as usize), (x1 + 1).min((d.x + half + 0.5).max(0.0) as usize))
            } else {
                (x0, x1 + 1)
            };
            for x in from..to {
                // Paint that already has the stamp's opacity takes no more: a bristle brush covers most pixels many times.
                let laid = if d.dual { 0.0 } else { buf.laid(x, y) };
                if laid > 0.0 && laid >= d.cap {
                    continue;
                }
                let m = match &inside {
                    Some(inside) => match inside.share((x - x0) as i32) {
                        0.0 => SKIP,
                        m if plain || d.dual => m,
                        m => textured(m, x, y),
                    },
                    None => at(x, y),
                };
                if m < 0.0 {
                    continue;
                }
                let Some(mut px) = buf.get(x, y) else { continue };
                if d.dual {
                    px.dual = px.dual.max(m);
                    buf.set(x, y, px);
                    continue;
                }
                let a = px.a;
                let ink = if colourful { tone(x, y, m) } else { d.col };
                // Flow: each stamp closes part of the gap to the stroke's strength, so a stroke darkens where it
                // crosses itself but never past its opacity; full flow paints straight at it.
                let flow = d.alpha.clamp(0.01, 1.0);
                let na = if flow >= 0.999 { a.max(m * d.cap) } else { a + m * flow * (d.cap - a).max(0.0) };
                // Flow only approaches the opacity: close enough counts as there, or a few percent of the colour
                // below would always show (and Pigment mixing makes even a few percent visible).
                let na = if m >= 0.999 && d.cap - na < NEARLY_COVERED { d.cap.max(na) } else { na };
                if na <= a {
                    continue;
                }
                let was = if a > 0.0 { px.c.map(|v| v / a) } else { ink };
                let t = (na - a) / na;
                px.c = [0, 1, 2].map(|k| (was[k] + (ink[k] - was[k]) * t) * na);
                px.a = na;
                buf.set(x, y, px);
            }
        }
    }
    if let Some((_, done)) = lifted {
        buf.put_back(&done);
    }
    touched
}

/// No pixel further than this from a stamp's middle is changed by it, whatever its shape and turn.
pub fn stamp_reach(b: &Brush) -> impl Fn(&Dab) -> f32 + use<> {
    let grow = std::f32::consts::SQRT_2 * (1.0 + b.num(key::EDGE_ROUGH) / 100.0 * ROUGH_REACH);
    move |d| d.r.max(d.r * d.round).max(0.4) * grow + 2.0
}

/// Whether the brush's stamps read the picture around a pixel (smearing and deforming ones), so the stroke cannot be
/// laid in separate parts.
pub fn moves_pixels(b: &Brush) -> bool {
    super::engines::Smudge::of(b).amount > 0.0 || Deform::of(b).is_some()
}

/// Lays one stamp of a smearing brush: each pixel the stamp covers (`cover`, over the box `x0..=x1`, `y0..=y1`)
/// moves towards the picture where the last stamp was, by the stamp's strength times the smear. With soften or a
/// smudge radius it reads an average around that point, so the picture blurs as it is pushed; a dulling smudge pulls
/// every pixel towards the average colour round the stamp instead. Without Soften, Dulling or Paint thickness, bare
/// canvas takes away only a part (`DRAG_EMPTY`) of the paint it is pulled over. It reads a copy, so a
/// stamp moves the picture as it was, whichever core gets to a row first.
fn smear_stamp(
    pic: &mut Lifted,
    d: &Dab,
    cover: &CoverRow,
    (x0, y0, x1, y1): Area,
    smudge: &super::engines::Smudge,
    (ink, ink_rate): (&(dyn Fn(usize, usize, f32) -> [f32; 3] + Sync), f32),
) {
    let reach = smudge.reach(d.r);
    let strength = (d.alpha.min(1.0) * d.cap * smudge.amount).clamp(0.0, 1.0);
    // Dulling reads one colour for the whole stamp: the average round its middle.
    let dulled = if smudge.dull { smudge.average(pic.now(), d.x, d.y, reach) } else { None };
    // Where the pixels read, the box where it was at the last stamp: a copy, or an average of each point of it with a
    // ring of eight points around it.
    let from = (x0 as f32 + d.back.0.min(0.0) - 2.0, y0 as f32 + d.back.1.min(0.0) - 2.0);
    let to = (x1 as f32 + d.back.0.max(0.0) + 2.0, y1 as f32 + d.back.1.max(0.0) + 2.0);
    let pushed = match dulled {
        Some(_) => None,
        None if reach >= 0.5 => Some(pic.now().averaged(reach, from, to)),
        None => Some(Copied::of(pic.now(), from, to)),
    };
    let drag = dulled.is_none() && smudge.soften <= 0.0 && !smudge.light;
    let row = |y: usize, room: &mut Room, line: &mut [[f32; 4]], moved: &mut [bool]| {
        room.cover.resize(line.len(), SKIP);
        cover(y, &mut room.cover);
        let Some(first) = room.cover.iter().position(|m| *m >= 0.0) else { return };
        let on = first..room.cover.iter().rposition(|m| *m >= 0.0).unwrap_or(first) + 1;
        room.read.clear();
        room.read.resize(on.len(), dulled.unwrap_or(Copied::GAP));
        if let Some(pushed) = &pushed {
            pushed.read_row((x0 + on.start) as f32 + 0.5 + d.back.0, y as f32 + 0.5 + d.back.1, &mut room.read);
        }
        let (line, moved) = (&mut line[on.clone()], &mut moved[on.clone()]);
        for (i, (((out, moved), &m), &src)) in line.iter_mut().zip(moved).zip(&room.cover[on.clone()]).zip(&room.read).enumerate() {
            let here = *out;
            if m < 0.0 || here[3] < 0.0 {
                continue;
            }
            let src = if src[3] >= 0.0 { src } else { here };
            let t = m.min(1.0) * strength;
            let mut p: [f32; 4] = smudge.blend(here, src, t);
            // Bare canvas pulled over paint takes only part of it away, so the colours stay full (Krita's Smear) and
            // the drag's tail still goes pale. Soften blurs instead: an edge melts into the canvas as a blur should.
            if drag && p[3] < here[3] {
                let kept = here[3] - (here[3] - p[3]) * DRAG_EMPTY;
                let (from, a) = if p[3] > 1e-4 { (p, p[3]) } else { (here, here[3]) };
                p = from.map(|v| v * kept / a);
            }
            if ink_rate > 0.0 {
                // Colour added to the smear: towards the tip's colour, fully opaque.
                let add = (m.min(1.0) * d.alpha.min(1.0) * d.cap * ink_rate).clamp(0.0, 1.0);
                let ink = ink(x0 + on.start + i, y, m);
                p = [p[0] + (ink[0] - p[0]) * add, p[1] + (ink[1] - p[1]) * add, p[2] + (ink[2] - p[2]) * add, p[3] + (1.0 - p[3]) * add];
            }
            *out = p;
            *moved = true;
        }
    };
    pic.move_rows((x0, y0, x1, y1), &row);
}

/// How much of the paint is lost where a drag pulls barer canvas over it, 0 to 1 (see `smear_stamp`).
const DRAG_EMPTY: f32 = 0.5;

/// How far the Blur brush reaches, as a fraction of its size at full strength.
const BLUR_REACH: f32 = 0.25;
/// The most pixels a blur reaches.
const BLUR_MOST: usize = 64;

/// Whether the brush lays no paint of its own and only moves or blends what is there: a wet brush with no paint
/// loaded (Blender) or a smearing brush (Smudge, Blur).
pub fn carries_no_paint(b: &Brush) -> bool {
    (b.on(key::WET_ON) && b.num(key::WET_LOAD) <= 0.0) || b.num(key::SMEAR) > 0.0 || Deform::of(b).is_some()
}

/// The Blur brush's radius in pixels, or None for a brush that is not a pure blur (no paint of its own, no drag).
pub fn blur_radius(b: &Brush) -> Option<usize> {
    let pure = b.on(key::WET_ON) && b.num(key::WET_LOAD) <= 0.0 && b.num(key::WET_DRAG) <= 0.0;
    let amount = b.num(key::WET_BLUR) / 100.0;
    (pure && amount > 0.0).then(|| ((b.num(key::SIZE) * BLUR_REACH * amount).round() as usize).clamp(1, BLUR_MOST))
}

/// `px` (straight alpha, `w` × `h`) blurred by radius `r` (two box passes), as premultiplied channels 0 to 1.
pub fn blur_pixels(px: &[[u8; 4]], w: usize, h: usize, r: usize) -> Vec<[f32; 4]> {
    let ch: [Vec<f32>; 4] = std::array::from_fn(|k| {
        let v: Vec<f32> = px.iter().map(|p| if k == 3 { p[3] as f32 / 255.0 } else { p[k] as f32 / 255.0 * p[3] as f32 / 255.0 }).collect();
        box_blur(&box_blur(&v, w, h, r), w, h, r)
    });
    (0..w * h).map(|i| [ch[0][i], ch[1][i], ch[2][i], ch[3][i]]).collect()
}

fn box_blur(src: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let mut out = src.to_vec();
    crate::gfx::box_blur::blur::<1>(&mut out, w, h, &[r], crate::gfx::box_blur::Edge::Repeat);
    out
}

fn blend(mode: usize, s: f32, d: f32) -> f32 {
    match mode {
        1 => s.min(d),
        2 => s * d,
        3 => {
            if s <= 0.0 {
                0.0
            } else {
                1.0 - ((1.0 - d) / s).min(1.0)
            }
        }
        4 => (s + d - 1.0).max(0.0),
        5 => s.max(d),
        6 => 1.0 - (1.0 - s) * (1.0 - d),
        7 => {
            if s >= 1.0 {
                1.0
            } else {
                (d / (1.0 - s)).min(1.0)
            }
        }
        8 => (s + d).min(1.0),
        9 => {
            if d < 0.5 {
                2.0 * s * d
            } else {
                1.0 - 2.0 * (1.0 - s) * (1.0 - d)
            }
        }
        10 => (1.0 - 2.0 * s) * d * d + 2.0 * s * d,
        11 => {
            if s < 0.5 {
                2.0 * s * d
            } else {
                1.0 - 2.0 * (1.0 - s) * (1.0 - d)
            }
        }
        12 => (s - d).abs(),
        _ => s,
    }
}

/// The colour stroke `s` makes over `d` (RGB working values) in `mode`.
pub fn blend_rgb(mode: usize, s: [f32; 3], d: [f32; 3]) -> [f32; 3] {
    use crate::gfx::colour_blend::{colour, hue, luminosity, saturation};
    match mode {
        13 => hue(d, s),
        14 => saturation(d, s),
        15 => colour(d, s),
        16 => luminosity(d, s),
        _ => [0, 1, 2].map(|k| blend(mode, s[k], d[k])),
    }
}

/// The blend modes that are not a colour formula: paint goes behind what is there, or clears it.
pub const BEHIND: usize = 17;
pub const CLEAR: usize = 18;

/// How a stroke's coverage becomes what shows: the second tip and the blend mode. Read once per stroke.
pub struct Finish {
    pub blend: usize,
    dual_on: bool,
    dmode: usize,
}
impl Finish {
    pub fn new(b: &Brush) -> Finish {
        Finish {
            blend: b.pick(key::BLEND),
            // An engine that replaces the stamps lays no second tip: Dual brush would erase its whole stroke.
            dual_on: b.on(key::DUAL_ON) && !super::engines::stroke::replaces_stamps(b),
            dmode: b.pick(key::DUAL_BLEND),
        }
    }
    /// The coverage once the second tip has cut into it.
    pub fn dual(&self, a: f32, d: f32) -> f32 {
        if !self.dual_on {
            return a;
        }
        match self.dmode {
            1 => a.min(d),
            6 => {
                if a + d > 1.0 {
                    a
                } else {
                    0.0
                }
            }
            7 => ((a + d - 1.0).max(0.0) * 2.0).min(1.0),
            _ => a * d,
        }
    }
}

/// The stroke's own colour at a pixel, darkened by a wet edge.
pub fn colour(px: &Px, dark: f32) -> [f32; 3] {
    if px.a > 0.0 { [0, 1, 2].map(|k| (px.c[k] / px.a * (1.0 - dark)).clamp(0.0, 1.0)) } else { [0.0; 3] }
}

/// Whether the brush pools paint at its edges (watercolour edges), which needs the whole stroke at once.
pub fn has_edges(b: &Brush, done: bool) -> bool {
    b.on(key::WC_ON) && (done || !b.on(key::WC_RELEASE))
}

/// Rows of a stroke's box that one core works out together: handing out fewer costs more than it saves.
pub(super) const ROWS_A_CORE: usize = 32;

/// Watercolour edges over a `w` × `h` block of coverage (after `Finish::dual`): changes `a` and returns how
/// much darker each pixel gets. `scale` is the preview's zoom (1 when painting).
pub fn edges(b: &Brush, a: &mut Vec<f32>, w: usize, h: usize, scale: f32) -> Vec<f32> {
    use rayon::prelude::*;
    let mut dark = vec![0.0f32; a.len()];
    let (rad, blur) = edge_blurs(b, scale);
    let bl = box_blur(a, w, h, rad);
    // Read once: a setting lookup goes through two string maps, far too slow for every pixel.
    let (wc_opacity, wc_dark) = (b.num(key::WC_OPACITY) / 100.0, b.num(key::WC_DARK) / 100.0 * 0.6);
    let rows = a.par_chunks_mut(w.max(1)).zip(bl.par_chunks(w.max(1))).zip(dark.par_chunks_mut(w.max(1)));
    rows.with_min_len(ROWS_A_CORE).for_each(|((a, bl), dark)| {
        for ((a, bl), dark) in a.iter_mut().zip(bl).zip(dark).filter(|((a, _), _)| **a > 0.0) {
            let edge = ((*a - bl) * 3.0).clamp(0.0, 1.0);
            *a *= 1.0 - wc_opacity * (1.0 - edge);
            *dark = edge * wc_dark;
        }
    });
    if blur > 0 {
        *a = box_blur(a, w, h, blur);
    }
    dark
}

/// The radius of the blur `edges` finds a stroke's edges with, and of the one that softens them.
fn edge_blurs(b: &Brush, scale: f32) -> (usize, usize) {
    ((b.num(key::WC_RANGE) * scale).max(1.0) as usize, (b.num(key::WC_BLUR) * scale) as usize)
}

/// How many pixels away paint changes what `edges` makes of a pixel, when painting.
pub fn edge_reach(b: &Brush) -> i32 {
    let (rad, blur) = edge_blurs(b, 1.0);
    (rad + blur) as i32
}

/// Thick paint (impasto, QA-0208): the stroke's coverage is its height, and light from one side brightens the
/// slopes that face it and shades the others, so ridges, edges and bristle marks stand out. Each stroke is lit by its own thickness (Paint keeps no height layer).
pub struct Relief {
    strength: f32,
    light: (f32, f32),
}
impl Relief {
    /// None when the brush has no impasto.
    pub fn new(b: &Brush) -> Option<Relief> {
        let strength = b.num(key::IMPASTO) / 100.0;
        if strength <= 0.0 {
            return None;
        }
        let (s, c) = b.num(key::IMPASTO_LIGHT).to_radians().sin_cos();
        // Screen y grows downwards, so a light from the top (90°) is towards -y.
        Some(Relief { strength, light: (c, -s) })
    }
    /// How much lighter (above 0) or darker (below 0) each pixel of a `w` × `h` block of coverage looks, -1 to 1.
    pub fn shade(&self, a: &[f32], w: usize, h: usize) -> Vec<f32> {
        use rayon::prelude::*;
        // A one-pixel blur first: the anti-aliased edge alone would light as a hard one-pixel line.
        let hb = box_blur(a, w, h, 1);
        let at = |x: usize, y: usize| hb[y * w + x];
        let mut out = vec![0.0f32; w * h];
        out.par_chunks_mut(w.max(1)).enumerate().with_min_len(ROWS_A_CORE).for_each(|(y, out)| {
            for (x, out) in out.iter_mut().enumerate() {
                if a[y * w + x] <= 0.0 {
                    continue;
                }
                let gx = (at((x + 1).min(w - 1), y) - at(x.saturating_sub(1), y)) * 0.5;
                let gy = (at(x, (y + 1).min(h - 1)) - at(x, y.saturating_sub(1))) * 0.5;
                // A slope that falls towards the light (rises away from it) faces it.
                let facing = -(gx * self.light.0 + gy * self.light.1);
                *out = (facing * RELIEF_GAIN * self.strength).clamp(-1.0, 1.0);
            }
        });
        out
    }
}
/// How strongly a slope of the stroke's coverage catches light at full impasto.
const RELIEF_GAIN: f32 = 6.0;

/// `col` lit by `shade` (from `Relief::shade`): towards white on the lit side, towards black in the shade.
pub fn lit(col: [f32; 3], shade: f32) -> [f32; 3] {
    if shade >= 0.0 { col.map(|v| v + (1.0 - v) * shade * 0.7) } else { col.map(|v| v * (1.0 + shade * 0.6)) }
}

/// Watercolour granulation, 0 to 1.
pub fn granulation(b: &Brush) -> f32 {
    (b.num(key::GRANULATE) / 100.0).clamp(0.0, 1.0)
}

/// Opacity `al` where the paper is `height` high (0 valley to 1 peak), with granulation `g`: the pigment settles into
/// the valleys and thins on the peaks (QA-0208).
pub fn settle(al: f32, g: f32, height: f32) -> f32 {
    (al * (1.0 + g * (0.5 - height.clamp(0.0, 1.0)) * 1.2)).clamp(0.0, 1.0)
}

/// How far (pixels) a watercolour stroke runs out into dry paper when the pen lifts; 0 when it does not bleed.
pub fn bleed_reach(b: &Brush) -> f32 {
    b.num(key::BLEED) / 100.0 * b.num(key::SIZE) * 0.5
}
/// Paper that is fully wet lets a bleed run this many times further.
pub const WET_REACH: f32 = 2.5;

/// Watercolour bleed (QA-0208) over a `w` × `h` block: the stroke's coverage `a` and premultiplied colour `c` run out
/// by about `reach` pixels, further where the paper is `wet` (0 to 1 per pixel), with an uneven edge that follows the
/// paper's `rough` height (0 to 1 per pixel). The stroke's own pixels keep their colour; the paint that runs out has
/// the colour around it. Returns whether anything changed.
pub fn bleed(a: &mut [f32], c: &mut [[f32; 3]], w: usize, h: usize, reach: f32, wet: &[f32], rough: &[f32]) -> bool {
    if reach < 0.5 || w == 0 || h == 0 {
        return false;
    }
    let top = a.iter().cloned().fold(0.0f32, f32::max);
    if top <= 0.0 {
        return false;
    }
    let near = box_blur(&box_blur(a, w, h, (reach * 0.5).ceil() as usize), w, h, (reach * 0.5).ceil() as usize);
    let far_r = (reach * WET_REACH).ceil() as usize;
    let far = box_blur(a, w, h, far_r);
    let tint: Vec<[f32; 3]> = {
        let ch: [Vec<f32>; 3] = [0, 1, 2].map(|k| box_blur(&c.iter().map(|v| v[k]).collect::<Vec<_>>(), w, h, far_r));
        (0..w * h).map(|i| if far[i] > 0.0 { [0, 1, 2].map(|k| (ch[k][i] / far[i]).clamp(0.0, 1.0)) } else { [0.0; 3] }).collect()
    };
    let mut any = false;
    for i in 0..w * h {
        let wet = wet[i].clamp(0.0, 1.0);
        let spread = near[i] + (far[i] - near[i]).max(0.0) * wet;
        // The paper's grain makes the edge creep further in some places than others.
        let na = (spread * (0.6 + 0.8 * rough[i].clamp(0.0, 1.0)) * 1.6).min(top);
        if na <= a[i] + 0.004 {
            continue;
        }
        let col = if a[i] > 0.0 { c[i].map(|v| v / a[i]) } else { tint[i] };
        c[i] = col.map(|v| v * na);
        a[i] = na;
        any = true;
    }
    any
}

pub fn compose(b: &Brush, bufs: &[Buf], look: &Look, done: &[bool], scale: f32) -> Vec<u8> {
    let (w, h) = (bufs[0].w, bufs[0].h);
    let mut out = vec![0u8; w * h * 4];
    let fin = Finish::new(b);
    let relief = Relief::new(b);
    let gran = granulation(b);
    let paper = (gran > 0.0).then(|| Paper::builtin(super::tips::GRAINS[0], 1.0, 0.0));
    let mut done_a: Vec<(Vec<f32>, Vec<f32>, Vec<f32>)> = vec![];
    for (si, buf) in bufs.iter().enumerate() {
        let mut a: Vec<f32> = buf.a.iter().zip(&buf.dual).map(|(&a, &d)| fin.dual(a, d)).collect();
        let dark = if has_edges(b, done[si]) { edges(b, &mut a, w, h, scale) } else { vec![0.0; a.len()] };
        let shade = relief.as_ref().map_or_else(|| vec![0.0; a.len()], |r| r.shade(&a, w, h));
        done_a.push((a, dark, shade));
    }
    for y in 0..h {
        let si = (y * bufs.len() / h).min(bufs.len() - 1);
        let buf = &bufs[si];
        let (a, dark, shade) = &done_a[si];
        for x in 0..w {
            let i = y * w + x;
            let o = i * 4;
            let mut al = a[i].clamp(0.0, 1.0);
            if let Some(p) = &paper {
                al = settle(al, gran, p.height(x as f32 + 0.5, y as f32 + 0.5));
            }
            let col = lit(colour(&Px { a: buf.a[i], c: buf.c[i], ..Px::default() }, dark[i]), shade[i]);
            if look.bg == 3 {
                out[o..o + 4].copy_from_slice(&[
                    (col[0] * 255.0) as u8,
                    (col[1] * 255.0) as u8,
                    (col[2] * 255.0) as u8,
                    (al * 255.0) as u8,
                ]);
                continue;
            }
            let under = background(look.bg, x as f32, y as f32, w as f32, h as f32);
            let res: [f32; 3] = match fin.blend {
                BEHIND => under,
                CLEAR => [0, 1, 2].map(|k| under[k] + (1.0 - under[k]) * al),
                m => {
                    let bl = blend_rgb(m, col, under);
                    [0, 1, 2].map(|k| under[k] + (bl[k] - under[k]) * al)
                }
            };
            out[o..o + 4].copy_from_slice(&[
                (res[0].clamp(0.0, 1.0) * 255.0) as u8,
                (res[1].clamp(0.0, 1.0) * 255.0) as u8,
                (res[2].clamp(0.0, 1.0) * 255.0) as u8,
                255,
            ]);
        }
    }
    out
}

pub fn render(b: &Brush, w: usize, h: usize, look: &Look) -> Vec<u8> {
    let scale = (h as f32 * 0.16 / b.num(key::SIZE).max(1.0)).min(1.0);
    let pics = Pics::new(b.mask(0), b.mask(1), b.mask(2));
    let plan = plan(b, w as f32, h as f32, scale, look);
    let mut bufs = [Buf::new(w, h), Buf::new(w, h)];
    for (k, buf) in bufs.iter_mut().enumerate() {
        paint(b, &pics, buf, &plan[k]);
    }
    compose(b, &bufs, look, &[true, true], scale)
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/brush/engine/tests.rs"]
mod tests;
