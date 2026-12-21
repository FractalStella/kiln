use super::model::Brush;
use super::settings::{
    CSP, DIR, DIST, Dyn, ELEV, FADE, FUZZ_STROKE, KILN, PC, PERSP, PRESS, PRESS_IN, PS, RAND, ROT, SENSORS, SPEED, TANG, TILT, TILT_DIR,
    TILT_X, TILT_Y, TIME, WHEEL,
};
use super::tips::{Mask, Mips};
pub use super::wet::Under;
use super::wet::{Carry, Wet};
use crate::gfx::brush::settings::key;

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

/// An angle difference the short way round, in -π..π: a pen's direction that crosses ±π between two points must not
/// sweep the tip through a whole turn.
pub fn turn(d: f32) -> f32 {
    (d + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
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
    /// What one stamp lays down (Kiln Paint: the flow).
    pub alpha: f32,
    /// Kiln Paint: the most the stroke covers here (its opacity); 1 for the other apps, which cap it later.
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

struct Rng(u32);
impl Rng {
    fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }
}

/// A random number 0..1 that only depends on its inputs, for patterns drawn the same every time a stamp is laid.
fn hash01(x: i32, y: i32, seed: u32) -> f32 {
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
        let i = t.floor() as i32;
        let f = t - i as f32;
        let f = f * f * (3.0 - 2.0 * f);
        let at = |k: i32| hash01(k.rem_euclid(lobes), 0, seed ^ salt);
        at(i) + (at(i + 1) - at(i)) * f - 0.5
    };
    ring(7, 0x51) * 0.7 + ring(29, 0xA3) * 0.3
}

/// How much bigger a rough edge can make a stamp, at full Rough edge.
const ROUGH_REACH: f32 = 0.3;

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

fn hsv_jitter(c: [f32; 3], dh: f32, ds: f32, dv: f32) -> [f32; 3] {
    let (r, g, b) = (c[0], c[1], c[2]);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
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

fn sources(app: u8, d: Dyn) -> u32 {
    if app != PS {
        return d.src;
    }
    let one = [FADE, PRESS, TILT, WHEEL, ROT, DIR].into_iter().find(|b| d.src & b != 0).unwrap_or(0);
    one | (d.src & RAND)
}
pub fn pressure_size_factor(app: u8, d: Dyn, p: f32) -> f32 {
    if sources(app, d) & PRESS == 0 {
        return 1.0;
    }
    d.min + (1.0 - d.min) * reversed(d, p).powf(d.curve.max(0.05))
}
/// A pen input (0 to 1) as the dynamic reads it: turned round when the dynamic is reversed (QA-0267).
fn reversed(d: Dyn, x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if d.reverse { 1.0 - x } else { x }
}
fn dynf(app: u8, d: Dyn, pt: &Pt, r: f32, idx: usize, fade: f32) -> f32 {
    let src = sources(app, d);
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

pub fn plan(app: u8, b: &Brush, w: f32, h: f32, scale: f32, look: &Look) -> [Vec<Dab>; 2] {
    let mut made = plan_strokes(app, b, w, h, scale, look, &[path(0, w, h), path(1, w, h)]).into_iter();
    [made.next().unwrap_or_default(), made.next().unwrap_or_default()]
}

/// How far (in pixels) the stroke's direction takes to follow a new heading: it closes about two thirds of the turn
/// over this much line.
const DIR_SPAN: f32 = 6.0;

/// Most stamps a preview stroke gets, so a tiny spacing on a long stroke cannot stall the Brushes module.
const PREVIEW_DABS: usize = 6000;

pub fn plan_strokes(app: u8, b: &Brush, w: f32, h: f32, scale: f32, look: &Look, strokes: &[Vec<Pt>]) -> Vec<Vec<Dab>> {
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
            let mut planner = Planner::new(app, b, scale, number as u32, Some(total), PREVIEW_DABS);
            planner.walk(b, look, pts[0], pts[0], &under, &mut out);
            for p in pts.windows(2) {
                planner.walk(b, look, p[0], p[1], &under, &mut out);
            }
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
pub struct Planner {
    app: u8,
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
    stroke_hsv: [f32; 3],
    stroke_jit: [f32; 3],
    wet: Option<Wet>,
    /// A bristle brush's hairs, the same for the whole stroke; empty for other brushes.
    hairs: Vec<Hair>,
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
}

/// One hair of a bristle brush: where it sits in the tip (a unit disc), how wide it is and how long its paint
/// lasts next to the others, and its own colour jitter.
#[derive(Clone, Copy, Debug)]
struct Hair {
    u: f32,
    v: f32,
    width: f32,
    ink: f32,
    jit: [f32; 3],
}

/// The hairs of a bristle brush, spread evenly over the tip (a sunflower spiral) and moved about by Unevenness.
fn hairs(app: u8, b: &Brush, rng: &mut Rng) -> Vec<Hair> {
    if app != KILN || !b.on(app, key::BRISTLES_ON) || b.on(app, key::SPRAY_ON) {
        return vec![];
    }
    let n = b.num(app, key::BRISTLE_COUNT).round().clamp(2.0, 200.0) as usize;
    let jit = b.num(app, key::BRISTLE_JIT) / 100.0;
    let golden = std::f32::consts::PI * (3.0 - 5f32.sqrt());
    (0..n)
        .map(|i| {
            let r = ((i as f32 + 0.5) / n as f32).sqrt();
            let a = i as f32 * golden;
            let push = jit / (n as f32).sqrt();
            let u = (r * a.cos() + (rng.f() - 0.5) * 2.0 * push).clamp(-1.0, 1.0);
            let v = (r * a.sin() + (rng.f() - 0.5) * 2.0 * push).clamp(-1.0, 1.0);
            let width = 1.0 + (rng.f() - 0.5) * jit;
            let ink = (1.0 + (rng.f() - 0.5) * 1.6 * jit).max(0.1);
            Hair { u, v, width, ink, jit: [rng.f() - 0.5, rng.f() - 0.5, rng.f() - 0.5] }
        })
        .collect()
}

/// The size, in pixels, at which Auto spacing gives the same gap as plain spacing.
const AUTO_REF: f32 = 24.0;

/// How far, in brush sizes, a bristle brush's hairs carry paint at Runs dry 1 % (100 % runs dry in about 2).
const HAIR_REACH: f32 = 60.0;

impl Planner {
    /// `seed` picks the stroke's random numbers: mirrored copies of one stroke share it, so they match.
    pub fn new(app: u8, b: &Brush, scale: f32, seed: u32, total: Option<f32>, most: usize) -> Planner {
        let mut rng = Rng(0x2545_F491 ^ seed.wrapping_add(1).wrapping_mul(0x9E37_79B9));
        let stroke_rand = rng.f();
        let stroke_hsv = [
            (rng.f() - 0.5) * b.num(app, key::PC_STROKE_HUE) / 100.0,
            (rng.f() - 0.5) * b.num(app, key::PC_STROKE_SAT) / 100.0,
            (rng.f() - 0.5) * (b.num(app, key::PC_STROKE_BRI) - b.num(app, key::PC_STROKE_DARK)) / 100.0,
        ];
        let stroke_jit = [rng.f() - 0.5, rng.f() - 0.5, rng.f() - 0.5];
        let hairs = hairs(app, b, &mut rng);
        Planner {
            app,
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
            stroke_hsv,
            stroke_jit,
            wet: Wet::of(app, b),
            hairs,
            seed,
            last_xy: None,
            p_in: 0.0,
            space_k: 1.0,
            reach: 1.0,
            trail: vec![],
        }
    }

    /// Starts a wet brush from the paint a last stroke left on it (a brush that is not cleaned).
    pub fn resume(&mut self, c: Carry) {
        if let Some(w) = &mut self.wet {
            w.resume(c);
        }
    }

    /// Makes a wet brush mix the paint it carries in `space` (the canvas's blending setting).
    pub fn blend_in(&mut self, space: crate::util::color::BlendSpace) {
        if let Some(w) = &mut self.wet {
            w.blend_in(space);
        }
    }

    /// The paint on a wet brush's bristles now.
    pub fn carried(&self) -> Option<Carry> {
        self.wet.as_ref().and_then(|w| w.carried())
    }

    /// Stamps for the piece of line from `a` to `z`; the first call gives `a == z` for the stroke's first stamp.
    /// `under` is the colour already under a point, for brushes that pick up paint.
    pub fn walk(&mut self, b: &Brush, look: &Look, a: Pt, z: Pt, under: &Under, out: &mut Vec<Dab>) {
        let length = (z.x - a.x).hypot(z.y - a.y);
        if length > 1e-4 {
            let heading = (z.y - a.y).atan2(z.x - a.x);
            // A short piece's heading is mostly the hand's shake: it turns the stroke's direction only in part, so a
            // tip or scatter that follows the line does not spin while the pen crawls.
            // Eased over distance, so the same line turns it the same however finely the pen's moves split it. Until
            // the line has gone a little way, its heading is taken whole: the first sub-pixel shake must not stick.
            let weight = if self.has_dir { 1.0 - (-length / DIR_SPAN).exp() } else { 1.0 };
            self.dir += turn(heading - self.dir) * weight;
            self.has_dir = self.walked + length >= DIR_SPAN * 0.5;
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
                az: a.az + turn(z.az - a.az) * t,
                speed: m(a.speed, z.speed),
                time: m(a.time, z.time),
                rot: (a.rot + turn(z.rot * std::f32::consts::TAU - a.rot * std::f32::consts::TAU) / std::f32::consts::TAU * t)
                    .rem_euclid(1.0),
                tang: m(a.tang, z.tang),
                persp: m(a.persp, z.persp),
                ..a
            }
        };
        while self.at <= to && self.idx < self.most {
            let pt = lerp(self.at);
            let s = self.stamp(b, look, pt, under, out);
            let spacing = match (self.app, b.pick(self.app, key::GAP_MODE)) {
                (CSP, 0) => 4.0,
                (CSP, 1) => 10.0,
                (CSP, 2) => 25.0,
                _ => b.num(self.app, key::SPACING),
            };
            let mut step = (if b.on(self.app, key::SPACING_AUTO) {
                // Its own curve: the gap, in brush sizes, grows with the square root of the size (the plain gap at
                // AUTO_REF px), so a small brush lays its stamps closer than a big one.
                spacing / 100.0 * s * (s / AUTO_REF).sqrt().clamp(0.25, 4.0)
            } else {
                spacing / 100.0 * s
            }) * self.space_k
                * self.reach;
            if !self.hairs.is_empty() {
                // Each hair draws a line: its stamps sit closer than its own width, whatever the brush's spacing.
                step = step.min(s * b.num(self.app, key::BRISTLE_SIZE) / 100.0 * 0.35);
            }
            self.at += step.max(0.5);
            self.idx += 1;
        }
        if b.on(self.app, key::DUAL_ON) {
            let app = self.app;
            let ds = (b.num(app, key::DUAL_SIZE) * self.scale).max(0.6);
            let step = (b.num(app, key::DUAL_SPACING) / 100.0 * ds).max(0.6);
            while self.dual_at <= to {
                let pt = lerp(self.dual_at);
                let sc = if matches!(app, PS | KILN) { b.num(app, key::DUAL_SCATTER) / 100.0 * ds } else { 0.0 };
                let both = b.on(app, key::DUAL_BOTH);
                let (sin, cos) = self.dir.sin_cos();
                for _ in 0..b.num(app, key::DUAL_COUNT).max(1.0) as i32 {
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
                        fx: b.on(app, key::DUAL_FLIP) && self.rng.f() < 0.5,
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
        self.stamp(b, look, pt, under, out);
    }

    /// The direction the tip follows for a line going `dir`: the line's own, or with Lock angle the first one it took,
    /// or with Fan corners the line's turned only part of the way each stamp, so a sharp corner is rounded off into a
    /// fan of tips (Krita's drawing angle options; the angle's offset is the Angle setting itself).
    fn tip_dir(&mut self, b: &Brush, dir: f32) -> f32 {
        if self.app != KILN {
            return dir;
        }
        if b.on(KILN, key::ANGLE_LOCK) {
            if self.has_dir && self.locked.is_none() {
                self.locked = Some(dir);
            }
            return self.locked.unwrap_or(dir);
        }
        let fan = (b.num(KILN, key::ANGLE_FAN) / 100.0).clamp(0.0, 0.98);
        if fan <= 0.0 || !self.has_dir {
            return dir;
        }
        let held = self.fan_dir.unwrap_or(dir);
        let now = held + turn(dir - held) * (1.0 - fan);
        self.fan_dir = Some(now);
        now
    }

    /// The stamps at one spacing step; returns the stamp size, which sets the gap to the next one.
    fn stamp(&mut self, b: &Brush, look: &Look, pt: Pt, under: &Under, out: &mut Vec<Dab>) -> f32 {
        let (app, at, idx, dir) = (self.app, self.at, self.idx, self.dir);
        let tip_dir = self.tip_dir(b, dir);
        self.p_in = self.p_in.max(pt.p);
        let mut pt = pt;
        pt.pin = self.p_in;
        pt.fuzz = self.stroke_rand;
        pt.dist = (at / (b.num(app, key::SIZE) * self.scale * 30.0).max(1.0)).min(1.0);
        let back = self.last_xy.map_or((0.0, 0.0), |(x, y)| (x - pt.x, y - pt.y));
        self.last_xy = Some((pt.x, pt.y));
        let kiln = app == KILN;
        let size = b.num(app, key::SIZE) * self.scale;
        // Unknown while drawing: a stroke is guessed at 30 brush sizes, and never shorter than drawn so far.
        let total = self.total.unwrap_or((size * 30.0).max(at));
        let rng = &mut self.rng;
        let flow = b.num(app, key::FLOW) / 100.0;
        let fade = b.num(app, key::FADE_STEPS);
        let (sz_d, op_d, fl_d, an_d, ro_d, sc_d, gd_d) = (
            b.dynm(app, key::SIZE_DYN),
            b.dynm(app, key::OPACITY_DYN),
            b.dynm(app, key::FLOW_DYN),
            b.dynm(app, key::ANGLE_DYN),
            b.dynm(app, key::ROUNDNESS_DYN),
            b.dynm(app, key::SCATTER_DYN),
            b.dynm(app, key::GRAIN_DEPTH_DYN),
        );
        let per_tip = b.on(app, key::COLOR_PER_TIP) || app == PC;
        let (ts, te) = (b.num(app, key::TAPER_START) / 100.0 * 0.45, b.num(app, key::TAPER_END) / 100.0 * 0.45);
        let charge = if app == PC {
            b.num(app, key::PC_CHARGE) / 100.0
        } else if matches!(app, PS | KILN) && b.on(app, key::MIX_ON) {
            b.num(app, key::PAINT_AMOUNT) / 100.0
        } else {
            1.0
        };
        let u = at / total.max(1.0);
        let rnd = rng.f();
        let mut s = size * dynf(app, sz_d, &pt, rnd, idx, fade);
        if app == PS && sources(app, sz_d) & TILT != 0 {
            s *= 1.0 + pt.tilt * b.num(app, key::TILT_SCALE) / 100.0;
        }
        let k = {
            let a = if ts > 0.0 { (u / ts).min(1.0) } else { 1.0 };
            // The end is only known once the stroke is done: Paint draws it again then.
            let e = if te > 0.0 && self.total.is_some() { ((1.0 - u) / te).min(1.0) } else { 1.0 };
            a.min(e)
        };
        let mut alpha = flow * dynf(app, fl_d, &pt, rng.f(), idx, fade);
        let strength = dynf(app, op_d, &pt, rng.f(), idx, fade);
        // Kiln Paint's opacity is the most a stroke covers, which flow builds up towards; the apps fold it into
        // each stamp and cap the stroke later. Either way, what fades the paint scales `strength`.
        // Build-up folds the opacity into each stamp, like the apps do, so nothing caps the stroke.
        let wash = kiln && b.pick(app, key::PAINT_MODE) == 0;
        let mut cap = if wash { b.num(app, key::OPACITY) / 100.0 * strength } else { 1.0 };
        let mut fading = if wash {
            1.0
        } else if kiln {
            b.num(app, key::OPACITY) / 100.0 * strength
        } else {
            strength
        };
        if k < 1.0 {
            if app == PC {
                let sharp = 0.4 + b.num(app, key::PC_TAPER_TIP) / 100.0 * 1.6;
                let kk = k.powf(sharp);
                if b.on(app, key::TAPER_SIZE) {
                    s *= 1.0 - b.num(app, key::PC_TAPER_SIZE) / 100.0 * (1.0 - kk);
                }
                fading *= 1.0 - b.num(app, key::PC_TAPER_OPACITY) / 100.0 * (1.0 - kk);
            } else if matches!(app, CSP | KILN) {
                if b.on(app, key::TAPER_SIZE) {
                    s *= k;
                }
                if b.on(app, key::TAPER_OPACITY) || b.on(app, key::TAPER_DENSITY) {
                    fading *= k;
                }
            }
        }
        if app == PC {
            fading *= 1.0 - b.num(app, key::PC_FALLOFF) / 100.0 * u;
        }
        if charge < 1.0 {
            fading *= (-at / (charge.max(0.02) * total * 0.8)).exp().max(0.0);
        }
        if app == PC {
            fading *= 1.0 - b.num(app, key::PC_DILUTION) / 100.0 * 0.6;
        }
        if app == CSP && b.on(app, key::MIX_ON) {
            fading *= 0.4 + 0.6 * b.num(app, key::PAINT_DENSITY) / 100.0;
        }
        if wash {
            cap *= fading;
        } else {
            alpha *= fading;
        }
        let s = s.max(0.3);
        let mut ang = b.num(app, key::ANGLE).to_radians();
        let asrc = sources(app, an_d);
        if app == CSP && b.on(app, key::FOLLOW_LINE) {
            ang += dir;
        }
        if app != PC {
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
        }
        if app == PC {
            let r = b.num(app, key::PC_ROTATION) / 100.0;
            if r > 0.0 {
                ang += dir * r;
            }
            if b.on(app, key::PC_AZIMUTH) {
                ang += pt.az;
            }
            if b.on(app, key::PC_RANDOMIZED) {
                ang += self.stroke_rand * std::f32::consts::TAU;
            }
            ang += (rng.f() - 0.5) * std::f32::consts::TAU * (b.num(app, key::SCATTER) / 100.0).min(1.0);
        }
        if app == CSP && b.pick(app, key::THICK_DIR) == 1 {
            ang += std::f32::consts::FRAC_PI_2;
        }
        let mut round = b.num(app, key::ROUNDNESS) / 100.0 * dynf(app, ro_d, &pt, rng.f(), idx, fade);
        if matches!(app, PS | KILN) {
            let mn = ro_d.min;
            round = round.max(mn * b.num(app, key::ROUNDNESS) / 100.0);
        }
        let sd = b.dynm(app, key::SPACING_DYN);
        self.space_k = if sd.src != 0 { dynf(app, sd, &pt, rng.f(), idx, fade).max(0.01) } else { 1.0 };
        self.reach = if b.on(app, key::SPACING_ISO) {
            1.0
        } else {
            // How far the flattened tip reaches along the line (a unit circle's 1 when it is round).
            let (sin, cos) = (ang - dir).sin_cos();
            (cos * cos + round * round * sin * sin).sqrt().max(0.05)
        };
        let fx = b.on(app, key::FLIP_X) ^ (b.on(app, key::FLIP_X_JIT) && rng.f() < 0.5);
        let fy = b.on(app, key::FLIP_Y) ^ (b.on(app, key::FLIP_Y_JIT) && rng.f() < 0.5);
        let mut col = look.main;
        let fg = b.dynm(app, key::FGBG_DYN);
        if fg.src != 0 {
            let t = 1.0 - dynf(app, fg, &pt, rng.f(), idx, fade);
            col = [0, 1, 2].map(|c| col[c] + (look.second[c] - col[c]) * t);
        }
        if kiln && b.pick(app, key::COLOR_SRC) == super::settings::SRC_GRADIENT {
            // Krita's gradient colour source: the brush colour runs to the second one as the sensor moves.
            let t = 1.0 - dynf(app, b.dynm(app, key::COLOR_GRAD_DYN), &pt, rng.f(), idx, fade);
            col = [0, 1, 2].map(|c| look.main[c] + (look.second[c] - look.main[c]) * t.clamp(0.0, 1.0));
        }
        let j = if per_tip { [rng.f() - 0.5, rng.f() - 0.5, rng.f() - 0.5] } else { self.stroke_jit };
        let [sh, ss, sv] = self.stroke_hsv;
        let mut dh = j[0] * b.num(app, key::HUE_JIT) / 100.0 + sh;
        let mut ds = j[1] * b.num(app, key::SAT_JIT) / 100.0 * 2.0 + ss + b.num(app, key::PURITY) / 100.0;
        let mut dv = j[2] * b.num(app, key::BRI_JIT) / 100.0 * 2.0 + sv - rng.f() * b.num(app, key::PC_DARK_JIT) / 100.0;
        if app == PC {
            dh += pt.p * b.num(app, key::PC_PRESS_HUE) / 200.0 + pt.tilt * b.num(app, key::PC_TILT_HUE) / 200.0;
            ds += pt.p * b.num(app, key::PC_PRESS_SAT) / 100.0 + pt.tilt * b.num(app, key::PC_TILT_SAT) / 100.0;
            dv += pt.p * b.num(app, key::PC_PRESS_BRI) / 100.0 + pt.tilt * b.num(app, key::PC_TILT_BRI) / 100.0;
            let sec =
                (pt.p * b.num(app, key::PC_PRESS_SEC) + pt.tilt * b.num(app, key::PC_TILT_SEC) + rng.f() * b.num(app, key::PC_STROKE_SEC))
                    / 100.0;
            col = [0, 1, 2].map(|c| col[c] + (look.second[c] - col[c]) * sec.min(1.0));
        }
        if dh != 0.0 || ds != 0.0 || dv != 0.0 {
            col = hsv_jitter(col, dh, ds, dv);
        }
        let dk = b.num(app, key::DARKEN) / 100.0;
        if dk > 0.0 {
            let dd = b.dynm(app, key::DARKEN_DYN);
            // The colour ends up black at 100 %; a sensor takes the amount from 0 up to it.
            let amount = dk * if dd.src != 0 { dynf(app, dd, &pt, rng.f(), idx, fade) } else { 1.0 };
            col = col.map(|v| v * (1.0 - amount.clamp(0.0, 1.0)));
        }
        let pick = match app {
            CSP | KILN if b.on(app, key::MIX_ON) => {
                (1.0 - b.num(app, key::PAINT_AMOUNT) / 100.0 * 0.8) * dynf(app, b.dynm(app, key::WET_DYN), &pt, rng.f(), idx, fade)
            }
            PS if b.on(app, key::MIX_ON) => b.num(app, key::PS_WET) / 100.0 * b.num(app, key::PS_MIX) / 100.0,
            PC => b.num(app, key::PC_PULL) / 100.0 * 0.7 + b.num(app, key::PC_DILUTION) / 100.0 * 0.3,
            _ => 0.0,
        };
        if pick > 0.0 {
            let bgc = under(pt.x, pt.y);
            col = [0, 1, 2].map(|c| col[c] + (bgc[c] - col[c]) * pick.min(1.0) * (at / total).min(1.0).sqrt());
        }
        let mut dry = 0.0;
        if let Some(w) = &mut self.wet {
            let wd = b.dynm(app, key::WET_DYN);
            // Only a Wetness with a source draws a random number, so other wet brushes keep their stamps.
            if wd.src != 0 {
                w.set_pickup(dynf(app, wd, &pt, rng.f(), idx, fade));
            }
            let ld = b.dynm(app, key::WET_LOAD_DYN);
            if ld.src != 0 {
                w.set_feed(dynf(app, ld, &pt, rng.f(), idx, fade));
            }
            let out = w.step(col, under, (pt.x, pt.y), s * 0.5, at);
            col = out.colour;
            cap *= out.cover;
            dry = out.dry;
        }
        if super::engines::kind(app, b) == super::engines::NORMAL {
            col =
                super::engines::normal_colour(b.pick(app, key::NORMAL_SRC) == 1, b.num(app, key::NORMAL_FLAT) / 100.0, dir, pt.tilt, pt.az);
        }
        let depth = (b.num(app, key::GRAIN_DEPTH) / 100.0
            * dynf(app, gd_d, &pt, rng.f(), idx, fade)
            * (1.0 + b.num(app, key::PC_PRESS_BLEED) / 100.0 * (1.0 - pt.p) + b.num(app, key::PC_TILT_BLEED) / 100.0 * pt.tilt))
            .max(dry);
        let mut n = b.num(app, key::COUNT).round().max(1.0) as i32;
        let cj = b.num(app, key::COUNT_JITTER) / 100.0;
        if cj > 0.0 {
            n = (n as f32 * (1.0 - cj * rng.f())).round().max(1.0) as i32;
        }
        let (nx_, ny_) = (-dir.sin(), dir.cos());
        let moving = b.on(app, key::GRAIN_MOVING);
        // A grain fixed to the canvas cannot turn per stamp: it would tear where two stamps overlap.
        let turns = moving && app == KILN && b.on(app, key::GRAIN_TURN);
        let hd = b.dynm(app, key::HARDNESS_DYN);
        // Only a Hardness dynamic with a source draws a random number, so other brushes keep their stamps.
        let hard = b.num(app, key::HARDNESS) / 100.0 * if hd.src != 0 { dynf(app, hd, &pt, rng.f(), idx, fade) } else { 1.0 };
        let sh = b.num(app, key::SHARPNESS) / 100.0;
        let sharp = if sh > 0.0 {
            let sd = b.dynm(app, key::SHARPNESS_DYN);
            (sh * if sd.src != 0 { dynf(app, sd, &pt, rng.f(), idx, fade) } else { 1.0 }).clamp(0.0, 0.99)
        } else {
            0.0
        };
        let soft = b.num(app, key::SHARP_SOFTEN) / 100.0;
        // An animated tip steps to its next frame each stamp, or picks one by chance, pressure or direction. Only an
        // animated brush draws a random number, so other brushes keep their stamps.
        let frames = if b.pics[0].frames.is_empty() { 1 } else { b.pics[0].frames.len() + 1 };
        let at_frame = |t: f32| ((t.clamp(0.0, 1.0) * frames as f32) as u32).min(frames as u32 - 1);
        let frame = match if frames > 1 && app == KILN { b.pick(app, key::TIP_ANIM) } else { 0 } {
            1 => (idx % frames) as u32,
            2 => at_frame(rng.f()),
            3 => at_frame(pt.p),
            4 => at_frame(dir.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU),
            _ => 0,
        };
        let mut seed = self.seed.wrapping_mul(0x2C1B_3C6D) ^ (idx as u32).wrapping_mul(0x9E37_79B9);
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
                seed = seed.wrapping_add(0x6D2B_79F5);
                seed
            },
        };
        if let Some(curve) = super::engines::CurveLines::of(app, b) {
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
        for _ in 0..n {
            let (mut x, mut y) = (pt.x, pt.y);
            if matches!(app, PS | KILN) {
                let sc = b.num(app, key::SCATTER) / 100.0 * dynf(app, sc_d, &pt, rng.f(), idx, fade);
                let o = (rng.f() * 2.0 - 1.0) * sc * s;
                x += nx_ * o;
                y += ny_ * o;
                if b.on(app, key::SCATTER_BOTH) {
                    let o2 = (rng.f() * 2.0 - 1.0) * sc * s;
                    x += dir.cos() * o2;
                    y += dir.sin() * o2;
                }
            }
            if app == PC {
                let jt = b.num(app, key::PC_JITTER) / 100.0;
                if jt > 0.0 {
                    let o = (rng.f() * 2.0 - 1.0) * jt * s * 1.5;
                    x += nx_ * o;
                    y += ny_ * o;
                }
            }
            let g = if moving { (x, y) } else { (0.0, 0.0) };
            if matches!(app, CSP | KILN) && b.on(app, key::SPRAY_ON) {
                let sd = b.dynm(app, key::SPRAY_DENSITY_DYN);
                let k = (b.num(app, key::SPRAY_DENSITY) * dynf(app, sd, &pt, rng.f(), idx, fade)).round().max(1.0) as i32;
                let ps = s * b.num(app, key::SPRAY_SIZE) / 100.0 * dynf(app, b.dynm(app, key::SPRAY_SIZE_DYN), &pt, rng.f(), idx, fade);
                let ex = 0.5 + b.num(app, key::SPRAY_DEV) / 100.0 * 2.0;
                for _ in 0..k {
                    let (a, rr) = (rng.f() * std::f32::consts::TAU, rng.f().powf(ex) * s * 0.5);
                    let pa = match b.pick(app, key::SPRAY_DIR) {
                        1 => rng.f() * std::f32::consts::TAU,
                        2 => dir,
                        _ => ang,
                    };
                    out.push(dab(x + a.cos() * rr, y + a.sin() * rr, (ps * 0.5).max(0.3), pa, g));
                }
            } else if !self.hairs.is_empty() {
                let (sin, cos) = ang.sin_cos();
                let (r, wide) = (s * 0.5, s * b.num(app, key::BRISTLE_SIZE) / 100.0 * 0.5);
                let dry = b.num(app, key::BRISTLE_DRY) / 100.0;
                let reach = size * (2.0 + HAIR_REACH * (1.0 - dry) * (1.0 - dry));
                let jit = b.num(app, key::BRISTLE_JIT) / 100.0;
                let hsv = [b.num(app, key::HUE_JIT) / 100.0, b.num(app, key::SAT_JIT) / 50.0, b.num(app, key::BRI_JIT) / 50.0];
                for h in &self.hairs {
                    // Paint left on this hair: each runs out at its own pace, so the stroke breaks into streaks.
                    // Squared, so a hair holds its paint for a while and then gives out.
                    let ink = if dry > 0.0 { 1.0 - (at / (reach * h.ink)).powi(2) } else { 1.0 };
                    if ink <= 0.0 {
                        continue;
                    }
                    let (u, v) = (h.u * r, h.v * r * round);
                    let (hx, hy) = (x + u * cos - v * sin, y + u * sin + v * cos);
                    // Every hair holds a slightly different shade of the paint, more as the hairs are less even.
                    let shade = hsv_jitter(col, h.jit[0] * hsv[0], h.jit[1] * hsv[1], h.jit[2] * (hsv[2] + 0.25 * jit));
                    let d = dab(hx, hy, (wide * h.width).max(0.35), ang, g);
                    out.push(Dab { cap: d.cap * ink, col: shade, ..d });
                }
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

/// Where `paint` lays a stroke down: a whole picture (`Buf`) or only the pixels a stroke touches (Paint).
pub trait Store {
    fn size(&self) -> (usize, usize);
    /// None where the stroke may not paint (outside a selection).
    fn get(&mut self, x: usize, y: usize) -> Option<Px>;
    fn set(&mut self, x: usize, y: usize, px: Px);
    /// The picture at (x, y) as it stands now, stroke included, premultiplied: what a smearing brush pushes along.
    fn shown(&mut self, x: usize, y: usize) -> Option<[f32; 4]>;
}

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
impl Store for Buf {
    fn size(&self) -> (usize, usize) {
        (self.w, self.h)
    }
    fn get(&mut self, x: usize, y: usize) -> Option<Px> {
        let i = y * self.w + x;
        Some(Px { a: self.a[i], c: self.c[i], dual: self.dual[i], whole: false })
    }
    fn set(&mut self, x: usize, y: usize, px: Px) {
        let i = y * self.w + x;
        (self.a[i], self.c[i], self.dual[i]) = (px.a, px.c, px.dual);
    }
    fn shown(&mut self, x: usize, y: usize) -> Option<[f32; 4]> {
        let i = y * self.w + x;
        let c = self.c[i];
        Some([c[0], c[1], c[2], self.a[i]])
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
    moving: f32,
    invert: bool,
    contrast: f32,
    brightness: f32,
    /// Krita's soft texturing: read the texture from a blurrier copy.
    blur: f32,
    /// The texture cut at its low and high points, when the cutoff is set to the texture.
    cut: Option<(f32, f32)>,
}
impl Grain {
    fn new(app: u8, b: &Brush) -> Grain {
        let (sin, cos) = b.num(app, key::GRAIN_ROTATION).to_radians().sin_cos();
        Grain {
            scale: (b.num(app, key::GRAIN_SCALE) / 100.0).max(0.01),
            sin,
            cos,
            moving: if app == PC { b.num(app, key::PC_GRAIN_MOVEMENT) / 100.0 } else { 1.0 },
            invert: b.on(app, key::GRAIN_INVERT),
            contrast: 1.0 + b.num(app, key::GRAIN_CONTRAST) / 50.0 * if b.on(app, key::GRAIN_EMPH) { 1.6 } else { 1.0 },
            // The neutral point moves the grey that counts as the middle (50 % leaves the texture as it is).
            brightness: b.num(app, key::GRAIN_BRIGHTNESS) / 300.0 + 0.5 - b.num(app, key::GRAIN_NEUTRAL) / 100.0,
            blur: if b.on(app, key::GRAIN_SOFT) { 3.0 } else { 1.0 },
            cut: (b.pick(app, key::GRAIN_CUTOFF) == 1).then(|| cutoff_range(b, app)),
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
    /// The grain at canvas pixel (x, y) under stamp `d`, with `(sin, cos)` from `turned`.
    fn at(&self, g: &Mips, x: f32, y: f32, d: &Dab, (sin, cos): (f32, f32)) -> f32 {
        let (px, py) = (x - d.g.0 * self.moving, y - d.g.1 * self.moving);
        let (rx, ry) = (px * cos - py * sin, px * sin + py * cos);
        let full = g.full();
        // Below 100 % scale one canvas pixel spans several grain pixels.
        let mut v = g.sample(rx / (full.w as f32 * self.scale), ry / (full.h as f32 * self.scale), true, self.blur / self.scale);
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

/// The low and high cutoff points, 0 to 1, with the high one kept above the low one.
fn cutoff_range(b: &Brush, app: u8) -> (f32, f32) {
    let lo = b.num(app, key::GRAIN_CUT_LO) / 100.0;
    (lo, (b.num(app, key::GRAIN_CUT_HI) / 100.0).max(lo + 0.01))
}
/// `v` stretched so `lo` is 0 and `hi` is 1, clamped.
fn cut(v: f32, (lo, hi): (f32, f32)) -> f32 {
    ((v - lo) / (hi - lo)).clamp(0.0, 1.0)
}

/// Below this short radius, a round Kiln Paint tip's edge is worked out from 4 × 4 points per pixel instead of
/// one: a one-point edge on a brush a few pixels wide looks stepped (QA-0008).
const SAMPLED_RADIUS: f32 = 2.5;
const SAMPLES: usize = 4;

/// How much of the pixel whose centre is (dx, dy) from the stamp's centre Kiln Paint's round tip covers, 0 to 1.
/// `radius` is half the tip's length; `roundness` below 1 makes it a flat tip turned by `angle` (radians).
pub fn tip_cover(dx: f32, dy: f32, radius: f32, roundness: f32, angle: f32, hardness: f32) -> f32 {
    let roundness = roundness.clamp(0.05, 1.0);
    let minor = radius * roundness;
    if minor >= SAMPLED_RADIUS {
        return edge(signed_distance(dx, dy, radius, roundness, angle), minor, hardness);
    }
    // Small tips: the share of points inside, each weighed by the softness.
    let mut sum = 0.0;
    for j in 0..SAMPLES {
        for i in 0..SAMPLES {
            let (ox, oy) = ((i as f32 + 0.5) / SAMPLES as f32 - 0.5, (j as f32 + 0.5) / SAMPLES as f32 - 0.5);
            let s = signed_distance(dx + ox, dy + oy, radius, roundness, angle);
            if s < 0.0 {
                sum += softness(-s, minor, hardness);
            }
        }
    }
    sum / (SAMPLES * SAMPLES) as f32
}

/// The distance in pixels from the tip's edge, negative inside, for a round or flat (elliptic) tip.
fn signed_distance(dx: f32, dy: f32, radius: f32, roundness: f32, angle: f32) -> f32 {
    if roundness >= 0.999 {
        return (dx * dx + dy * dy).sqrt() - radius;
    }
    let (sin, cos) = angle.sin_cos();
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
fn edge(signed: f32, minor: f32, hardness: f32) -> f32 {
    let aa = (0.5 - signed).clamp(0.0, 1.0);
    if aa <= 0.0 { 0.0 } else { aa * softness((-signed).max(0.0), minor, hardness) }
}

/// 1 deep inside, fading to 0 at the edge over the soft band. The band is (1 - hardness)² of the radius, so high
/// hardness stays crisp on big brushes (85 % on a 130 px brush was a 10 px blur before, QA-0008) and low hardness
/// still fades all the way in.
fn softness(depth: f32, minor: f32, hardness: f32) -> f32 {
    let h = 1.0 - hardness.clamp(0.0, 1.0);
    let band = minor * h * h;
    if band <= 1.0 {
        return 1.0;
    }
    let t = (depth / band).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Marks a pixel a stamp lays nothing on, in the coverage `paint_on` works out before laying a stamp.
const SKIP: f32 = -1.0;
/// Stamps covering at least this many pixels work out their coverage on every core (a big textured tip lagged).
const PARALLEL_STAMP: usize = 96 * 96;

/// Lays the stamps into `buf`. Returns the pixels it may have changed, as (x0, y0, x1, y1) inclusive, or None.
/// How close to its opacity a stroke's coverage must get at the middle of a stamp to count as covering.
const NEARLY_COVERED: f32 = 0.02;

pub fn paint<S: Store>(app: u8, b: &Brush, pics: &Pics, buf: &mut S, dabs: &[Dab]) -> Option<(usize, usize, usize, usize)> {
    paint_on(app, b, pics, None, buf, dabs)
}

/// `paint`, with the stamps catching on `paper` (canvas pixels in `buf`).
pub fn paint_on<S: Store>(
    app: u8,
    b: &Brush,
    pics: &Pics,
    paper: Option<&Paper>,
    buf: &mut S,
    dabs: &[Dab],
) -> Option<(usize, usize, usize, usize)> {
    let kiln = app == KILN;
    let round_tip = app != PC && b.pick(app, key::TIP_KIND) == super::settings::ROUND_TIP;
    let rough = if kiln { b.num(app, key::EDGE_ROUGH) / 100.0 } else { 0.0 };
    let speckle = if kiln { b.num(app, key::SPECKLE) / 100.0 } else { 0.0 };
    let smudge = super::engines::Smudge::of(app, b);
    let deform = super::engines::Deform::of(app, b);
    let hatch = super::engines::Hatch::of(app, b);
    let grid = super::engines::Grid::of(app, b);
    let mut moved: Vec<(usize, usize, [f32; 4])> = vec![];
    let grain_on = b.on(app, key::GRAIN_ON);
    let grain = Grain::new(app, b);
    let invert = b.on(app, key::PC_INVERT_SHAPE);
    let mode = if app == PC { b.pick(app, key::PC_RENDER) } else { 0 };
    let tblend = b.pick(app, key::GRAIN_BLEND);
    let spikes = b.num(app, key::TIP_SPIKES).round();
    let gauss = b.on(app, key::TIP_GAUSS);
    let density = b.num(app, key::TIP_DENSITY) / 100.0;
    let tip_mode = b.pick(app, key::TIP_MODE);
    let strength = b.num(app, key::TIP_LIGHTNESS) / 100.0;
    let pattern = kiln && b.pick(app, key::COLOR_SRC) == super::settings::SRC_PATTERN;
    let tex_tint = kiln && grain_on && tblend >= super::settings::TEX_TINT;
    // Some stamps colour each pixel on its own (a coloured tip, a texture that tints, a pattern colour source).
    let colourful = tip_mode > 0 || tex_tint || pattern;
    let smear_colour = if smudge.amount > 0.0 && colourful { b.num(app, key::SMEAR_COLOUR) / 100.0 } else { 0.0 };
    let cut_brush = (grain_on && b.pick(app, key::GRAIN_CUTOFF) == 2).then(|| cutoff_range(b, app));
    let aa = if app == CSP { b.pick(app, key::ANTIALIAS) } else { 2 };
    let (w, h) = buf.size();
    let mut touched: Option<(usize, usize, usize, usize)> = None;
    let mut cover: Vec<f32> = vec![];
    for d in dabs {
        // Spikes and a Gaussian fade are worked out per pixel, which the smooth round edge does not do.
        let smooth_round = kiln && round_tip && !d.dual && spikes < 2.5 && !gauss;
        let hard = d.hard;
        let speck = (d.r / 24.0).max(1.0) as i32;
        let rough = if d.dual { 0.0 } else { rough };
        let (s, c) = d.angle.sin_cos();
        let ry = (d.r * d.round).max(0.3);
        // The box around the tip turned by its angle (a round tip's edge reaches half a pixel past its radius).
        let grow = 1.0 + rough * ROUGH_REACH;
        let (ex, ey) = if smooth_round {
            (d.r.max(0.4) * grow + 1.0, d.r.max(0.4) * grow + 1.0)
        } else {
            ((d.r * c.abs() + ry * s.abs()) * grow + 1.0, (d.r * s.abs() + ry * c.abs()) * grow + 1.0)
        };
        let reach2 = ex * ex;
        let (x0, x1) = (((d.x - ex).floor() as i32).max(0), ((d.x + ex).ceil() as i32).min(w as i32 - 1));
        let (y0, y1) = (((d.y - ey).floor() as i32).max(0), ((d.y + ey).ceil() as i32).min(h as i32 - 1));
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
        let tip_texels = (tip.full().w as f32 / (2.0 * d.r.max(0.1))).max(tip.full().h as f32 / (2.0 * ry));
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
        let at = |x: usize, y: usize| -> f32 {
            let (px, py) = (x as f32 + 0.5 - d.x, y as f32 + 0.5 - d.y);
            if smooth_round && px * px + py * py > reach2 {
                return SKIP;
            }
            let (dx, dy, lx, ly) = local(x, y);
            if !smooth_round && (lx.abs() > 1.0 || ly.abs() > 1.0) {
                return SKIP;
            }
            let mut m = if smooth_round {
                tip_cover(dx, dy, d.r.max(0.4), d.round, d.angle, hard)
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
                tip.sample(lx * 0.5 + 0.5, ly * 0.5 + 0.5, false, tip_texels)
            };
            if invert && !d.dual {
                m = if lx * lx + ly * ly <= 1.0 { 1.0 - m } else { 0.0 };
            }
            if m <= 0.002 {
                return SKIP;
            }
            if d.dual {
                return m;
            }
            if round_tip && density < 0.999 && hash01(x as i32, y as i32, d.seed ^ 0x5DEE_CE66) > density {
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
            if aa == 0 {
                m = if m > 0.5 { 1.0 } else { 0.0 };
            }
            if d.sharp > 0.0 {
                // A threshold over the tip; Soften edge widens the step it makes.
                m = ((m - d.sharp) / (d.soft + 0.02) + 0.5).clamp(0.0, 1.0);
                if m <= 0.002 {
                    return SKIP;
                }
            }
            if grain_on {
                let g = grain.at(&pics.grain, x as f32, y as f32, d, turned);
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
                let g = grain.at(&pics.grain, x as f32, y as f32, d, turned);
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
        let bw = x1 - x0 + 1;
        cover.clear();
        cover.resize(bw * (y1 - y0 + 1), SKIP);
        let fill = |(row, line): (usize, &mut [f32])| {
            for (i, v) in line.iter_mut().enumerate() {
                *v = at(x0 + i, y0 + row);
            }
        };
        if cover.len() >= PARALLEL_STAMP {
            use rayon::prelude::*;
            cover.par_chunks_mut(bw).enumerate().for_each(fill);
        } else {
            cover.chunks_mut(bw).enumerate().for_each(fill);
        }
        if let Some(df) = deform.filter(|_| !d.dual) {
            df.stamp(buf, d, &cover, (x0, y0, x1, y1), &mut moved);
            continue;
        }
        if smudge.amount > 0.0 && !d.dual {
            // Gradient smudge: the tip's colours are smeared in as well, at the Smear colour rate.
            let inks: Vec<[f32; 3]> = if smear_colour > 0.0 {
                (0..cover.len()).map(|i| if cover[i] < 0.0 { d.col } else { tone(x0 + i % bw, y0 + i / bw, cover[i]) }).collect()
            } else {
                vec![]
            };
            smear_stamp(buf, d, &cover, (x0, y0, x1, y1), &smudge, (&inks, smear_colour), &mut moved);
            continue;
        }
        for y in y0..=y1 {
            for x in x0..=x1 {
                let m = cover[(y - y0) * bw + x - x0];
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
                if kiln {
                    // Paint's flow: each stamp closes part of the gap to the stroke's strength, so a stroke darkens
                    // where it crosses itself but never past its opacity; full flow paints straight at it.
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
                    continue;
                }
                let m = (m * d.alpha).min(1.0);
                if m <= 0.0 {
                    continue;
                }
                match mode {
                    1 | 4 => {
                        let na = a.max(m);
                        let sc = if a > 0.0 { [0, 1, 2].map(|k| px.c[k] / a) } else { ink };
                        let t = if mode == 4 { m * 0.5 } else { m };
                        let col = [0, 1, 2].map(|k| sc[k] + (ink[k] - sc[k]) * t);
                        px.c = col.map(|v| v * na);
                        px.a = na;
                    }
                    2 | 5 => {
                        let m = (m * 1.6).min(1.0);
                        let col = if mode == 5 && a > 0.0 { [0, 1, 2].map(|k| ink[k] * 0.6 + px.c[k] / a * 0.4) } else { ink };
                        for k in 0..3 {
                            px.c[k] = col[k] * m + px.c[k] * (1.0 - m);
                        }
                        px.a = m + a * (1.0 - m);
                    }
                    _ => {
                        for k in 0..3 {
                            px.c[k] = ink[k] * m + px.c[k] * (1.0 - m);
                        }
                        px.a = m + a * (1.0 - m);
                    }
                }
                buf.set(x, y, px);
            }
        }
    }
    touched
}

/// Lays one stamp of a smearing brush: each pixel the stamp covers (`cover`, over the box `x0..=x1`, `y0..=y1`)
/// moves towards the picture where the last stamp was, by the stamp's strength times the smear. With soften or a
/// smudge radius it reads an average around that point, so the picture blurs as it is pushed; a dulling smudge pulls
/// every pixel towards the average colour round the stamp instead. All reads come before any write, so a stamp
/// moves the picture as it was. `moved` is scratch space kept between stamps.
fn smear_stamp<S: Store>(
    buf: &mut S,
    d: &Dab,
    cover: &[f32],
    (x0, y0, x1, y1): (usize, usize, usize, usize),
    smudge: &super::engines::Smudge,
    (inks, ink_rate): (&[[f32; 3]], f32),
    moved: &mut Vec<(usize, usize, [f32; 4])>,
) {
    use super::engines::bilinear;
    let bw = x1 - x0 + 1;
    let reach = smudge.reach(d.r);
    let strength = (d.alpha.min(1.0) * d.cap * smudge.amount).clamp(0.0, 1.0);
    // Dulling reads one colour for the whole stamp: the average round its middle.
    let dulled = if smudge.dull { smudge.average(buf, d.x, d.y, reach.max(d.r * 0.5)) } else { None };
    moved.clear();
    for y in y0..=y1 {
        for x in x0..=x1 {
            let m = cover[(y - y0) * bw + x - x0];
            if m < 0.0 {
                continue;
            }
            let Some(here) = buf.shown(x, y) else { continue };
            let (sx, sy) = (x as f32 + 0.5 + d.back.0, y as f32 + 0.5 + d.back.1);
            let src = if let Some(avg) = dulled {
                avg
            } else if reach >= 0.5 {
                // The middle and a ring of eight points around it.
                let mut sum = [0.0f32; 4];
                let mut n = 0.0;
                for k in 0..9 {
                    let (ox, oy) = if k == 0 {
                        (0.0, 0.0)
                    } else {
                        let a = k as f32 / 8.0 * std::f32::consts::TAU;
                        (a.cos() * reach, a.sin() * reach)
                    };
                    if let Some(p) = bilinear(buf, sx + ox, sy + oy) {
                        (0..4).for_each(|i| sum[i] += p[i]);
                        n += 1.0;
                    }
                }
                if n == 0.0 { here } else { sum.map(|v| v / n) }
            } else {
                bilinear(buf, sx, sy).unwrap_or(here)
            };
            let t = m.min(1.0) * strength;
            let mut p: [f32; 4] = smudge.blend(here, src, t);
            if ink_rate > 0.0 {
                // Colour added to the smear: towards the tip's colour, fully opaque.
                let add = (m.min(1.0) * d.alpha.min(1.0) * d.cap * ink_rate).clamp(0.0, 1.0);
                let ink = inks[(y - y0) * bw + x - x0];
                p = [p[0] + (ink[0] - p[0]) * add, p[1] + (ink[1] - p[1]) * add, p[2] + (ink[2] - p[2]) * add, p[3] + (1.0 - p[3]) * add];
            }
            moved.push((x, y, p));
        }
    }
    for &(x, y, p) in moved.iter() {
        if let Some(mut px) = buf.get(x, y) {
            px.a = p[3];
            px.c = [p[0], p[1], p[2]];
            px.whole = true;
            buf.set(x, y, px);
        }
    }
}

/// How far the Blur brush reaches, as a fraction of its size at full strength.
const BLUR_REACH: f32 = 0.25;
/// The most pixels a blur reaches.
const BLUR_MOST: usize = 64;

/// Whether the brush lays no paint of its own and only moves or blends what is there: a wet brush with no paint
/// loaded (Blender) or a smearing brush (Smudge, Blur).
pub fn carries_no_paint(app: u8, b: &Brush) -> bool {
    app == KILN
        && ((b.on(app, key::WET_ON) && b.num(app, key::WET_LOAD) <= 0.0)
            || b.num(app, key::SMEAR) > 0.0
            || super::engines::Deform::of(app, b).is_some())
}

/// The Blur brush's radius in pixels, or None for a brush that is not a pure blur (no paint of its own, no drag).
pub fn blur_radius(app: u8, b: &Brush) -> Option<usize> {
    let pure = app == KILN && b.on(app, key::WET_ON) && b.num(app, key::WET_LOAD) <= 0.0 && b.num(app, key::WET_DRAG) <= 0.0;
    let amount = b.num(app, key::WET_BLUR) / 100.0;
    (pure && amount > 0.0).then(|| ((b.num(app, key::SIZE) * BLUR_REACH * amount).round() as usize).clamp(1, BLUR_MOST))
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
    if r == 0 {
        return src.to_vec();
    }
    let mut tmp = vec![0.0; w * h];
    let mut out = vec![0.0; w * h];
    let k = 1.0 / (2 * r + 1) as f32;
    for y in 0..h {
        let row = &src[y * w..(y + 1) * w];
        let mut s: f32 = (0..=r).map(|i| row[i.min(w - 1)]).sum::<f32>() + row[0] * r as f32;
        for x in 0..w {
            tmp[y * w + x] = s * k;
            s += row[(x + r + 1).min(w - 1)] - row[x.saturating_sub(r)];
        }
    }
    for x in 0..w {
        let mut s: f32 = (0..=r).map(|i| tmp[i.min(h - 1) * w + x]).sum::<f32>() + tmp[x] * r as f32;
        for y in 0..h {
            out[y * w + x] = s * k;
            s += tmp[(y + r + 1).min(h - 1) * w + x] - tmp[y.saturating_sub(r) * w + x];
        }
    }
    out
}

pub fn blend(mode: usize, s: f32, d: f32) -> f32 {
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

/// The blend modes that are not a colour formula: paint goes behind what is there, or clears it.
pub const BEHIND: usize = 17;
pub const CLEAR: usize = 18;

/// How a stroke's coverage becomes what shows: dual tip, noise and the opacity cap. Read once per stroke.
pub struct Finish {
    app: u8,
    op: f32,
    mode: usize,
    pub blend: usize,
    dual_on: bool,
    dmode: usize,
    noise: bool,
}
impl Finish {
    pub fn new(app: u8, b: &Brush) -> Finish {
        Finish {
            app,
            op: b.num(app, key::OPACITY) / 100.0,
            mode: if app == PC { b.pick(app, key::PC_RENDER) } else { 0 },
            blend: b.pick(app, key::BLEND),
            dual_on: b.on(app, key::DUAL_ON),
            dmode: b.pick(app, key::DUAL_BLEND),
            noise: app == PS && b.on(app, key::NOISE),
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
    /// How opaque the stroke is at (x, y), from its coverage after `dual` and any wet edge.
    pub fn alpha(&self, a: f32, x: usize, y: usize) -> f32 {
        let mut al = a;
        if self.noise && al > 0.02 && al < 0.98 {
            let n = (((x * 7919 + y * 104_729) ^ (x * y)) % 97) as f32 / 97.0;
            al *= 0.6 + 0.8 * n;
        }
        // Kiln Paint already holds each stroke under its opacity while painting.
        if self.app == KILN {
            return al.clamp(0.0, 1.0);
        }
        if self.mode == 3 { al * self.op } else { al.min(self.op) }.clamp(0.0, 1.0)
    }
}

/// The stroke's own colour at a pixel, darkened by a wet edge.
pub fn colour(px: &Px, dark: f32) -> [f32; 3] {
    if px.a > 0.0 { [0, 1, 2].map(|k| (px.c[k] / px.a * (1.0 - dark)).clamp(0.0, 1.0)) } else { [0.0; 3] }
}

/// Whether the brush pools paint at its edges (wet or watercolour edges), which needs the whole stroke at once.
pub fn has_edges(app: u8, b: &Brush, done: bool) -> bool {
    (app == PS && b.on(app, key::PS_WET_EDGES))
        || (matches!(app, CSP | KILN) && b.on(app, key::WC_ON) && (done || !b.on(app, key::WC_RELEASE)))
        || (app == PC && (b.num(app, key::PC_WET_EDGES) > 0.0 || b.num(app, key::PC_BURNT) > 0.0))
}

/// Wet and watercolour edges over a `w` × `h` block of coverage (after `Finish::dual`): changes `a` and returns how
/// much darker each pixel gets. `scale` is the preview's zoom (1 when painting).
pub fn edges(app: u8, b: &Brush, a: &mut Vec<f32>, w: usize, h: usize, scale: f32) -> Vec<f32> {
    let mut dark = vec![0.0f32; a.len()];
    let rad = if matches!(app, CSP | KILN) {
        (b.num(app, key::WC_RANGE) * scale).max(1.0)
    } else {
        (b.num(app, key::SIZE) * scale * 0.18).max(1.5)
    } as usize;
    let bl = box_blur(a, w, h, rad);
    // Read once: a setting lookup goes through two string maps, far too slow for every pixel.
    let (wc_opacity, wc_dark) = (b.num(app, key::WC_OPACITY) / 100.0, b.num(app, key::WC_DARK) / 100.0 * 0.6);
    let (wet, burnt) = (b.num(app, key::PC_WET_EDGES) / 100.0, b.num(app, key::PC_BURNT) / 100.0 * 0.7);
    for i in 0..a.len() {
        if a[i] <= 0.0 {
            continue;
        }
        let edge = ((a[i] - bl[i]) * 3.0).clamp(0.0, 1.0);
        match app {
            PS => {
                a[i] *= 0.5 + 0.5 * edge;
                dark[i] = edge * 0.15;
            }
            CSP | KILN => {
                a[i] *= 1.0 - wc_opacity * (1.0 - edge);
                dark[i] = edge * wc_dark;
            }
            _ => {
                a[i] = a[i] * (1.0 - wet * 0.5) + bl[i] * wet * 0.5;
                dark[i] = edge * burnt;
            }
        }
    }
    if matches!(app, CSP | KILN) && b.num(app, key::WC_BLUR) > 0.0 {
        *a = box_blur(a, w, h, (b.num(app, key::WC_BLUR) * scale) as usize);
    }
    dark
}

/// Thick paint (impasto, QA-0208): the stroke's coverage is its height, and light from one side brightens the
/// slopes that face it and shades the others, so ridges, edges and bristle marks stand out. Each stroke is lit by its own thickness (Paint keeps no height layer).
pub struct Relief {
    strength: f32,
    light: (f32, f32),
}
impl Relief {
    /// None when the brush has no impasto (Kiln Paint brushes only).
    pub fn new(app: u8, b: &Brush) -> Option<Relief> {
        let strength = if app == KILN { b.num(app, key::IMPASTO) / 100.0 } else { 0.0 };
        if strength <= 0.0 {
            return None;
        }
        let (s, c) = b.num(app, key::IMPASTO_LIGHT).to_radians().sin_cos();
        // Screen y grows downwards, so a light from the top (90°) is towards -y.
        Some(Relief { strength, light: (c, -s) })
    }
    /// How much lighter (above 0) or darker (below 0) each pixel of a `w` × `h` block of coverage looks, -1 to 1.
    pub fn shade(&self, a: &[f32], w: usize, h: usize) -> Vec<f32> {
        // A one-pixel blur first: the anti-aliased edge alone would light as a hard one-pixel line.
        let hb = box_blur(a, w, h, 1);
        let at = |x: usize, y: usize| hb[y * w + x];
        let mut out = vec![0.0f32; w * h];
        for y in 0..h {
            for x in 0..w {
                if a[y * w + x] <= 0.0 {
                    continue;
                }
                let gx = (at((x + 1).min(w - 1), y) - at(x.saturating_sub(1), y)) * 0.5;
                let gy = (at(x, (y + 1).min(h - 1)) - at(x, y.saturating_sub(1))) * 0.5;
                // A slope that falls towards the light (rises away from it) faces it.
                let facing = -(gx * self.light.0 + gy * self.light.1);
                out[y * w + x] = (facing * RELIEF_GAIN * self.strength).clamp(-1.0, 1.0);
            }
        }
        out
    }
}
/// How strongly a slope of the stroke's coverage catches light at full impasto.
const RELIEF_GAIN: f32 = 6.0;

/// `col` lit by `shade` (from `Relief::shade`): towards white on the lit side, towards black in the shade.
pub fn lit(col: [f32; 3], shade: f32) -> [f32; 3] {
    if shade >= 0.0 { col.map(|v| v + (1.0 - v) * shade * 0.7) } else { col.map(|v| v * (1.0 + shade * 0.6)) }
}

/// Watercolour granulation, 0 to 1 (Kiln Paint brushes only).
pub fn granulation(app: u8, b: &Brush) -> f32 {
    if app == KILN { (b.num(app, key::GRANULATE) / 100.0).clamp(0.0, 1.0) } else { 0.0 }
}

/// Opacity `al` where the paper is `height` high (0 valley to 1 peak), with granulation `g`: the pigment settles into
/// the valleys and thins on the peaks (QA-0208).
pub fn settle(al: f32, g: f32, height: f32) -> f32 {
    (al * (1.0 + g * (0.5 - height.clamp(0.0, 1.0)) * 1.2)).clamp(0.0, 1.0)
}

/// How far (pixels) a watercolour stroke runs out into dry paper when the pen lifts; 0 when it does not bleed.
pub fn bleed_reach(app: u8, b: &Brush) -> f32 {
    if app == KILN { b.num(app, key::BLEED) / 100.0 * b.num(app, key::SIZE) * 0.5 } else { 0.0 }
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

pub fn compose(app: u8, b: &Brush, bufs: &[Buf], look: &Look, done: &[bool], scale: f32) -> Vec<u8> {
    let (w, h) = (bufs[0].w, bufs[0].h);
    let mut out = vec![0u8; w * h * 4];
    let fin = Finish::new(app, b);
    let relief = Relief::new(app, b);
    let gran = granulation(app, b);
    let paper = (gran > 0.0).then(|| Paper::builtin(super::tips::GRAINS[0], 1.0, 0.0));
    let mut done_a: Vec<(Vec<f32>, Vec<f32>, Vec<f32>)> = vec![];
    for (si, buf) in bufs.iter().enumerate() {
        let mut a: Vec<f32> = buf.a.iter().zip(&buf.dual).map(|(&a, &d)| fin.dual(a, d)).collect();
        let dark = if has_edges(app, b, done[si]) { edges(app, b, &mut a, w, h, scale) } else { vec![0.0; a.len()] };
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
            let mut al = fin.alpha(a[i], x, y);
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
                m => [0, 1, 2].map(|k| {
                    let bl = blend(m, col[k], under[k]);
                    under[k] + (bl - under[k]) * al
                }),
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

pub fn render(app: u8, b: &Brush, w: usize, h: usize, look: &Look) -> Vec<u8> {
    let scale = (h as f32 * 0.16 / b.num(app, key::SIZE).max(1.0)).min(1.0);
    let pics = Pics::new(b.mask(0), b.mask(1), b.mask(2));
    let plan = plan(app, b, w as f32, h as f32, scale, look);
    let mut bufs = [Buf::new(w, h), Buf::new(w, h)];
    for (k, buf) in bufs.iter_mut().enumerate() {
        paint(app, b, &pics, buf, &plan[k]);
    }
    compose(app, b, &bufs, look, &[true, true], scale)
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/brush/engine/tests.rs"]
mod tests;
