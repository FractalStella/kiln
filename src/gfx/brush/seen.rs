//! How far out a tip's stamp is plainly seen, for the brush cursor: a soft edge fades out well inside the brush's
//! size (QA-0292).
use super::engine::{round_fall, softness};
use super::model::Brush;
use super::settings::key;

/// The coverage of one stamp below which its fade is hardly seen.
const SEEN: f32 = 0.25;
/// A radius big enough that `softness` always has a band to fade over.
const RADIUS: f32 = 1000.0;
/// Halvings of the search: finer than a pixel on the biggest brush.
const STEPS: usize = 16;

/// The share of the radius, 0 to 1, out to which one stamp of `brush` is plainly seen. 1 for a picture tip, whose
/// outline is already its painted shape.
pub fn seen_reach(brush: &Brush) -> f32 {
    let vals = &brush.vals;
    if vals.pick(key::TIP_KIND) != 1 {
        return 1.0;
    }
    let hard = vals.num(key::HARDNESS) / 100.0;
    let gauss = vals.on(key::TIP_GAUSS);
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

#[cfg(test)]
#[path = "../../../tests/unit/gfx/brush/seen/tests.rs"]
mod tests;
