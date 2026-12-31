//! Changes of the whole mesh at once, and those of the mask.
use super::{Clay, along};
use crate::gfx::gfx3d::transform::noise;
use glam::Vec3;
use rayon::prelude::*;

/// How far the filters that go along the normal move a point, of an edge's length.
const PUFF: f32 = 0.4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Filter {
    Smooth,
    Inflate,
    Deflate,
    Roughen,
    Sharpen,
    Relax,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MaskChange {
    Clear,
    Fill,
    Invert,
    Blur,
    Sharpen,
    /// By one row of points.
    Grow,
    Shrink,
}

impl Clay {
    /// `strength` is 0 to 1. The mask holds what it covers.
    pub fn filter(&mut self, what: Filter, strength: f32, seed: u32) {
        let edges = self.mesh.edges();
        let length = |e: &super::super::Edge| self.mesh.point(e.0).distance(self.mesh.point(e.1));
        let step = edges.par_iter().map(length).sum::<f32>() / edges.len().max(1) as f32;
        let to = |p: u32| {
            let (here, normal) = (self.mesh.point(p), self.normals[p as usize]);
            let (w, mean) = (self.free[p as usize] * strength.clamp(0.0, 1.0), self.between(p) - here);
            let by = match what {
                Filter::Smooth => mean,
                Filter::Sharpen => -mean * 0.5,
                Filter::Relax => along(mean, normal),
                Filter::Inflate => normal * step * PUFF,
                Filter::Deflate => -normal * step * PUFF,
                Filter::Roughen => normal * step * (noise(seed, p, 21) - 0.5),
            };
            (p, here + by * w)
        };
        let to: Vec<(u32, Vec3)> = (0..self.mesh.points.len() as u32).into_par_iter().map(to).collect();
        self.put(&to);
    }
    pub fn change_mask(&mut self, what: MaskChange) {
        let around = |p: u32| self.mesh.neighbours(p).map(|q| self.mask(q));
        let to = |p: u32| {
            let is = self.mask(p);
            let mean = || {
                let (sum, count) = around(p).fold((is, 1.0), |(s, n), v| (s + v, n + 1.0));
                sum / count
            };
            let new = match what {
                MaskChange::Clear => 0.0,
                MaskChange::Fill => 1.0,
                MaskChange::Invert => 1.0 - is,
                MaskChange::Blur => mean(),
                MaskChange::Sharpen => is + (is - mean()),
                MaskChange::Grow => around(p).fold(is, f32::max),
                MaskChange::Shrink => around(p).fold(is, f32::min),
            };
            (p, new)
        };
        let new: Vec<(u32, f32)> = (0..self.mesh.points.len() as u32).into_par_iter().map(to).collect();
        self.set_mask(new);
    }
}
