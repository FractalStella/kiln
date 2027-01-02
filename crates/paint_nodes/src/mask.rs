//! Masks: where something shows, and how much.

use std::sync::Arc;

use kiln_base::blend::to_byte;
use kiln_base::blur::{Edge, blur, gaussian};
use kiln_base::colour::eye_apart;
use kiln_base::gradient::smooth;
use kiln_base::nearest::nearest;
use kiln_layers::Pixels;
use kiln_nodes::form::{Form, Thing, is};
use rayon::prelude::*;

use crate::recolour::light;

/// A mask, for the wires of every module.
pub const MASK: Form = Form { key: "mask", name: "mask", colour: 3, sets: None };

/// Rows are worked on together in pieces no smaller than this many pixels.
const PIECE: usize = 4096;
/// From here on a place is more inside of a soft shape than outside.
const HALF: u8 = 128;

/// Where something shows: from 0 for not at all to 255 for all of it, row by row. A copy shares them.
#[derive(Clone, Debug, PartialEq)]
pub struct Mask {
    size: [u32; 2],
    values: Arc<Vec<u8>>,
}

/// How two masks come together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Join {
    Add,
    TakeAway,
    Overlap,
}

/// 0 below `at` and 1 above it, going over within `soft`.
fn step(v: f32, at: f32, soft: f32) -> f32 {
    if soft <= 0.0 { f32::from(v >= at) } else { smooth((v - at) / soft + 0.5) }
}

impl Thing for Mask {
    fn is_same(&self, other: &dyn Thing) -> bool {
        is::<Mask>(other) == Some(self)
    }
}

impl Mask {
    /// None when there are more or fewer values than the size says.
    pub fn new(size: [u32; 2], values: Vec<u8>) -> Option<Mask> {
        (values.len() == size[0] as usize * size[1] as usize).then(|| Mask { size, values: Arc::new(values) })
    }

    /// Where a picture has colours that `cover` shows, from 0 to 1. What is clear is never in it.
    fn of(picture: &Pixels, cover: impl Fn([u8; 3]) -> f32 + Sync) -> Mask {
        let pixels = picture.read(picture.area());
        let value = |[r, g, b, a]: &[u8; 4]| to_byte(cover([*r, *g, *b]) * f32::from(*a) / 255.0);
        Mask { size: picture.size(), values: Arc::new(pixels.par_iter().with_min_len(PIECE).map(value).collect()) }
    }

    /// Where a picture has a colour: within `reach` of it, from 0 to 1, and fading over `soft` more.
    pub fn of_colour(picture: &Pixels, colour: [u8; 3], reach: f32, soft: f32) -> Mask {
        Mask::of(picture, |other| 1.0 - step(eye_apart(other, colour), reach + soft * 0.5, soft))
    }

    /// The dark, middle and light parts of a picture, which cover it once together. `ends` are the edges between them, and `soft`
    /// how wide those are, all as lightness from 0 to 1.
    pub fn of_light(picture: &Pixels, ends: [f32; 2], soft: f32) -> [Mask; 3] {
        let [dark, bright] = [ends[0].min(ends[1]), ends[0].max(ends[1])];
        let lit = |colour: [u8; 3], at: f32| step(light(colour), at, soft);
        [
            Mask::of(picture, |colour| 1.0 - lit(colour, dark)),
            Mask::of(picture, |colour| (lit(colour, dark) - lit(colour, bright)).max(0.0)),
            Mask::of(picture, |colour| lit(colour, bright)),
        ]
    }

    /// One of the channels of a picture: red, green, blue or alpha.
    pub fn of_channel(picture: &Pixels, channel: usize) -> Mask {
        let values = picture.read(picture.area()).into_iter().map(|pixel| pixel[channel]).collect();
        Mask { size: picture.size(), values: Arc::new(values) }
    }

    /// Where there is anything of a picture, as strongly as it covers.
    pub fn of_shape(picture: &Pixels) -> Mask {
        Mask::of_channel(picture, 3)
    }

    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    pub fn values(&self) -> &[u8] {
        &self.values
    }

    /// How much shows at a place of it, 0 to 255.
    pub fn at(&self, [x, y]: [i32; 2]) -> u8 {
        let [w, h] = self.size.map(|side| side as i32);
        if x < 0 || y < 0 || x >= w || y >= h { 0 } else { self.values[y as usize * w as usize + x as usize] }
    }

    fn with(&self, values: Vec<u8>) -> Mask {
        Mask { size: self.size, values: Arc::new(values) }
    }

    /// The same with other values, each made from the one there.
    pub fn map(&self, f: impl Fn(u8) -> u8 + Sync + Send) -> Mask {
        self.with(self.values.par_iter().with_min_len(PIECE).map(|v| f(*v)).collect())
    }

    /// Stretched to another size, for a picture that is larger or smaller than the one it was made for.
    pub fn fitted(&self, size: [u32; 2]) -> Mask {
        if self.size == size || self.values.is_empty() {
            return Mask {
                size,
                values: if self.size == size { self.values.clone() } else { Arc::new(vec![0; (size[0] * size[1]) as usize]) },
            };
        }
        let (from, to) = (self.size.map(|side| side as usize), size.map(|side| side as usize));
        let row = |y: usize| {
            let first = y * from[1] / to[1] * from[0];
            (0..to[0]).map(move |x| self.values[first + x * from[0] / to[0]])
        };
        Mask { size, values: Arc::new((0..to[1]).flat_map(row).collect()) }
    }

    /// What was hidden shows, and the other way round.
    pub fn inverted(&self) -> Mask {
        self.map(|v| 255 - v)
    }

    /// The same, moved by whole pixels. Past its edge the last pixel goes on.
    pub fn moved(&self, by: [i32; 2]) -> Mask {
        let [w, h] = self.size.map(|side| side as i32);
        let inside = |v: i32, by: i32, side: i32| v.saturating_sub(by).clamp(0, side - 1);
        self.with((0..h).flat_map(|y| (0..w).map(move |x| self.at([inside(x, by[0], w), inside(y, by[1], h)]))).collect())
    }

    /// How far each place is from the nearest one that more than half shows. Without end when there is none.
    fn to_shape(&self) -> Vec<f32> {
        let [w, h] = self.size.map(|side| side as usize);
        nearest(
            w,
            h,
            |x, y| self.values[y * w + x] >= HALF,
            |_, near, far: &mut [f32]| far.iter_mut().zip(near).for_each(|(far, near)| *far = near.d.sqrt() as f32),
        )
    }

    /// How far each place is inside of its edge, below zero outside. The edge itself runs between pixels.
    fn inside(&self) -> Vec<f32> {
        let (outside, inside) = rayon::join(|| self.to_shape(), || self.inverted().to_shape());
        outside.into_iter().zip(inside).map(|(out, into)| if into > 0.0 { into - 0.5 } else { 0.5 - out }).collect()
    }

    /// Full inside this one and gone outside `outer`, fading from the one edge to the other.
    pub fn faded_to(&self, outer: &Mask, is_curved: bool) -> Mask {
        if self.values.iter().all(|v| *v < HALF) {
            return self.map(|_| 0);
        }
        let outer = outer.fitted(self.size).inverted();
        let (to_inner, to_outside) = rayon::join(|| self.to_shape(), || outer.to_shape());
        let value = |((v, near), far): ((&u8, &f32), &f32)| {
            if *v >= HALF {
                return 255;
            }
            // Without an edge outside, nothing fades.
            let t = if far.is_finite() { far / (near + far).max(f32::EPSILON) } else { 1.0 };
            to_byte(if is_curved { smooth(t) } else { t })
        };
        self.with(self.values.par_iter().zip(&to_inner).zip(&to_outside).map(value).collect())
    }

    /// Wider by so many pixels, or tighter below zero, and its edge then soft over `soft` pixels.
    pub fn grown(&self, by: f32, soft: f32) -> Mask {
        let mut out = self.clone();
        if by != 0.0 {
            // Half a pixel more, as this is about the middle of each pixel.
            out = self.with(self.inside().into_par_iter().with_min_len(PIECE).map(|far| to_byte(far + by + 0.5)).collect());
        }
        if soft > 0.0 {
            /// A blur needs some width to be one.
            const LEAST: f32 = 0.1;
            let mut values: Vec<f32> = out.values.iter().map(|v| f32::from(*v)).collect();
            let [w, h] = self.size.map(|side| side as usize);
            blur::<1>(&mut values, w, h, &gaussian((soft / 2.0).max(LEAST)), Edge::Repeat);
            out = self.with(values.into_iter().map(|v| v.round() as u8).collect());
        }
        out
    }

    /// This one and another, stretched to its size when it has another.
    pub fn joined(&self, other: &Mask, how: Join) -> Mask {
        let other = other.fitted(self.size);
        let both = |(a, b): (&u8, &u8)| match how {
            Join::Add => *a.max(b),
            Join::TakeAway => (u16::from(*a) * u16::from(255 - b) / 255) as u8,
            Join::Overlap => *a.min(b),
        };
        self.with(self.values.par_iter().with_min_len(PIECE).zip(&*other.values).map(both).collect())
    }
}
