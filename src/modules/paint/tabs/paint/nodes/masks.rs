//! Masks: where something shows, one byte a pixel, and the nodes that make and change them.
use super::super::layers::edge_distance;
use super::super::ops::{self, Img, smooth};
use super::telling::light;
use crate::util::color::apart;
use rayon::prelude::*;
use std::sync::Arc;

/// Work is shared out in pieces no smaller than this many pixels.
const PIECE: usize = 4096;
/// Half cover: where the edge of a soft shape is.
const HALF: u8 = 128;

#[derive(Clone, PartialEq, Debug)]
pub struct Mask {
    pub w: i32,
    pub h: i32,
    pub d: Arc<Vec<u8>>,
}

/// How the masks of a Combine node come together, in the order its setting lists them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Join {
    Add,
    TakeAway,
    Overlap,
}

pub(super) const JOINS: [Join; 3] = [Join::Add, Join::TakeAway, Join::Overlap];

/// 0 below `at` and 1 above it, going over within `soft`.
fn step(v: f32, at: f32, soft: f32) -> f32 {
    if soft <= 0.0 { f32::from(v >= at) } else { smooth(0.0, 1.0, (v - at) / soft + 0.5) }
}

pub(super) fn byte(v: f32) -> u8 {
    (v * 255.0).round() as u8
}

impl Mask {
    /// The mask of a picture, from each pixel's straight colour; what is clear is never in it.
    fn of(img: &Img, cover: impl Fn([u8; 3]) -> f32 + Sync) -> Mask {
        let one = |p: &[u8]| byte(cover([p[0], p[1], p[2]]) * f32::from(p[3]) / 255.0);
        Mask { w: img.w, h: img.h, d: Arc::new(img.d.par_chunks_exact(4).with_min_len(PIECE).map(one).collect()) }
    }
    pub(super) fn with(&self, d: Vec<u8>) -> Mask {
        Mask { d: Arc::new(d), ..*self }
    }
    pub(super) fn mapped(&self, f: impl Fn(u8) -> u8 + Sync + Send) -> Mask {
        self.with(self.d.par_iter().with_min_len(PIECE).map(|v| f(*v)).collect())
    }
    /// The mask `w` by `h` large, stretched when it was made for a picture of another size.
    pub fn fitted(&self, w: i32, h: i32) -> Mask {
        if (self.w, self.h) == (w, h) {
            return self.clone();
        }
        let (from, to) = ([self.w.max(1) as usize, self.h.max(1) as usize], [w.max(1) as usize, h.max(1) as usize]);
        let row = |y: usize| {
            let line = y * from[1] / to[1] * from[0];
            (0..to[0]).map(move |x| self.d.get(line + x * from[0] / to[0]).copied().unwrap_or(0))
        };
        Mask { w, h, d: Arc::new((0..to[1]).flat_map(row).collect()) }
    }
    pub fn inside_out(&self) -> Mask {
        self.mapped(|v| 255 - v)
    }
    /// White where it shows, black elsewhere, to look at.
    pub fn seen(&self) -> Img {
        Img { w: self.w, h: self.h, d: self.d.iter().flat_map(|v| [*v, *v, *v, 255]).collect() }
    }
    /// How far each pixel is inside of its edge, below zero outside; the edge itself runs between pixels.
    fn from_edge(&self) -> Vec<f32> {
        let (w, h) = (self.w as usize, self.h as usize);
        let (out, into) = rayon::join(|| edge_distance(&self.d, w, h), || edge_distance(&self.inside_out().d, w, h));
        out.into_iter().zip(into).map(|(out, into)| if into > 0.0 { into - 0.5 } else { 0.5 - out }).collect()
    }
    /// `by` pixels wider, or tighter below zero, its edge then blurred over `soft` pixels.
    pub(super) fn grown(&self, by: f32, soft: f32) -> Mask {
        let mut out = self.clone();
        if by != 0.0 {
            // Half a pixel more, as this is about the middle of each pixel.
            out = self.with(self.from_edge().into_par_iter().with_min_len(PIECE).map(|d| byte((d + by + 0.5).clamp(0.0, 1.0))).collect());
        }
        if soft > 0.0 {
            let mut v: Vec<f32> = out.d.iter().map(|v| f32::from(*v)).collect();
            ops::blur_grey(&mut v, self.w as usize, self.h as usize, soft / 2.0);
            out = self.with(v.into_iter().map(|v| v.round() as u8).collect());
        }
        out
    }
    /// This mask and the others, one after the other.
    pub(super) fn joined(&self, others: &[Mask], how: Join) -> Mask {
        others.iter().fold(self.clone(), |all, m| {
            let m = m.fitted(all.w, all.h);
            let both = |(a, b): (&u8, &u8)| match how {
                Join::Add => *a.max(b),
                Join::TakeAway => (u16::from(*a) * u16::from(255 - b) / 255) as u8,
                Join::Overlap => *a.min(b),
            };
            all.with(all.d.par_iter().with_min_len(PIECE).zip(&*m.d).map(both).collect())
        })
    }
    /// Full inside `self` and gone outside `outer`, going evenly over from the one edge to the other.
    pub(super) fn faded_to(&self, outer: &Mask, curved: bool) -> Mask {
        if self.d.iter().all(|v| *v < HALF) {
            return self.with(vec![0; self.d.len()]);
        }
        let outer = outer.fitted(self.w, self.h);
        let (to_inner, to_outside) = rayon::join(
            || edge_distance(&self.d, self.w as usize, self.h as usize),
            || edge_distance(&outer.inside_out().d, self.w as usize, self.h as usize),
        );
        let one = |(i, (near, far)): (usize, (&f32, &f32))| {
            if self.d[i] >= HALF {
                return 255;
            }
            // Without an edge outside, nothing fades.
            let t = if far.is_finite() { far / (near + far).max(f32::EPSILON) } else { 1.0 };
            byte(if curved { smooth(0.0, 1.0, t) } else { t })
        };
        self.with(to_inner.par_iter().zip(&to_outside).enumerate().map(one).collect())
    }
}

/// Where there is anything of a picture, as strongly as it covers.
pub(super) fn of_shape(img: &Img) -> Mask {
    Mask::of(img, |_| 1.0)
}

/// Where a picture has the colour `ink`: within `reach` of it (0 to 1), going out over `soft` more.
pub(super) fn of_colour(img: &Img, ink: [u8; 3], reach: f32, soft: f32) -> Mask {
    Mask::of(img, |c| 1.0 - step(apart(c, ink), reach + soft * 0.5, soft))
}

/// The dark, middle and light parts of a picture; together they cover it once. `ends` are the edges between them and
/// `soft` how wide those are, all as lightness from 0 to 1.
pub(super) fn of_light(img: &Img, ends: [f32; 2], soft: f32) -> [Mask; 3] {
    let [dark, bright] = [ends[0].min(ends[1]), ends[0].max(ends[1])];
    let lit = |c: [u8; 3], at: f32| step(light(c), at, soft);
    [Mask::of(img, |c| 1.0 - lit(c, dark)), Mask::of(img, |c| (lit(c, dark) - lit(c, bright)).max(0.0)), Mask::of(img, |c| lit(c, bright))]
}

/// A picture with only what the mask shows.
pub(super) fn cut_out(mut img: Img, mask: &Mask) -> Img {
    let mask = mask.fitted(img.w, img.h);
    img.d.par_chunks_exact_mut(4).with_min_len(PIECE).zip(&*mask.d).for_each(|(p, m)| p[3] = (u16::from(p[3]) * u16::from(*m) / 255) as u8);
    img
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/nodes/masks/tests.rs"]
mod tests;
