//! Where the stamps of a stroke go, and what each one is like.

use kiln_base::geom::short_turn;

use crate::brush::Brush;
use crate::chance::Rng;
use crate::dab::{Dab, Look};
use crate::engines::bristles::{self, Hairs};
use crate::engines::lines::Other;
use crate::engines::{self, CurveLines};
use crate::hue::hsv_jitter;
use crate::point::{Point, followed, reversed};
use crate::settings::{DIR, FADE, FROM_GRADIENT, PRESS, RAND, SPEED, TILT, key};
use crate::wet::{Carry, Under, Wet};

/// How far (in pixels) the stroke's direction takes to follow a new heading: it closes about two thirds of the turn
/// over this much line.
const DIR_SPAN: f32 = 6.0;

/// Lays stamps along a stroke, one piece of the line at a time. Settings that need the stroke's whole length (fall off,
/// charge, colour pick-up) guess it.
#[derive(Clone)]
pub struct Planner {
    rng: Rng,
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
    start: Option<Point>,
    far: f32,
    /// The first pieces of the line, kept while a tip that follows it waits for a heading (see `walk`); `going` once
    /// it has one.
    held: Vec<(Point, Point)>,
    going: bool,
}

impl Planner {
    /// `seed` picks the stroke's random numbers: mirrored copies of one stroke share it, so they match.
    pub fn new(b: &Brush, seed: u32) -> Planner {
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
        !self.going && self.other.is_none() && b.follow(key::ANGLE_BY).inputs & DIR != 0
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
    pub fn walk(&mut self, b: &Brush, look: &Look, a: Point, z: Point, under: &Under, out: &mut Vec<Dab>) {
        self.walk_on(b, look, a, z, under, out);
        self.lay_hairs(b, under, out);
    }

    /// The hairs of a bristle brush for every stamp since the last call. A line that comes in many short pieces calls
    /// `walk_on` for each and this once: together they are enough work to share between the cores.
    pub fn lay_hairs(&mut self, b: &Brush, under: &Under, out: &mut Vec<Dab>) {
        self.hairs.lay(b, under, out);
    }

    /// `walk`, without the hairs of a bristle brush yet (`lay_hairs`).
    pub fn walk_on(&mut self, b: &Brush, look: &Look, a: Point, z: Point, under: &Under, out: &mut Vec<Dab>) {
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
    fn advance(&mut self, b: &Brush, look: &Look, a: Point, z: Point, under: &Under, out: &mut Vec<Dab>) {
        self.going = true;
        let length = (z.x - a.x).hypot(z.y - a.y);
        if let Some(o) = &mut self.other {
            o.walk(b, look, a, z, out);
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
            Point {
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
        while self.at <= to {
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
            let ds = b.num(key::DUAL_SIZE).max(0.6);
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

    /// One more stamp where the pen rests, without moving along the stroke, as for a click held in place.
    pub fn stamp_at(&mut self, b: &Brush, look: &Look, pt: Point, under: &Under, out: &mut Vec<Dab>) {
        if let Some(o) = &mut self.other {
            // Particles keep moving round a resting pen; the other engines draw nothing new.
            o.walk(b, look, pt, pt, out);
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
    fn stamp(&mut self, b: &Brush, look: &Look, pt: Point, under: &Under, out: &mut Vec<Dab>) -> f32 {
        let (at, idx, dir) = (self.at, self.idx, self.dir);
        let tip_dir = self.tip_dir(b, dir);
        self.p_in = self.p_in.max(pt.p);
        let mut pt = pt;
        pt.pin = self.p_in;
        pt.fuzz = self.stroke_rand;
        pt.dist = (at / (b.num(key::SIZE) * 30.0).max(1.0)).min(1.0);
        let back = self.last_xy.map_or((0.0, 0.0), |(x, y)| (x - pt.x, y - pt.y));
        self.last_xy = Some((pt.x, pt.y));
        let size = b.num(key::SIZE);
        // How long the stroke gets is not known yet: 30 brush sizes is a guess, and never shorter than drawn so far.
        let total = (size * 30.0).max(at);
        let rng = &mut self.rng;
        let flow = b.num(key::FLOW) / 100.0;
        let fade = b.num(key::FADE_STEPS);
        let (sz_d, op_d, fl_d, an_d, ro_d, sc_d, gd_d) = (
            b.follow(key::SIZE_BY),
            b.follow(key::OPACITY_BY),
            b.follow(key::FLOW_BY),
            b.follow(key::ANGLE_BY),
            b.follow(key::ROUNDNESS_BY),
            b.follow(key::SCATTER_BY),
            b.follow(key::GRAIN_DEPTH_BY),
        );
        let per_tip = b.on(key::COLOUR_PER_STAMP);
        let ends = if self.tapped { 0.0 } else { 0.45 / 100.0 };
        let ts = b.num(key::TAPER_START) * ends;
        let charge = if b.on(key::MIX_ON) { b.num(key::PAINT_AMOUNT) / 100.0 } else { 1.0 };
        let u = at / total.max(1.0);
        let rnd = rng.f();
        let mut s = size * followed(sz_d, &pt, rnd, idx, fade);
        // "Taper end" does nothing here: where the stroke ends is not known while it is drawn.
        let k = if ts > 0.0 { (u / ts).min(1.0) } else { 1.0 };
        let mut alpha = flow * followed(fl_d, &pt, rng.f(), idx, fade);
        let strength = followed(op_d, &pt, rng.f(), idx, fade);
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
        let asrc = an_d.inputs;
        if asrc & DIR != 0 {
            ang += tip_dir;
        }
        if asrc & TILT != 0 {
            ang += pt.az;
        }
        // Pressure, speed and fade turn the tip by up to half a turn (less as Lowest rises) along the curve: a
        // light touch, a fast stroke or the end of the fade turns it most; Reverse turns that round.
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
        let mut round = b.num(key::ROUNDNESS) / 100.0 * followed(ro_d, &pt, rng.f(), idx, fade);
        round = round.max(ro_d.min * b.num(key::ROUNDNESS) / 100.0);
        let sd = b.follow(key::SPACING_BY);
        self.space_k = if sd.inputs != 0 { followed(sd, &pt, rng.f(), idx, fade).max(0.01) } else { 1.0 };
        self.reach = if b.on(key::SPACING_EVEN) {
            1.0
        } else {
            // How far the flattened tip reaches along the line (a unit circle's 1 when it is round).
            let (sin, cos) = (ang - dir).sin_cos();
            (cos * cos + round * round * sin * sin).sqrt().max(0.05)
        };
        let fx = b.on(key::FLIP_X);
        let fy = b.on(key::FLIP_Y);
        let mut col = look.main;
        let fg = b.follow(key::SECOND_COLOUR_BY);
        if fg.inputs != 0 {
            let t = 1.0 - followed(fg, &pt, rng.f(), idx, fade);
            col = [0, 1, 2].map(|c| col[c] + (look.second[c] - col[c]) * t);
        }
        if b.pick(key::COLOUR_FROM) == FROM_GRADIENT {
            // Krita's gradient colour source: the brush colour runs to the second one as the sensor moves.
            let t = 1.0 - followed(b.follow(key::GRADIENT_BY), &pt, rng.f(), idx, fade);
            col = [0, 1, 2].map(|c| look.main[c] + (look.second[c] - look.main[c]) * t.clamp(0.0, 1.0));
        }
        let j = if per_tip { [rng.f() - 0.5, rng.f() - 0.5, rng.f() - 0.5] } else { self.stroke_jit };
        let dh = j[0] * b.num(key::HUE_JITTER) / 100.0;
        let ds = j[1] * b.num(key::SATURATION_JITTER) / 100.0 * 2.0;
        let dv = j[2] * b.num(key::BRIGHTNESS_JITTER) / 100.0 * 2.0;
        // One draw that changes nothing now, to keep the random numbers after it where they were.
        rng.f();
        if dh != 0.0 || ds != 0.0 || dv != 0.0 {
            col = hsv_jitter(col, dh, ds, dv);
        }
        let dk = b.num(key::DARKEN) / 100.0;
        if dk > 0.0 {
            let dd = b.follow(key::DARKEN_BY);
            // The colour ends up black at 100 %; a sensor takes the amount from 0 up to it.
            let amount = dk * if dd.inputs != 0 { followed(dd, &pt, rng.f(), idx, fade) } else { 1.0 };
            col = col.map(|v| v * (1.0 - amount.clamp(0.0, 1.0)));
        }
        let pick = if b.on(key::MIX_ON) {
            (1.0 - b.num(key::PAINT_AMOUNT) / 100.0 * 0.8) * followed(b.follow(key::WET_BY), &pt, rng.f(), idx, fade)
        } else {
            0.0
        };
        if pick > 0.0 {
            let bgc = under(pt.x, pt.y);
            col = [0, 1, 2].map(|c| col[c] + (bgc[c] - col[c]) * pick.min(1.0) * (at / total).min(1.0).sqrt());
        }
        let mut dry = 0.0;
        if let Some(w) = &mut self.wet {
            let wd = b.follow(key::WET_BY);
            // Only a Wetness with a source draws a random number, so other wet brushes keep their stamps.
            if wd.inputs != 0 {
                w.set_pickup(followed(wd, &pt, rng.f(), idx, fade));
            }
            let ld = b.follow(key::WET_LOAD_BY);
            if ld.inputs != 0 {
                w.set_feed(followed(ld, &pt, rng.f(), idx, fade));
            }
            let out = w.step(col, under, (pt.x, pt.y), s * 0.5, at);
            col = out.colour;
            cap *= out.cover;
            dry = out.dry;
        }
        if engines::kind(b) == engines::NORMAL {
            col = engines::normal_colour(b.pick(key::NORMAL_FROM) == 1, b.num(key::NORMAL_LEAN) / 100.0, dir, pt.tilt, pt.az);
        }
        let depth = (b.num(key::GRAIN_DEPTH) / 100.0 * followed(gd_d, &pt, rng.f(), idx, fade)).max(dry);
        let mut n = b.num(key::COUNT).round().max(1.0) as i32;
        let cj = b.num(key::COUNT_JITTER) / 100.0;
        if cj > 0.0 {
            n = (n as f32 * (1.0 - cj * rng.f())).round().max(1.0) as i32;
        }
        let (nx_, ny_) = (-dir.sin(), dir.cos());
        let moving = b.on(key::GRAIN_MOVING);
        // A grain fixed to the canvas cannot turn per stamp: it would tear where two stamps overlap.
        let turns = moving && b.on(key::GRAIN_TURN);
        let hd = b.follow(key::HARDNESS_BY);
        // Only a Hardness dynamic with a source draws a random number, so other brushes keep their stamps.
        let hard = b.num(key::HARDNESS) / 100.0 * if hd.inputs != 0 { followed(hd, &pt, rng.f(), idx, fade) } else { 1.0 };
        let sh = b.num(key::SHARPNESS) / 100.0;
        let sharp = if sh > 0.0 {
            let sd = b.follow(key::SHARPNESS_BY);
            (sh * if sd.inputs != 0 { followed(sd, &pt, rng.f(), idx, fade) } else { 1.0 }).clamp(0.0, 0.99)
        } else {
            0.0
        };
        let soft = b.num(key::SHARP_SOFTEN) / 100.0;
        // An animated tip steps to its next frame each stamp, or picks one by chance, pressure or direction. Only an
        // animated brush draws a random number, so other brushes keep their stamps.
        let frames = if b.pictures[0].later.is_empty() { 1 } else { b.pictures[0].later.len() + 1 };
        let at_frame = |t: f32| ((t.clamp(0.0, 1.0) * frames as f32) as u32).min(frames as u32 - 1);
        let frame = match if frames > 1 { b.pick(key::TIP_FRAMES) } else { 0 } {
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
        if let Some(curve) = CurveLines::of(b) {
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
            let sc = b.num(key::SCATTER) / 100.0 * followed(sc_d, &pt, rng.f(), idx, fade);
            let o = (rng.f() * 2.0 - 1.0) * sc * s;
            x += nx_ * o;
            y += ny_ * o;
            let g = if moving { (x, y) } else { (0.0, 0.0) };
            if b.on(key::SPRAY_ON) {
                let sd = b.follow(key::SPRAY_DENSITY_BY);
                let k = (b.num(key::SPRAY_DENSITY) * followed(sd, &pt, rng.f(), idx, fade)).round().max(1.0) as i32;
                let ps = s * b.num(key::SPRAY_SIZE) / 100.0 * followed(b.follow(key::SPRAY_SIZE_BY), &pt, rng.f(), idx, fade);
                let ex = 0.5 + b.num(key::SPRAY_SPREAD) / 100.0 * 2.0;
                for _ in 0..k {
                    let (a, rr) = (rng.f() * std::f32::consts::TAU, rng.f().powf(ex) * s * 0.5);
                    let pa = match b.pick(key::SPRAY_DIRECTION) {
                        1 => rng.f() * std::f32::consts::TAU,
                        2 => dir,
                        _ => ang,
                    };
                    out.push(dab(x + a.cos() * rr, y + a.sin() * rr, (ps * 0.5).max(0.3), pa, g));
                }
            } else if !self.hairs.is_empty() {
                let dab = Dab { seed: first_seed, ..dab(x, y, s * 0.5, ang, g) };
                self.hairs.stamp(bristles::Stamp { x, y, s, ang, round, size, at, p: pt.p, col, dab, goes_on: i > 0 });
            } else {
                out.push(dab(x, y, s * 0.5, ang, g));
            }
        }
        s
    }
}

/// A pen that lifts within this many pixels of where it landed made a tap, not a line.
const TAP_REACH: f32 = DIR_SPAN * 0.5;

/// From the seed of one of a stamp's tips to the next one's.
pub const NEXT_SEED: u32 = 0x6D2B_79F5;

/// The most a bristle brush moves between stamps, as a share of one hair's width.
const HAIR_STEP: f32 = 0.35;

/// The size, in pixels, at which Auto spacing gives the same gap as plain spacing.
const AUTO_REF: f32 = 24.0;
