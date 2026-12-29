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
    // Each colour counts as much as it can be seen.
    let seen = |c: [u8; 4]| [0, 1, 2, 3].map(|k| f32::from(c[k]) * if k == 3 { 1.0 } else { f32::from(c[3]) });
    let (from, to) = (seen(a), seen(b));
    let mixed: [f32; 4] = std::array::from_fn(|k| from[k] + (to[k] - from[k]) * t);
    let alpha = mixed[3];
    if alpha <= 0.0 {
        return [0; 4];
    }
    // The noise leaves the ends exact, as they are whole already.
    let step = |v: f32| (if v.fract() == 0.0 { v } else { (v + noise).round() }).clamp(0.0, 255.0) as u8;
    std::array::from_fn(|k| step(if k == 3 { alpha } else { mixed[k] / alpha }))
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
