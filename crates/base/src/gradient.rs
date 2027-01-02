//! Gradients: colours at places from 0 to 1, and the colour between them.
use serde::{Deserialize, Serialize};

/// One colour of a gradient: where it is, from 0 to 1, and its red, green, blue and alpha.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
pub struct Stop {
    pub at: f32,
    pub colour: [u8; 4],
}

/// The stops in order, each kept inside 0 to 1. Fewer than two give a gradient between the two `otherwise` colours.
pub fn tidy(stops: &[Stop], otherwise: [[u8; 4]; 2]) -> Vec<Stop> {
    if stops.len() < 2 {
        return vec![Stop { at: 0.0, colour: otherwise[0] }, Stop { at: 1.0, colour: otherwise[1] }];
    }
    let mut sorted: Vec<Stop> = stops.iter().map(|s| Stop { at: s.at.clamp(0.0, 1.0), ..*s }).collect();
    sorted.sort_by(|a, b| a.at.total_cmp(&b.at));
    sorted
}

/// The colours before and after `t`, and how far between them it is, from 0 to 1. The first and last colour go on
/// outside. For whoever mixes colours in a way of their own; `stops` are in order, and see-through when empty.
pub fn around(stops: &[Stop], t: f32) -> ([u8; 4], [u8; 4], f32) {
    let after = stops.iter().position(|s| t <= s.at);
    match after {
        Some(0) => (stops[0].colour, stops[0].colour, 0.0),
        Some(n) => {
            let (a, b) = (stops[n - 1], stops[n]);
            (a.colour, b.colour, ((t - a.at) / (b.at - a.at).max(1e-6)).clamp(0.0, 1.0))
        }
        None => {
            let last = stops.last().map_or([0; 4], |s| s.colour);
            (last, last, 0.0)
        }
    }
}

/// The colour at `t` of stops that are in order.
pub fn colour_at(stops: &[Stop], t: f32) -> [u8; 4] {
    let (a, b, between) = around(stops, t);
    mix(a, b, between, 0.0)
}

/// The colour that is `t` of the way from `a` to `b`. A see-through end adds nothing of its colour. `noise`, from -0.5
/// to 0.5, moves a value that lies between two steps to one of them: other noise for each pixel hides the bands of a
/// long, soft gradient. 0 rounds.
pub fn mix(a: [u8; 4], b: [u8; 4], t: f32, noise: f32) -> [u8; 4] {
    rounded(mixed(a, b, t), noise)
}

/// The same before it is rounded.
fn mixed(a: [u8; 4], b: [u8; 4], t: f32) -> [f32; 4] {
    // Each colour counts as much as it can be seen.
    let seen = |c: [u8; 4]| [0, 1, 2, 3].map(|k| f32::from(c[k]) * if k == 3 { 1.0 } else { f32::from(c[3]) });
    let (from, to) = (seen(a), seen(b));
    let [r, g, b, alpha]: [f32; 4] = std::array::from_fn(|k| from[k] + (to[k] - from[k]) * t);
    if alpha > 0.0 { [r / alpha, g / alpha, b / alpha, alpha] } else { [0.0; 4] }
}

fn rounded(colour: [f32; 4], noise: f32) -> [u8; 4] {
    // The noise leaves the ends exact, as they are whole already.
    let step = |v: f32| (if v.fract() == 0.0 { v } else { (v + noise).round() }).clamp(0.0, 255.0) as u8;
    colour.map(step)
}

/// How a gradient spreads from where it starts.
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Debug)]
pub enum Shape {
    /// Straight, from the start to the end.
    #[default]
    Linear,
    /// Rings round the start.
    Radial,
    /// Straight, and mirrored on the other side of the start.
    Reflected,
    /// Square rings round the start.
    Diamond,
    /// A sweep round the start.
    Angle,
}

impl Shape {
    /// Where a place is on the gradient, from 0 to 1. Both it and the end of the gradient are told from its start.
    pub fn place(self, end: [f32; 2], at: [f32; 2]) -> f32 {
        let squared = (end[0] * end[0] + end[1] * end[1]).max(1.0);
        let long = squared.sqrt();
        let along = at[0] * end[0] + at[1] * end[1];
        let place = match self {
            Shape::Linear => along / squared,
            Shape::Radial => (at[0] * at[0] + at[1] * at[1]).sqrt() / long,
            Shape::Reflected => (along / squared).abs(),
            Shape::Diamond => ((along / long).abs() + ((at[0] * end[1] - at[1] * end[0]) / long).abs()) / long,
            Shape::Angle => {
                let turn = at[1].atan2(at[0]) - end[1].atan2(end[0]);
                turn.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU
            }
        };
        place.clamp(0.0, 1.0)
    }
}

/// A gradient worked out at so many places that no more can be seen: looking a colour up is much faster than mixing it, which
/// counts where every pixel of a canvas has another one.
pub struct Ramp {
    /// Not rounded, so that noise can still move them.
    colours: Vec<[f32; 4]>,
}

impl Ramp {
    const STEPS: usize = 4096;

    /// Of stops that are in order.
    pub fn new(stops: &[Stop]) -> Ramp {
        let colour = |n: usize| {
            let (a, b, between) = around(stops, n as f32 / Ramp::STEPS as f32);
            mixed(a, b, between)
        };
        Ramp { colours: (0..=Ramp::STEPS).map(colour).collect() }
    }

    /// The colour at `t`, from 0 to 1. `noise` is as in [`mix`].
    pub fn at(&self, t: f32, noise: f32) -> [u8; 4] {
        let colour = rounded(self.colours[(t * Ramp::STEPS as f32 + 0.5) as usize], noise);
        // What cannot be seen has no colour.
        if colour[3] == 0 { [0; 4] } else { colour }
    }
}

/// Colours that cannot be seen through, spread evenly.
pub fn evenly(colours: &[[u8; 3]]) -> Vec<Stop> {
    let last = colours.len().saturating_sub(1).max(1) as f32;
    colours.iter().enumerate().map(|(n, [r, g, b])| Stop { at: n as f32 / last, colour: [*r, *g, *b, 255] }).collect()
}

/// The gradients that come with Kiln, with their names.
pub const READY_MADE: [(&str, &[[u8; 3]]); 7] = [
    ("Sunset", &[[38, 20, 84], [190, 50, 110], [255, 140, 50], [255, 225, 130]]),
    ("Rainbow", &[[230, 40, 40], [250, 200, 40], [60, 200, 80], [50, 130, 240], [150, 60, 220]]),
    ("Fire", &[[10, 0, 0], [160, 20, 0], [255, 120, 0], [255, 230, 120], [255, 255, 255]]),
    ("Ice", &[[10, 30, 80], [40, 120, 200], [150, 220, 250], [255, 255, 255]]),
    ("Chrome", &[[40, 44, 52], [220, 226, 236], [90, 96, 108], [250, 252, 255], [120, 126, 138]]),
    ("Forest", &[[8, 40, 24], [30, 110, 50], [140, 190, 70], [235, 240, 150]]),
    ("Mono", &[[0, 0, 0], [255, 255, 255]]),
];

/// `t`, kept between 0 and 1, slow at both ends and fast in the middle.
pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
