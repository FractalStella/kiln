//! Brushes that take hold of the clay once and follow the mouse.
use super::{Clay, Side, Symmetry, along};
use crate::gfx::gfx3d::transform::PropShape;
use glam::{Quat, Vec3};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// How far Elastic grab reaches, in radii, and how close half of its pull is felt.
const ELASTIC: f32 = 3.0;
const FIRM: f32 = 0.75;
/// The part of the radius that Pose turns as one piece.
const LIMB: f32 = 0.5;
/// Where Pose looks for the joint, in radii.
const JOINT: std::ops::Range<f32> = 0.9..1.3;
/// What weighs less is not taken along.
const LEAST: f32 = 1e-4;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Pull {
    Grab,
    Elastic,
    Thumb,
    Twist,
    Pose,
}

/// A point that is held, where it was, and how much it goes along.
struct Taken {
    point: u32,
    from: Vec3,
    weight: f32,
    /// Near the mirror more than one side holds it: how much this one counts for.
    share: f32,
}
/// What one side of a pull holds.
struct Held {
    side: Side,
    points: Vec<Taken>,
    middle: Vec3,
    normal: Vec3,
    joint: Vec3,
}
pub struct Hold {
    kind: Pull,
    radius: f32,
    held: Vec<Held>,
}

impl Clay {
    pub fn hold(&self, kind: Pull, at: Vec3, (radius, falloff): (f32, PropShape), symmetry: &Symmetry) -> Hold {
        let reach = if kind == Pull::Elastic { radius * ELASTIC } else { radius };
        let share = |p: u32, far: f32| match kind {
            Pull::Elastic => PropShape::Smooth.weight(far, reach, p).sqrt() / (1.0 + (far / (radius * FIRM)).powi(3)),
            Pull::Pose if far < radius * LIMB => 1.0,
            Pull::Pose => PropShape::Smooth.weight(far - radius * LIMB, radius * (1.0 - LIMB), p),
            _ => falloff.weight(far, radius, p),
        };
        let mut held = vec![];
        for side in symmetry.sides() {
            let middle = side.of(at);
            let near = self.near(middle, reach).into_iter();
            let points: Vec<Taken> = near
                .map(|(p, far)| Taken { point: p, from: self.mesh.point(p), weight: share(p, far) * self.free[p as usize], share: 1.0 })
                .filter(|t| t.weight > LEAST)
                .collect();
            if points.is_empty() {
                continue;
            }
            let normal = points.iter().map(|t| self.normals[t.point as usize] * t.weight).sum::<Vec3>().normalize_or_zero();
            let joint = if kind == Pull::Pose { self.joint(middle, radius).unwrap_or(middle - normal * radius) } else { middle };
            held.push(Held { side, points, middle, normal, joint });
        }
        let mut whole: HashMap<u32, f32> = HashMap::new();
        held.iter().flat_map(|h| &h.points).for_each(|t| *whole.entry(t.point).or_default() += t.weight);
        held.iter_mut().flat_map(|h| &mut h.points).for_each(|t| t.share = t.weight / whole[&t.point]);
        Hold { kind, radius, held }
    }
    /// The middle of what is just outside the brush.
    fn joint(&self, middle: Vec3, radius: f32) -> Option<Vec3> {
        let rim = self.near(middle, radius * JOINT.end).into_iter().filter(|(_, far)| *far >= radius * JOINT.start);
        let (sum, count) = rim.fold((Vec3::ZERO, 0.0), |(s, n), (p, _)| (s + self.mesh.point(p), n + 1.0));
        (count > 0.0).then(|| sum / count)
    }
    /// Moves what is held by `way`, from where it was taken. `angle` is how far Twist turns it.
    pub fn pull(&mut self, hold: &Hold, way: Vec3, angle: f32) {
        let mut to: HashMap<u32, Vec3> = HashMap::new();
        for h in &hold.held {
            let way = h.side.of(way);
            let turn = match hold.kind {
                Pull::Pose => {
                    let [from, to] = [h.middle, h.middle + way].map(|p| (p - h.joint).normalize_or(h.normal));
                    Quat::from_rotation_arc(from, to)
                }
                // A mirror turns it the other way round.
                Pull::Twist => Quat::from_axis_angle(h.normal.try_normalize().unwrap_or(Vec3::Y), angle * h.side.flip.element_product()),
                _ => Quat::IDENTITY,
            };
            let place = |t: &Taken| {
                let Taken { point, from, weight, share } = *t;
                let to = match hold.kind {
                    Pull::Grab | Pull::Elastic => from + way * weight,
                    Pull::Thumb => from + along(way, h.normal) * weight,
                    Pull::Twist | Pull::Pose => h.joint + Quat::IDENTITY.slerp(turn, weight) * (from - h.joint),
                };
                (point, to * share)
            };
            let places: Vec<(u32, Vec3)> = h.points.par_iter().map(place).collect();
            for (p, at) in places {
                *to.entry(p).or_insert(Vec3::ZERO) += at;
            }
        }
        let to: Vec<(u32, Vec3)> = to.into_iter().collect();
        self.put(&to);
    }
}
impl Hold {
    pub fn is_empty(&self) -> bool {
        self.held.is_empty()
    }
    pub fn radius(&self) -> f32 {
        self.radius
    }
}
