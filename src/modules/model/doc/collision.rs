//! What a game bumps into at an object, instead of its many faces.
use super::Body;
use crate::gfx::gfx3d::hull::{hull, hull_edges};
use glam::{Mat4, Vec3, Vec3Swizzles};
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug, Serialize, Deserialize)]
pub enum Collision {
    #[default]
    None,
    Box,
    Ball,
    /// Upright, with round ends.
    Capsule,
    Hull,
    Mesh,
}
impl Collision {
    pub const ALL: [(Collision, &'static str, &'static str); 6] = [
        (Collision::None, "None", "Things in the game go through it"),
        (Collision::Box, "Box", "The fastest: a box around it"),
        (Collision::Ball, "Ball", "Fast: a ball around it"),
        (Collision::Capsule, "Capsule", "Fast: an upright pill, for people and posts"),
        (Collision::Hull, "Hull", "A tight wrap without hollows, for things that move"),
        (Collision::Mesh, "Every face", "Exact but slow, and only for what never moves"),
    ];
    pub fn label(self) -> &'static str {
        Self::ALL.iter().find(|a| a.0 == self).map_or("", |a| a.1)
    }
    /// The lines that show it, in the space of the object.
    pub fn lines(self, body: &Body) -> Vec<[Vec3; 2]> {
        let Some((low, high)) = body.mesh.bounds() else { return vec![] };
        match self {
            Collision::None => vec![],
            Collision::Mesh => body.mesh.edges().iter().map(|&(a, b)| [body.mesh.point(a), body.mesh.point(b)]).collect(),
            Collision::Hull => hull_edges(&hull(body.mesh.points())),
            Collision::Box => {
                let corner = |k: u32| Vec3::select(glam::BVec3::new(k & 1 > 0, k & 2 > 0, k & 4 > 0), high, low);
                let from = (0..8).flat_map(|k| [1, 2, 4].map(|way| (k, way)));
                from.filter(|(k, way)| k & way == 0).map(|(k, way)| [corner(k), corner(k | way)]).collect()
            }
            Collision::Ball => {
                let middle = (low + high) / 2.0;
                let radius = body.mesh.points().iter().map(|p| p.distance(middle)).fold(0.0, f32::max);
                let place = Mat4::from_translation(middle) * Mat4::from_scale(Vec3::splat(radius));
                [Vec3::X, Vec3::Y, Vec3::Z].into_iter().flat_map(|axis| arc(place, axis, 0.0..TAU)).collect()
            }
            Collision::Capsule => capsule(body, (low + high) / 2.0, high.y - low.y),
        }
    }
}

/// The sides of a whole ring.
const RING: usize = 48;
/// A part of a ring of one metre around an axis, put in its place.
fn arc(place: Mat4, axis: Vec3, part: std::ops::Range<f32>) -> impl Iterator<Item = [Vec3; 2]> {
    let (u, v) = (axis.zxy(), axis.yzx());
    let sides = ((part.end - part.start) / TAU * RING as f32).round().max(1.0) as usize;
    let at = move |k: usize| {
        let (sin, cos) = (part.start + (part.end - part.start) * k as f32 / sides as f32).sin_cos();
        place.transform_point3(u * cos + v * sin)
    };
    (0..sides).map(move |k| [at(k), at(k + 1)])
}
fn capsule(body: &Body, middle: Vec3, height: f32) -> Vec<[Vec3; 2]> {
    let radius = body.mesh.points().iter().map(|p| (*p - middle).with_y(0.0).length()).fold(0.0, f32::max);
    let half = (height / 2.0 - radius).max(0.0);
    let end = |y: f32| Mat4::from_translation(middle + Vec3::Y * y) * Mat4::from_scale(Vec3::splat(radius));
    let mut lines: Vec<[Vec3; 2]> = [end(half), end(-half)].into_iter().flat_map(|e| arc(e, Vec3::Y, 0.0..TAU)).collect();
    for way in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
        lines.push([middle + way * radius + Vec3::Y * half, middle + way * radius - Vec3::Y * half]);
    }
    for axis in [Vec3::X, Vec3::Z] {
        // Where on the ring the top is: around X it starts there, around Z a quarter before.
        let up = if axis == Vec3::X { 0.0 } else { 0.25 };
        let turn = |from: f32| (up + from - 0.25) * TAU..(up + from + 0.25) * TAU;
        lines.extend(arc(end(half), axis, turn(0.0)).chain(arc(end(-half), axis, turn(0.5))));
    }
    lines
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/doc/collision/tests.rs"]
mod tests;
