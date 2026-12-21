//! Bristles: a tip that is a bundle of hairs, each leaving its own line. Each hair carries its own paint: it runs
//! dry at its own pace (Ink depletion, which fades it, greys it or both), can start the stroke with the colour under
//! it (Soak ink) and takes on the colours it passes (Pick up), so a loaded brush streaks colours together instead of
//! laying one flat colour through every hair.
use crate::gfx::brush::engine::{Dab, Under, hsv_jitter};
use crate::gfx::brush::model::Brush;
use crate::gfx::brush::settings::{KILN, key};

/// How far, in brush sizes, the hairs carry paint at Runs dry 1 % (100 % runs dry in about 2).
const HAIR_REACH: f32 = 60.0;
/// How far, in brush sizes, the brush's paint takes to fill a hair again that picked up other colours.
const FEED_SPAN: f32 = 2.0;
/// How far, in brush sizes, a hair takes to turn to the canvas colour at Pick up 100 %.
const PICK_SPAN: f32 = 0.5;

/// One hair: where it sits in the tip (a unit disc), how wide it is and how long its paint lasts next to the
/// others, its own colour jitter, how much of its paint it has used, and the paint it carries when that is not
/// simply the brush colour (Soak ink, Pick up).
#[derive(Clone, Copy, Debug)]
struct Hair {
    u: f32,
    v: f32,
    width: f32,
    ink: f32,
    jit: [f32; 3],
    used: f32,
    paint: Option<[f32; 3]>,
}

/// A bristle brush's hairs, the same for the whole stroke; none for other brushes.
pub struct Hairs {
    list: Vec<Hair>,
    /// How far along the stroke the last stamp was, so each hair spends paint for the line it drew.
    last_at: f32,
}

/// Where one stamp of the bristle tip goes and what it carries.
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
}

impl Hairs {
    /// Spread evenly over the tip (a sunflower spiral) and moved about by Unevenness; `rnd` gives random numbers.
    pub fn new(app: u8, b: &Brush, rnd: &mut dyn FnMut() -> f32) -> Hairs {
        let none = Hairs { list: vec![], last_at: 0.0 };
        if app != KILN || !b.on(app, key::BRISTLES_ON) || b.on(app, key::SPRAY_ON) {
            return none;
        }
        let n = b.num(app, key::BRISTLE_COUNT).round().clamp(2.0, 200.0) as usize;
        let jit = b.num(app, key::BRISTLE_JIT) / 100.0;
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
                Hair { u, v, width, ink, jit: [rnd() - 0.5, rnd() - 0.5, rnd() - 0.5], used: 0.0, paint: None }
            })
            .collect();
        Hairs { list, last_at: 0.0 }
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The hairs' stamps for one stamp of the tip. `dab` makes a stamp of the brush (centre, radius, angle) that
    /// each hair then gives its own colour and strength.
    pub fn lay(&mut self, b: &Brush, st: &Stamp, under: &Under, dab: &mut dyn FnMut(f32, f32, f32, f32) -> Dab, out: &mut Vec<Dab>) {
        let app = KILN;
        let step = (st.at - self.last_at).max(0.0);
        self.last_at = st.at;
        let (sin, cos) = st.ang.sin_cos();
        let (r, wide) = (st.s * 0.5, st.s * b.num(app, key::BRISTLE_SIZE) / 100.0 * 0.5);
        let dry = b.num(app, key::BRISTLE_DRY) / 100.0;
        let reach = st.size * (2.0 + HAIR_REACH * (1.0 - dry) * (1.0 - dry));
        // Pressure uses paint: a firm press empties the hairs faster, a light one slower.
        let spend = (1.0 + b.num(app, key::BRISTLE_PRESS_INK) / 100.0 * (st.p * 2.0 - 1.0)).max(0.0);
        let (fades, greys) = (b.on(app, key::BRISTLE_FADES), b.on(app, key::BRISTLE_GREYS));
        let soak = b.on(app, key::BRISTLE_SOAK);
        let pickup = b.num(app, key::BRISTLE_PICKUP) / 100.0;
        let own = soak || pickup > 0.0;
        let feed = 1.0 - (-step / (st.size * FEED_SPAN).max(0.5)).exp();
        let pick = pickup * (1.0 - (-step / (st.size * PICK_SPAN).max(0.5)).exp());
        let jit = b.num(app, key::BRISTLE_JIT) / 100.0;
        let hsv = [b.num(app, key::HUE_JIT) / 100.0, b.num(app, key::SAT_JIT) / 50.0, b.num(app, key::BRI_JIT) / 50.0];
        for h in &mut self.list {
            h.used += step * spend;
            // Paint left on this hair: each runs out at its own pace, so the stroke breaks into streaks. Squared, so
            // a hair holds its paint for a while and then gives out.
            let ink = if dry > 0.0 { 1.0 - (h.used / (reach * h.ink)).powi(2) } else { 1.0 };
            if ink <= 0.0 {
                continue;
            }
            let (u, v) = (h.u * r, h.v * r * st.round);
            let (hx, hy) = (st.x + u * cos - v * sin, st.y + u * sin + v * cos);
            let paint = if own {
                let below = under(hx, hy);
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
            } else {
                st.col
            };
            // Every hair holds a slightly different shade of the paint, more as the hairs are less even.
            let mut shade = hsv_jitter(paint, h.jit[0] * hsv[0], h.jit[1] * hsv[1], h.jit[2] * (hsv[2] + 0.25 * jit));
            if greys && ink < 1.0 {
                let grey = shade[0] * 0.3 + shade[1] * 0.59 + shade[2] * 0.11;
                shade = shade.map(|c| grey + (c - grey) * ink);
            }
            let d = dab(hx, hy, (wide * h.width).max(0.35), st.ang);
            // Hairs are crisp lines: a soft edge on each one left the gaps between them see-through.
            out.push(Dab { cap: if fades { d.cap * ink } else { d.cap }, col: shade, hard: 1.0, ..d });
        }
    }
}
