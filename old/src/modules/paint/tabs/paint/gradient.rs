//! Paint's gradient tool: what the two ends are (colour to colour, colour to invisible, invisible to colour,
//! QA-0036), how it spreads from the drag, and a lookup table for drawing it. Stops and their editor are the shared
//! `ui::gradient`.

use crate::ui::gradient::{Stop, segment};
use serde::{Deserialize, Serialize};

/// What the two ends of a gradient are. The default lays the two colours over the drawing, opaque.
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Debug)]
pub enum Fade {
    /// Brush colour to second colour.
    #[default]
    Colours,
    /// Brush colour to invisible: the drawing shows through at the far end.
    ToClear,
    /// Invisible to brush colour: the drawing shows through at the near end.
    FromClear,
}

/// The presets with their icon, button label and one-line tip (`theme::segmented_icons`).
pub const PRESETS: [(Fade, &str, &str, &str); 3] = [
    (Fade::Colours, "blend", "Colours", "Brush colour to second colour"),
    (Fade::ToClear, "right", "To clear", "Brush colour fading to clear"),
    (Fade::FromClear, "left", "From clear", "Clear fading to brush colour"),
];

/// How a gradient spreads from where the drag starts.
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Debug)]
pub enum Shape {
    #[default]
    Linear,
    /// Rings round the start; the drag length is the radius.
    Radial,
    /// Linear, mirrored on both sides of the start.
    Reflected,
    /// Square rings round the start, turned to the drag.
    Diamond,
    /// A sweep round the start, beginning along the drag.
    Angle,
}

/// Icon-only choices in the tool bar, named by their tips (`theme::segmented_icons`).
pub const SHAPES: [(Shape, &str, &str, &str); 5] = [
    (Shape::Linear, "measure", "", "Linear: straight from the start to the end of the drag"),
    (Shape::Radial, "radial", "", "Radial: rings round the start"),
    (Shape::Reflected, "mirror", "", "Reflected: mirrored on both sides of the start"),
    (Shape::Diamond, "poly", "", "Diamond: square rings round the start"),
    (Shape::Angle, "rotate", "", "Angle: a sweep round the start"),
];

/// Where a pixel `p` (from the start of the drag) sits on the gradient, 0 to 1, for a drag `d`.
pub fn param(shape: Shape, d: (f32, f32), p: (f32, f32)) -> f32 {
    let l2 = (d.0 * d.0 + d.1 * d.1).max(1.0);
    let l = l2.sqrt();
    let along = (p.0 * d.0 + p.1 * d.1) / l2;
    let t = match shape {
        Shape::Linear => along,
        Shape::Radial => (p.0 * p.0 + p.1 * p.1).sqrt() / l,
        Shape::Reflected => along.abs(),
        Shape::Diamond => {
            let (u, v) = ((p.0 * d.0 + p.1 * d.1) / l, (p.0 * d.1 - p.1 * d.0) / l);
            (u.abs() + v.abs()) / l
        }
        Shape::Angle => {
            let turn = p.1.atan2(p.0) - d.1.atan2(d.0);
            turn.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU
        }
    };
    t.clamp(0.0, 1.0)
}

/// The two end colours (straight RGBA) the mode gives. An invisible end keeps the other end's RGB, so nothing
/// between the two shifts in colour.
pub fn ends(mode: Fade, a: [u8; 4], o: [u8; 4]) -> ([u8; 4], [u8; 4]) {
    match mode {
        Fade::Colours => (a, o),
        Fade::ToClear => (a, [a[0], a[1], a[2], 0]),
        Fade::FromClear => ([a[0], a[1], a[2], 0], a),
    }
}

/// Sorted stops sampled once into a table, so a drag over a big canvas looks a colour up instead of mixing
/// per pixel (the mix was most of the cost of a gradient drag). The values stay unrounded so the dither noise of
/// `mix_noisy` still applies per pixel.
pub struct Ramp {
    lut: Vec<[f32; 4]>,
}

const RAMP_STEPS: usize = 4096;

impl Ramp {
    pub fn new(stops: &[Stop]) -> Self {
        let pre = |c: [u8; 4]| [c[0] as f32 * c[3] as f32, c[1] as f32 * c[3] as f32, c[2] as f32 * c[3] as f32, c[3] as f32];
        let lut = (0..=RAMP_STEPS)
            .map(|i| {
                let (a, b, k) = segment(stops, i as f32 / RAMP_STEPS as f32);
                let (pa, pb) = (pre(a), pre(b));
                let m: [f32; 4] = std::array::from_fn(|j| pa[j] + (pb[j] - pa[j]) * k);
                if m[3] <= 0.0 { [0.0; 4] } else { [m[0] / m[3], m[1] / m[3], m[2] / m[3], m[3]] }
            })
            .collect();
        Self { lut }
    }

    /// The colour at `t` (0 to 1) with `noise` (-0.5 to 0.5), as `mix_noisy` gives it.
    #[inline]
    pub fn at(&self, t: f32, noise: f32) -> [u8; 4] {
        let v = self.lut[(t * RAMP_STEPS as f32 + 0.5) as usize];
        if v[3] <= 0.0 {
            return [0; 4];
        }
        let q = |v: f32| if v.fract() == 0.0 { v } else { (v + noise).round() };
        let alpha = q(v[3]).clamp(0.0, 255.0) as u8;
        if alpha == 0 {
            return [0; 4];
        }
        [q(v[0]).clamp(0.0, 255.0) as u8, q(v[1]).clamp(0.0, 255.0) as u8, q(v[2]).clamp(0.0, 255.0) as u8, alpha]
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/gradient/tests.rs"]
mod tests;
