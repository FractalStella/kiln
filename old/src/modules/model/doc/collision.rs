//! What a game bumps into at an object, instead of its many faces.
use super::Body;
use crate::gfx::gfx3d::hull::{hull, hull_edges};
use glam::{BVec3, Mat4, Vec3, Vec3Swizzles};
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
    /// What the game makes for a body that stands in the scene at some scale, or None when there is nothing to bump into.
    /// It is measured with the scale in it, as a ball in a game stays a ball under a stretched object.
    pub fn shape(self, body: &Body, scale: Vec3) -> Option<Bumper> {
        // Squashed flat there is no way back from the shape to the object.
        if scale.abs().min_element() < THINNEST {
            return None;
        }
        let points: Vec<Vec3> = body.mesh.points().iter().map(|p| *p * scale).collect();
        let (low, high) =
            points.iter().fold(None, |b: Option<(Vec3, Vec3)>, p| Some(b.map_or((*p, *p), |(low, high)| (low.min(*p), high.max(*p)))))?;
        let middle = (low + high) / 2.0;
        let reach = |across: Vec3| points.iter().map(|p| ((*p - middle) * across).length()).fold(0.0, f32::max);
        Some(match self {
            Collision::None => return None,
            Collision::Box => Bumper::Box { middle, size: high - low },
            Collision::Ball => Bumper::Ball { middle, radius: reach(Vec3::ONE) },
            Collision::Capsule => {
                let radius = reach(Vec3::new(1.0, 0.0, 1.0));
                Bumper::Capsule { middle, radius, height: (high.y - low.y).max(radius * 2.0) }
            }
            Collision::Hull => Bumper::Hull(Some(hull(&points)).filter(|sides| !sides.is_empty())?),
            Collision::Mesh => Bumper::Mesh,
        })
    }
    /// The lines that show the shape, in the space of the object.
    pub fn lines(self, body: &Body, scale: Vec3) -> Vec<[Vec3; 2]> {
        let lines = match self.shape(body, scale) {
            None => return vec![],
            Some(Bumper::Mesh) => return body.mesh.edges().iter().map(|&(a, b)| [body.mesh.point(a), body.mesh.point(b)]).collect(),
            Some(Bumper::Hull(sides)) => hull_edges(&sides),
            Some(Bumper::Box { middle, size }) => {
                let corner =
                    |k: u32| middle + size * (Vec3::select(BVec3::new(k & 1 > 0, k & 2 > 0, k & 4 > 0), Vec3::ONE, Vec3::ZERO) - 0.5);
                let from = (0..8).flat_map(|k| [1, 2, 4].map(|way| (k, way)));
                from.filter(|(k, way)| k & way == 0).map(|(k, way)| [corner(k), corner(k | way)]).collect()
            }
            Some(Bumper::Ball { middle, radius }) => {
                let place = Mat4::from_translation(middle) * Mat4::from_scale(Vec3::splat(radius));
                [Vec3::X, Vec3::Y, Vec3::Z].into_iter().flat_map(|axis| arc(place, axis, 0.0..TAU)).collect()
            }
            Some(Bumper::Capsule { middle, radius, height }) => capsule(middle, radius, height / 2.0 - radius),
        };
        lines.into_iter().map(|l| l.map(|p| p / scale)).collect()
    }
    /// Whether another scale makes more than the same shape stretched.
    pub(super) fn is_round(self) -> bool {
        matches!(self, Collision::Ball | Collision::Capsule)
    }
}

/// A scale below this counts as flat.
const THINNEST: f32 = 1e-6;

/// What a game bumps into, with its measures in the scene's metres, around the place of the object.
#[derive(Clone, PartialEq, Debug)]
pub enum Bumper {
    Box {
        middle: Vec3,
        size: Vec3,
    },
    Ball {
        middle: Vec3,
        radius: f32,
    },
    /// Upright. The height goes from the top of one round end to the bottom of the other.
    Capsule {
        middle: Vec3,
        radius: f32,
        height: f32,
    },
    /// Triangles that look outwards.
    Hull(Vec<[Vec3; 3]>),
    /// The faces of the mesh itself.
    Mesh,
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
/// `half`: how far the middle of each round end is from the middle.
fn capsule(middle: Vec3, radius: f32, half: f32) -> Vec<[Vec3; 2]> {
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
