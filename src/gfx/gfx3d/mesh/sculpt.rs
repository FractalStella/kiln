//! Sculpting: brushes that move the points of a mesh like clay.
//!
//! - here: the clay, which finds the points under a brush quickly and keeps its normals right while they move; the mask and
//!   the symmetry.
//! - `brush`: brushes that work dab by dab.
//! - `pull`: brushes that take hold once and follow the mouse.
//! - `finer`: detail that grows where a brush touches the mesh.
//! - `trim`: cutting away what lies under a drawn outline.
//! - `whole`: changes of the whole mesh at once, and those of the mask.
use super::{
    Mesh,
    layers::{HIDDEN, MASK, Role},
};
use crate::gfx::gfx3d::pick::{Bvh, Ray, tri_hit};
use glam::{Quat, Vec3};
use rayon::prelude::*;

pub mod brush;
mod finer;
pub mod pull;
mod sets;
pub mod trim;
pub mod whole;

/// More copies of a brush around an axis than this only hide each other.
pub const MOST_AROUND: u32 = 64;
/// The search is made again once a ray has to look through this much more than when it was new.
const LOOSE: f32 = 1.5;
/// A point that is masked more than this does not move at all.
const HELD: f32 = 0.999;

/// Which parts of the mesh get the same stroke.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Symmetry {
    pub mirror: [bool; 3],
    /// How many times around `axis`: 1 for no copies.
    pub around: u32,
    pub axis: usize,
}
impl Default for Symmetry {
    fn default() -> Self {
        Symmetry { mirror: [false; 3], around: 1, axis: 1 }
    }
}
/// One of the places that symmetry gives a stroke.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Side {
    flip: Vec3,
    turn: Quat,
}
impl Side {
    pub fn of(&self, v: Vec3) -> Vec3 {
        self.turn * (v * self.flip)
    }
}
impl Symmetry {
    pub fn sides(&self) -> Vec<Side> {
        let mut flips = vec![Vec3::ONE];
        for k in (0..3).filter(|k| self.mirror[*k]) {
            let mut other = Vec3::ONE;
            other[k] = -1.0;
            flips.extend(flips.clone().into_iter().map(|f| f * other));
        }
        let n = self.around.clamp(1, MOST_AROUND);
        let turn = |i: u32| Quat::from_axis_angle(Vec3::AXES[self.axis.min(2)], std::f32::consts::TAU * i as f32 / n as f32);
        flips.into_iter().flat_map(|flip| (0..n).map(move |i| Side { flip, turn: turn(i) })).collect()
    }
}

/// Where a ray meets the clay.
#[derive(Clone, Copy, Debug)]
pub struct Touch {
    pub at: Vec3,
    pub normal: Vec3,
    pub face: u32,
}

/// A mesh that is being sculpted. Faces that are hidden take no part.
pub struct Clay {
    mesh: Mesh,
    normals: Vec<Vec3>,
    /// How far each point may move: 0 where it is masked.
    free: Vec<f32>,
    /// Three points of each triangle, and its face.
    tris: Vec<[u32; 4]>,
    tree: Bvh,
    /// What the tree cost when it was new.
    cost: f32,
}

impl Clay {
    pub fn new(mesh: Mesh) -> Clay {
        let tris = mesh.open_triangles();
        let (normals, tree) = (mesh.point_normals(), tree(&mesh, &tris));
        let mut clay = Clay { free: vec![], normals, tris, cost: tree.cost(), tree, mesh };
        clay.read_mask();
        clay
    }
    pub fn mesh(&self) -> &Mesh {
        &self.mesh
    }
    pub fn normals(&self) -> &[Vec3] {
        &self.normals
    }
    fn read_mask(&mut self) {
        let free = |masked: &f32| if *masked > HELD { 0.0 } else { 1.0 - masked.max(0.0) };
        self.free = self.mesh.layer(MASK, "").map_or_else(|| vec![1.0; self.mesh.points.len()], |m| m.iter().map(free).collect());
    }
    /// How much of the clay each point is kept from the brushes, 0 to 1.
    pub fn mask(&self, p: u32) -> f32 {
        1.0 - self.free[p as usize]
    }
    /// Gives points another mask. A mesh without any keeps no layer for it.
    fn set_mask(&mut self, to: impl IntoIterator<Item = (u32, f32)>) {
        let mask = self.mesh.layer_mut(MASK, "");
        for (p, v) in to {
            mask[p as usize] = v.clamp(0.0, 1.0);
        }
        if mask.iter().all(|v| *v == 0.0) {
            self.mesh.remove_layer(Role::Mask, "");
        }
        self.read_mask();
    }
    /// The nearest place of the clay on a ray.
    pub fn touch(&self, (from, way): Ray) -> Option<Touch> {
        let tri = |i: u32| {
            let [a, b, c, _] = self.tris[i as usize];
            [a, b, c].map(|p| self.mesh.point(p))
        };
        let (i, far) = self.tree.closest(from, way, f32::INFINITY, |i, most| tri_hit(&tri(i), from, way).filter(|t| *t < most))?;
        let [a, b, c] = tri(i);
        Some(Touch { at: from + way * far, normal: (b - a).cross(c - a).normalize_or_zero(), face: self.tris[i as usize][3] })
    }
    /// The points closer to `middle` than `reach`, each with its distance.
    fn near(&self, middle: Vec3, reach: f32) -> Vec<(u32, f32)> {
        let tris = self.tree.touching(middle - reach, middle + reach);
        let mut points: Vec<u32> = tris.iter().flat_map(|t| self.tris[*t as usize][..3].iter().copied()).collect();
        points.par_sort_unstable();
        points.dedup();
        let far = |p: u32| (p, self.mesh.point(p).distance(middle));
        points.into_par_iter().map(far).filter(|(_, far)| *far < reach).collect()
    }
    /// Puts points somewhere else; the normals and the search follow. One that would go nowhere stays.
    fn put(&mut self, to: &[(u32, Vec3)]) {
        let mut region = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        let mut met = vec![];
        for (p, at) in to.iter().filter(|(_, at)| at.is_finite()) {
            let was = std::mem::replace(&mut self.mesh.points_mut()[*p as usize], *at);
            if was != *at {
                region = (region.0.min(was).min(*at), region.1.max(was).max(*at));
                met.push(*p);
            }
        }
        if met.is_empty() {
            return;
        }
        let (mesh, tris) = (&self.mesh, &self.tris);
        self.tree.refit(region, &|t| around(mesh, &tris[t as usize]));
        // The faces around a moved point lean another way, so every point of theirs does.
        let mut changed: Vec<u32> =
            met.par_iter().flat_map_iter(|p| mesh.point_faces(*p).flat_map(|f| mesh.face(f).iter().copied())).collect();
        changed.par_sort_unstable();
        changed.dedup();
        let normal = |p: u32| mesh.point_normal(p, |f| mesh.face_area(f).normalize_or_zero()).map(|n| (p, n));
        let new: Vec<(u32, Vec3)> = changed.into_par_iter().filter_map(normal).collect();
        for (p, normal) in new {
            self.normals[p as usize] = normal;
        }
    }
    /// Makes the search quick again after strokes that moved much. Too slow for the middle of one.
    pub fn tidy(&mut self) {
        if self.tree.cost() > self.cost * LOOSE {
            self.tree = tree(&self.mesh, &self.tris);
            self.cost = self.tree.cost();
        }
    }
    /// The middle of the points around one; itself when there are none.
    fn between(&self, p: u32) -> Vec3 {
        let (sum, count) = self.mesh.neighbours(p).fold((Vec3::ZERO, 0.0), |(s, n), q| (s + self.mesh.point(q), n + 1.0));
        if count > 0.0 { sum / count } else { self.mesh.point(p) }
    }
    /// Whether a point lies at an open edge.
    fn is_at_border(&self, p: u32) -> bool {
        self.mesh.topology().point_edges.row(p).iter().any(|e| self.mesh.is_border(*e))
    }
    /// Whether some faces take no part.
    pub fn has_hidden(&self) -> bool {
        self.mesh.layer(HIDDEN, "").is_some_and(|h| h.contains(&true))
    }
}

fn tree(mesh: &Mesh, tris: &[[u32; 4]]) -> Bvh {
    let (low, high) = tris.par_iter().map(|t| around(mesh, t)).unzip::<_, _, Vec<_>, Vec<_>>();
    Bvh::build(&low, &high)
}
/// The box around a triangle.
fn around(mesh: &Mesh, t: &[u32; 4]) -> (Vec3, Vec3) {
    let [a, b, c] = [t[0], t[1], t[2]].map(|p| mesh.point(p));
    (a.min(b).min(c), a.max(b).max(c))
}
/// The part of `v` that runs along a surface.
fn along(v: Vec3, normal: Vec3) -> Vec3 {
    v - normal * v.dot(normal)
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/gfx3d/mesh/sculpt/tests.rs"]
mod tests;
