//! Bristles: a tip that is a bundle of hairs, each leaving its own line. Each hair carries its own paint: it runs
//! dry at its own pace (Ink depletion, which fades it, greys it or both), can start the stroke with the colour under
//! it (Soak ink) and takes on the colours it passes (Pick up), so a loaded brush streaks colours together instead of
//! laying one flat colour through every hair.
use crate::brush::Brush;
use crate::dab::Dab;
use crate::hue::hsv_jitter;
use crate::planner::NEXT_SEED;
use crate::settings::key;
use crate::wet::Under;
use rayon::prelude::*;

/// How far, in brush sizes, the hairs carry paint at Runs dry 1 % (100 % runs dry in about 2).
const HAIR_REACH: f32 = 60.0;
/// How far, in brush sizes, the brush's paint takes to fill a hair again that picked up other colours.
const FEED_SPAN: f32 = 2.0;
/// How far, in brush sizes, a hair takes to turn to the canvas colour at Pick up 100 %.
const PICK_SPAN: f32 = 0.5;

/// One hair: where it sits in the tip (a unit disc), how wide it is and how long its paint lasts next to the
/// others, its own colour jitter, and the paint it carries when that is not simply the brush colour (Soak ink, Pick up).
#[derive(Clone, Copy, Debug)]
struct Hair {
    u: f32,
    v: f32,
    width: f32,
    ink: f32,
    jit: [f32; 3],
    paint: Option<[f32; 3]>,
}

/// A bristle brush's hairs, the same for the whole stroke; none for other brushes.
#[derive(Clone)]
pub struct Hairs {
    list: Vec<Hair>,
    /// How far along the stroke the last stamp was, so each hair spends paint for the line it drew.
    last_at: f32,
    /// How much of its paint each hair has used: the line drawn, more of it under a firm press.
    used: f32,
    /// The stamps of the tip whose hairs are not worked out yet (`lay`).
    waiting: Vec<Stamp>,
}

/// Fewer hairs than this are not worth sharing with another core.
const HAIRS_AT_ONCE: usize = 512;

/// Where one stamp of the bristle tip goes and what it carries.
#[derive(Clone)]
pub struct Stamp {
    pub x: f32,
    pub y: f32,
    /// The stamp's size (diameter), angle and roundness, and the brush size without dynamics.
    pub s: f32,
    pub ang: f32,
    pub round: f32,
    pub size: f32,
    /// How far along the stroke it is, the pen pressure there, and the brush's paint colour for it.
    pub at: f32,
    pub p: f32,
    pub col: [f32; 3],
    /// The brush's stamp here, which each hair moves, narrows and gives its own colour and strength.
    pub dab: Dab,
    /// Whether the hairs count their seeds on from the stamp before this one (Count above 1).
    pub goes_on: bool,
}

/// What all hairs of one stamp share: how far it is from the last one, the paint each hair used until here, and the
/// sine and cosine of the tip's angle.
struct Shared<'a> {
    st: &'a Stamp,
    step: f32,
    used: f32,
    turn: (f32, f32),
}

impl Shared<'_> {
    /// Where the hair is on the canvas.
    fn place(&self, h: &Hair) -> (f32, f32) {
        let (st, (sin, cos)) = (self.st, self.turn);
        let r = st.s * 0.5;
        let (u, v) = (h.u * r, h.v * r * st.round);
        (st.x + u * cos - v * sin, st.y + u * sin + v * cos)
    }
}

impl Hairs {
    /// Spread evenly over the tip (a sunflower spiral) and moved about by Unevenness; `rnd` gives random numbers.
    pub fn new(b: &Brush, rnd: &mut dyn FnMut() -> f32) -> Hairs {
        let none = Hairs { list: vec![], last_at: 0.0, used: 0.0, waiting: vec![] };
        if !b.on(key::BRISTLES_ON) || b.on(key::SPRAY_ON) {
            return none;
        }
        let n = b.num(key::BRISTLE_COUNT).round().clamp(2.0, 200.0) as usize;
        let jit = b.num(key::BRISTLE_UNEVEN) / 100.0;
        let golden = std::f32::consts::PI * (3.0 - 5f32.sqrt());
        let list = (0..n)
            .map(|i| {
                let r = ((i as f32 + 0.5) / n as f32).sqrt();
                let a = i as f32 * golden;
                let push = jit / (n as f32).sqrt();
                let u = (r * a.cos() + (rnd() - 0.5) * 2.0 * push).clamp(-1.0, 1.0);
                let v = (r * a.sin() + (rnd() - 0.5) * 2.0 * push).clamp(-1.0, 1.0);
                let width = 1.0 + (rnd() - 0.5) * jit;
                let ink = (1.0 + (rnd() - 0.5) * 1.6 * jit).max(0.1);
                Hair { u, v, width, ink, jit: [rnd() - 0.5, rnd() - 0.5, rnd() - 0.5], paint: None }
            })
            .collect();
        Hairs { list, ..none }
    }

    /// Whether the brush has no hairs.
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// One more stamp of the tip. Its hairs come with `lay`, all stamps at once, so that every core has work.
    pub fn stamp(&mut self, st: Stamp) {
        self.waiting.push(st);
    }

    /// The hairs' stamps for the tip's stamps since the last call.
    pub fn lay(&mut self, b: &Brush, under: &Under, out: &mut Vec<Dab>) {
        if self.waiting.is_empty() {
            return;
        }
        let waiting = std::mem::take(&mut self.waiting);
        // Pressure uses paint: a firm press empties the hairs faster, a light one slower.
        let press = b.num(key::BRISTLE_PRESS_USES) / 100.0;
        let stamps: Vec<Shared> = waiting
            .iter()
            .map(|st| {
                let step = (st.at - self.last_at).max(0.0);
                self.last_at = st.at;
                self.used += step * (1.0 + press * (st.p * 2.0 - 1.0)).max(0.0);
                Shared { st, step, used: self.used, turn: st.ang.sin_cos() }
            })
            .collect();
        let dry = b.num(key::BRISTLE_DRY) / 100.0;
        // Paint left on this hair: each runs out at its own pace, so the stroke breaks into streaks. Squared, so
        // a hair holds its paint for a while and then gives out.
        let ink = |sh: &Shared, h: &Hair| {
            let reach = sh.st.size * (2.0 + HAIR_REACH * (1.0 - dry) * (1.0 - dry));
            if dry > 0.0 { 1.0 - (sh.used / (reach * h.ink)).powi(2) } else { 1.0 }
        };
        let carried = self.carry(b, &stamps, under, &ink);
        // Every stamp to lay: the tip's stamp, the hair, and its place among the tip's, which picks its seed.
        let mut laid: Vec<(u32, u32, u32)> = Vec::with_capacity(stamps.len() * self.list.len());
        let mut nth = 0;
        for (i, sh) in stamps.iter().enumerate() {
            nth = if sh.st.goes_on { nth } else { 0 };
            for (k, h) in self.list.iter().enumerate() {
                if ink(sh, h) > 0.0 {
                    nth += 1;
                    laid.push((i as u32, k as u32, nth));
                }
            }
        }
        let (fades, greys) = (b.on(key::BRISTLE_FADES), b.on(key::BRISTLE_GREYS));
        let jit = b.num(key::BRISTLE_UNEVEN) / 100.0;
        let hsv = [b.num(key::HUE_JITTER) / 100.0, b.num(key::SATURATION_JITTER) / 50.0, b.num(key::BRIGHTNESS_JITTER) / 50.0];
        let hairs = &self.list;
        out.par_extend(laid.into_par_iter().with_min_len(HAIRS_AT_ONCE).map(|(i, k, nth)| {
            let (sh, h) = (&stamps[i as usize], &hairs[k as usize]);
            let (st, ink) = (sh.st, ink(sh, h));
            let paint = carried.get(k as usize).map_or(st.col, |c| c[i as usize]);
            // Every hair holds a slightly different shade of the paint, more as the hairs are less even.
            let mut shade = hsv_jitter(paint, h.jit[0] * hsv[0], h.jit[1] * hsv[1], h.jit[2] * (hsv[2] + 0.25 * jit));
            if greys && ink < 1.0 {
                let grey = shade[0] * 0.3 + shade[1] * 0.59 + shade[2] * 0.11;
                shade = shade.map(|c| grey + (c - grey) * ink);
            }
            let (x, y) = sh.place(h);
            let wide = st.s * b.num(key::BRISTLE_SIZE) / 100.0 * 0.5;
            Dab {
                x,
                y,
                r: (wide * h.width).max(0.35),
                cap: if fades { st.dab.cap * ink } else { st.dab.cap },
                col: shade,
                // Hairs are crisp lines: a soft edge on each one left the gaps between them see-through.
                hard: 1.0,
                seed: st.dab.seed.wrapping_add(NEXT_SEED.wrapping_mul(nth)),
                ..st.dab
            }
        }));
    }

    /// The paint each hair carries at each stamp, one list per hair; none when all carry the brush's own colour.
    fn carry(&mut self, b: &Brush, stamps: &[Shared], under: &Under, ink: &(dyn Fn(&Shared, &Hair) -> f32 + Sync)) -> Vec<Vec<[f32; 3]>> {
        let soak = b.on(key::BRISTLE_SOAK);
        let pickup = b.num(key::BRISTLE_PICKUP) / 100.0;
        if !soak && pickup <= 0.0 {
            return vec![];
        }
        let along = |h: &mut Hair| {
            let mut at = |sh: &Shared| {
                let st = sh.st;
                // A hair that ran dry leaves nothing and takes nothing on.
                if ink(sh, h) <= 0.0 {
                    return st.col;
                }
                let feed = 1.0 - (-sh.step / (st.size * FEED_SPAN).max(0.5)).exp();
                let pick = pickup * (1.0 - (-sh.step / (st.size * PICK_SPAN).max(0.5)).exp());
                let (x, y) = sh.place(h);
                let below = under(x, y);
                let canvas = |c: [f32; 3], t: f32| {
                    let t = (t * below[3]).clamp(0.0, 1.0);
                    [0, 1, 2].map(|k| c[k] + (below[k] - c[k]) * t)
                };
                let c = h.paint.get_or_insert_with(|| if soak { canvas(st.col, 1.0) } else { st.col });
                // A soaked hair holds only what it soaked up; otherwise the brush's paint keeps filling it.
                if !soak {
                    *c = [0, 1, 2].map(|k| c[k] + (st.col[k] - c[k]) * feed);
                }
                if pick > 0.0 {
                    *c = canvas(*c, pick);
                }
                *c
            };
            stamps.iter().map(&mut at).collect()
        };
        let hairs_at_once = HAIRS_AT_ONCE.div_ceil(stamps.len().max(1));
        self.list.par_iter_mut().with_min_len(hairs_at_once).map(along).collect()
    }
}
