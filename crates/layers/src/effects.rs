//! What is drawn around a layer: outlines, a shadow, a glow. They are made from the shape of its paint and stay settings, so
//! they follow when the layer is painted on.

use kiln_base::blend::{Blend, BlendSpace, mix};
use kiln_base::blur;
use kiln_base::nearest::nearest;

use crate::pixels::Pixel;
use crate::wiggle::Wiggle;

/// The effects of a layer. A folder can have all but the wiggle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Effects {
    /// The first is at the edge of the paint, and each next one is around the one before it. At most [`Effects::MOST_OUTLINES`].
    pub outlines: Vec<Outline>,
    pub shadow: Option<Shadow>,
    pub glow: Option<Glow>,
    /// The layer itself shakes.
    pub wiggle: Option<Wiggle>,
}

/// A line around the paint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outline {
    pub colour: Pixel,
    /// How wide it is, in pixels.
    pub size: u32,
}

/// A copy of the shape below the layer, in one colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shadow {
    pub colour: Pixel,
    /// How far it is from the layer, to the right and down, in pixels.
    pub moved: [i32; 2],
    /// How far its edge is soft, in pixels.
    pub blur: u32,
}

/// Light around the shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glow {
    pub colour: Pixel,
    /// How far it reaches, in pixels.
    pub size: u32,
}

impl Default for Outline {
    fn default() -> Outline {
        Outline { colour: [0, 0, 0, 255], size: 3 }
    }
}

impl Default for Shadow {
    fn default() -> Shadow {
        Shadow { colour: [0, 0, 0, 191], moved: [5, 5], blur: 5 }
    }
}

impl Default for Glow {
    fn default() -> Glow {
        Glow { colour: [255, 255, 190, 191], size: 8 }
    }
}

/// From this much on, a pixel is part of the shape. Paint that is fainter gets effects as faint as it is.
const SOLID: u8 = 128;

impl Effects {
    pub const MOST_OUTLINES: usize = 4;
    /// The widest outline or glow, and the softest shadow, in pixels.
    pub const MOST_SIZE: u32 = 128;
    /// The farthest a shadow is from its layer, in pixels.
    pub const MOST_MOVED: i32 = 512;

    /// Whether something is drawn below the layer. Shaking is not.
    pub fn is_drawn(&self) -> bool {
        !self.outlines.is_empty() || self.shadow.is_some() || self.glow.is_some()
    }

    /// How far past the paint something is drawn, in pixels.
    pub fn reach(&self) -> i32 {
        let outlines = self.outlines.iter().map(|outline| outline.size as i32).sum::<i32>();
        let glow = self.glow.map_or(0, |glow| glow.size as i32);
        let shadow = |s: Shadow| s.moved.map(i32::abs).into_iter().max().unwrap_or(0) + blur::soft_reach(s.blur) as i32;
        // One more for the soft edge.
        if self.is_drawn() { outlines.max(glow).max(self.shadow.map_or(0, shadow)) + 1 } else { 0 }
    }

    /// Adds an outline around the others, as wide as the last one and in black or white, whichever is easy to tell from it.
    /// False when there are as many as there can be.
    pub fn add_outline(&mut self) -> bool {
        let next = self.outlines.last().map_or(Outline::default(), |last| {
            let light = last.colour[..3].iter().map(|v| u32::from(*v)).sum::<u32>() > 382;
            let v = if light { 0 } else { 255 };
            Outline { colour: [v, v, v, 255], size: last.size }
        });
        let fits = self.outlines.len() < Effects::MOST_OUTLINES;
        if fits {
            self.outlines.push(next);
        }
        fits
    }

    /// What is drawn below a layer with this `shape`: how much paint is at each of `w` by `h` places, row by row. The shadow is
    /// lowest, then the glow, then the outlines.
    pub(crate) fn draw(&self, shape: &[u8], [w, h]: [usize; 2]) -> Vec<Pixel> {
        let mut out = vec![[0; 4]; w * h];
        if let Some(shadow) = self.shadow {
            let [right, down] = shadow.moved;
            let from = |k: usize, moved: i32, most: usize| k.checked_add_signed(-moved as isize).filter(|k| *k < most);
            let place = |i: usize| Some(from(i / w, down, h)? * w + from(i % w, right, w)?);
            let mut soft: Vec<f32> = (0..w * h).map(|i| place(i).map_or(0.0, |i| f32::from(shape[i]) / 255.0)).collect();
            blur::soft(&mut soft, w, h, shadow.blur);
            out.iter_mut().zip(soft).for_each(|(pixel, much)| *pixel = lay(*pixel, shadow.colour, much));
        }
        if self.glow.is_none() && self.outlines.is_empty() {
            return out;
        }
        let far = nearest(
            w,
            h,
            |x, y| shape[y * w + x] >= SOLID,
            |_, near, far: &mut [f32]| far.iter_mut().zip(near).for_each(|(far, near)| *far = near.d.sqrt() as f32),
        );
        // For faint paint, how far it is and how much of it there is.
        let is_faint = shape.iter().any(|v| (1..SOLID).contains(v));
        let faint = is_faint.then(|| {
            let strength = |v: u8| (f32::from(v) / f32::from(SOLID)).min(1.0);
            let mark = |x: usize, y: usize| shape[y * w + x] > 0;
            nearest(w, h, mark, |_, near, out: &mut [(f32, f32)]| {
                out.iter_mut().zip(near).for_each(|(out, near)| *out = (near.d.sqrt() as f32, strength(shape[near.y * w + near.x])));
            })
        });
        let outlines = self.outlines.iter().map(|outline| outline.size).sum::<u32>() as f32;
        for (i, pixel) in out.iter_mut().enumerate() {
            // How much of an effect is here, when `much` says how much of it is so far from the paint.
            let cover = |much: &dyn Fn(f32) -> f32| {
                let faint = faint.as_ref().map_or(0.0, |faint| much(faint[i].0) * faint[i].1);
                much(far[i]).max(faint).max(f32::from(shape[i]) / 255.0)
            };
            if let Some(glow) = self.glow {
                let much = cover(&|far| (1.0 - far / glow.size.max(1) as f32).clamp(0.0, 1.0).powi(2));
                *pixel = lay(*pixel, glow.colour, much);
            }
            // The outermost is lowest. Each is full as far as it goes, with one soft pixel after that.
            let mut end = outlines;
            for outline in self.outlines.iter().rev() {
                if outline.size > 0 {
                    *pixel = lay(*pixel, outline.colour, cover(&|far| (end + 1.0 - far).clamp(0.0, 1.0)));
                }
                end -= outline.size as f32;
            }
        }
        out
    }
}

/// Lays a colour over a pixel, `much` of it, 0 to 1. The effects are mixed with each other as plain numbers, whatever the
/// canvas does.
fn lay(under: Pixel, colour: Pixel, much: f32) -> Pixel {
    let space = BlendSpace::Gamma;
    let [r, g, b, a] = colour;
    let colour = [r, g, b, (f32::from(a) * much.clamp(0.0, 1.0)).round() as u8];
    space.encode_pixel(mix(space.decode_pixel(under), space.decode_pixel(colour), 1.0, Blend::Normal, [0; 2]))
}
