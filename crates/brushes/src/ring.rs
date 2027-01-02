//! The brush cursor's ring: how far out a tip's stamp is plainly seen. A soft edge fades out well inside the
//! brush's size.
use crate::brush::Brush;
use crate::point::reversed;
use crate::round::{round_fall, softness, spike_reach};
use crate::settings::{PRESS, key};

/// The coverage of one stamp below which its fade is hardly seen.
const SEEN: f32 = 0.25;
/// A radius big enough that `softness` always has a band to fade over.
const RADIUS: f32 = 1000.0;
/// Halvings of the search: finer than a pixel on the biggest brush.
const STEPS: usize = 16;

/// A curve of 0 would be a jump.
const LEAST_CURVE: f32 = 0.05;

/// Points on a round ring.
const POINTS: usize = 48;

/// The ring around `brush`'s tip as points of the unit square, before roundness and angle: where one stamp is
/// plainly seen for a round tip, the painted shape's edge for a picture tip.
pub fn ring(brush: &Brush) -> Vec<(f32, f32)> {
    if brush.values.pick(key::TIP_KIND) != 1 {
        return brush.tip_outline();
    }
    let (reach, spikes) = (seen_reach(brush), brush.values.num(key::TIP_SPIKES).round());
    (0..POINTS)
        .map(|i| {
            let (sin, cos) = (i as f32 / POINTS as f32 * std::f32::consts::TAU).sin_cos();
            let r = reach * spike_reach(cos, sin, spikes);
            (cos * r, sin * r)
        })
        .collect()
}

/// The share of its size that a brush has while the pen presses this hard (0 to 1), for the ring around it.
pub fn pressed(brush: &Brush, pressure: f32) -> f32 {
    let size = brush.follow(key::SIZE);
    if size.inputs & PRESS == 0 {
        return 1.0;
    }
    size.min + (1.0 - size.min) * reversed(size, pressure).powf(size.curve.max(LEAST_CURVE))
}

/// The share of a round tip's radius, 0 to 1, out to which one stamp is plainly seen.
fn seen_reach(brush: &Brush) -> f32 {
    let vals = &brush.values;
    // A spray scatters its drops over the whole size, however soft each one is.
    if vals.on(key::SPRAY_ON) {
        return 1.0;
    }
    let hard = vals.num(key::HARDNESS) / 100.0;
    let gauss = vals.on(key::TIP_BELL);
    // The same falloffs the stamps use: a spiked tip is worked out per pixel, a plain round one with a smooth edge.
    let spiked = vals.num(key::TIP_SPIKES).round() >= 2.5;
    let cover = |rr: f32| {
        if gauss || spiked { round_fall(rr, hard, gauss) } else { softness((1.0 - rr) * RADIUS, RADIUS, hard) }
    };
    let (mut inside, mut outside) = (0.0_f32, 1.0_f32);
    for _ in 0..STEPS {
        let mid = (inside + outside) * 0.5;
        if cover(mid) >= SEEN {
            inside = mid;
        } else {
            outside = mid;
        }
    }
    outside
}
