//! Brushes that work dab by dab, as a stroke goes on.
use super::{super::layers::FACE_SET, Clay, Side, Symmetry, along};
use crate::gfx::gfx3d::transform::PropShape;
use glam::Vec3;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// How high one pass of a brush lifts, of its radius, at full strength.
const LIFT: f32 = 0.07;
/// The height at which the clay brushes level, of the radius.
const CLAY: f32 = 0.18;
const STRIP: f32 = 0.15;
/// How much of the radius the square strip covers.
const SQUARE: f32 = 0.75;
/// How high Layer goes, of the radius.
const LAYER: f32 = 0.2;
/// How fast the brushes that settle points onto something do it, and those that pull the surface together.
const SETTLES: f32 = 8.0;
const STRIP_SETTLES: f32 = 10.0;
const CREASES: f32 = 2.0;
const PINCHES: f32 = 3.0;
/// How much faster than Draw lifts a mask gets dark, and Layer comes to its height.
const QUICK: f32 = 6.0;
/// How much higher than Draw goes the thin ridge of Sharp, which has less under it.
const RIDGE: f32 = 1.8;
/// How much of its way Clay thumb takes the surface along.
const SMEARS: f32 = 0.6;
/// How deep under the surface Blob has the middle of its ball, of the radius.
const BALL: f32 = 0.5;
/// Two sides of a symmetry closer than this, of the radius, are one.
const SAME_PLACE: f32 = 0.05;
/// How many times Cloth pulls its threads back to their length for a dab, and how far around the brush, in radii.
const PULLS: usize = 12;
const CLOTH: f32 = 2.0;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Kind {
    Draw,
    Sharp,
    Clay,
    Strips,
    ClayThumb,
    Layer,
    Inflate,
    Blob,
    Crease,
    Smooth,
    Flatten,
    Fill,
    Scrape,
    Pinch,
    SnakeHook,
    Nudge,
    Relax,
    Cloth,
    Mask,
    FaceSet,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Brush {
    pub kind: Kind,
    /// In the mesh's own units.
    pub radius: f32,
    /// 0 to 1.
    pub strength: f32,
    pub falloff: PropShape,
    pub symmetry: Symmetry,
    /// Carves instead of adding.
    pub is_inverse: bool,
    /// How much every dab also smooths, 0 to 1.
    pub smooths: f32,
    /// Moves the plane that Clay, Flatten and their like work to, in radii.
    pub offset: f32,
    /// Only what faces this way takes part: against the way the camera looks.
    pub faces: Option<Vec3>,
    /// Points at an open edge stay.
    pub holds_edges: bool,
}

/// One touch of the brush.
#[derive(Clone, Copy, Debug)]
pub struct Dab {
    pub at: Vec3,
    /// How far it came since the last one.
    pub travel: Vec3,
    /// The pen's pressure, 0 to 1.
    pub force: f32,
}

/// What a stroke remembers from its beginning.
#[derive(Default)]
pub struct Stroke {
    /// Where the points were that it has met.
    before: HashMap<u32, Vec3>,
    /// How high Layer has lifted a point.
    raised: HashMap<u32, f32>,
    /// The number of the face set it paints.
    set: Option<i32>,
    /// Whether it has split edges.
    has_grown: bool,
}
impl Stroke {
    /// Whether it changed anything yet.
    pub fn is_empty(&self) -> bool {
        self.before.is_empty() && self.set.is_none() && !self.has_grown
    }
    /// New points stand in the middles of edges: they come from between where the ends of those were.
    pub(super) fn grow(&mut self, first: u32, ends: &[(u32, u32)], place: impl Fn(u32) -> Vec3) {
        self.has_grown = true;
        for (p, (a, b)) in (first..).zip(ends) {
            if self.before.contains_key(a) || self.before.contains_key(b) {
                let was = |p: &u32| self.before.get(p).copied().unwrap_or_else(|| place(*p));
                let between = (was(a) + was(b)) / 2.0;
                self.before.insert(p, between);
            }
            let raised = |p: &u32| self.raised.get(p).copied();
            if raised(a).or(raised(b)).is_some() {
                let between = (raised(a).unwrap_or(0.0) + raised(b).unwrap_or(0.0)) / 2.0;
                self.raised.insert(p, between);
            }
        }
    }
}

/// What a brush knows of the place it is on.
struct Place {
    at: Vec3,
    travel: Vec3,
    /// Of the surface under it, and the middle of that.
    normal: Vec3,
    middle: Vec3,
}

impl Clay {
    pub fn dab(&mut self, brush: &Brush, dab: Dab, stroke: &mut Stroke) {
        // On the mirror itself both sides are one, and must not count twice. What goes across it there then goes nowhere.
        let mut spots: Vec<(Vec3, Vec3, f32, Side)> = vec![];
        for side in brush.symmetry.sides() {
            let (at, travel) = (side.of(dab.at), side.of(dab.travel));
            match spots.iter_mut().find(|(sum, _, count, _)| (*sum / *count).distance(at) < brush.radius * SAME_PLACE) {
                Some(spot) => (spot.0, spot.1, spot.2) = (spot.0 + at, spot.1 + travel, spot.2 + 1.0),
                None => spots.push((at, travel, 1.0, side)),
            }
        }
        for (at, travel, count, side) in spots {
            let brush = Brush { faces: brush.faces.map(|way| side.of(way)), ..brush.clone() };
            self.dab_side(&brush, Dab { at: at / count, travel: travel / count, ..dab }, stroke);
        }
    }
    fn dab_side(&mut self, brush: &Brush, dab: Dab, stroke: &mut Stroke) {
        if brush.kind == Kind::FaceSet {
            return self.paint_set(brush, dab.at, stroke);
        }
        let weight = |(p, far): (u32, f32)| {
            let is_seen = brush.faces.is_none_or(|way| self.normals[p as usize].dot(way) > 0.0);
            (p, if is_seen { brush.falloff.weight(far, brush.radius, p) } else { 0.0 })
        };
        let near: Vec<(u32, f32)> = self.near(dab.at, brush.radius).into_iter().map(weight).filter(|(_, w)| *w > 0.0).collect();
        let whole: f32 = near.iter().map(|(_, w)| w).sum();
        if whole <= 0.0 {
            return;
        }
        let amount = brush.strength * dab.force;
        let sign = if brush.is_inverse { -1.0 } else { 1.0 };
        if brush.kind == Kind::Mask {
            let step = (amount * LIFT * QUICK).min(1.0) * sign;
            let new: Vec<(u32, f32)> = near.iter().map(|(p, w)| (*p, self.mask(*p) + step * w)).collect();
            stroke.before.extend(near.iter().map(|(p, _)| (*p, self.mesh.point(*p))));
            return self.set_mask(new);
        }
        let normal = near.iter().map(|(p, w)| self.normals[*p as usize] * *w).sum::<Vec3>().normalize_or_zero();
        let middle = near.iter().map(|(p, w)| self.mesh.point(*p) * *w).sum::<Vec3>() / whole;
        let place = Place { at: dab.at, travel: dab.travel, normal, middle: middle + normal * brush.offset * brush.radius };
        for (p, w) in &near {
            stroke.before.entry(*p).or_insert(self.mesh.points[*p as usize]);
            if brush.kind == Kind::Layer {
                let raised = stroke.raised.entry(*p).or_default();
                *raised = (*raised + w * amount * LIFT * QUICK * brush.radius).min(LAYER * brush.radius);
            }
        }
        let step = |(p, w): &(u32, f32)| {
            let free = self.freedom(brush, *p);
            let to = self.moved(brush, &place, (*p, *w, free), amount, sign, stroke);
            (free > 0.0).then_some((*p, to))
        };
        let to: Vec<(u32, Vec3)> = near.par_iter().filter_map(step).collect();
        self.put(&to);
        if brush.kind == Kind::Cloth {
            self.keep_lengths(place.at, brush.radius * CLOTH, stroke);
        }
        if brush.smooths > 0.0 && brush.kind != Kind::Smooth {
            let by = |(p, w): &(u32, f32)| {
                let at = self.mesh.point(*p);
                (*p, at + (self.between(*p) - at) * brush.smooths * w * self.freedom(brush, *p))
            };
            let to: Vec<(u32, Vec3)> = near.par_iter().map(by).collect();
            self.put(&to);
        }
    }
    /// How free a point is to go: the mask holds it, and the brush can hold what lies at a border.
    fn freedom(&self, brush: &Brush, p: u32) -> f32 {
        if brush.holds_edges && self.is_at_border(p) { 0.0 } else { self.free[p as usize] }
    }
    /// Where a dab moves a point of weight `w` that is `free` to go.
    fn moved(&self, brush: &Brush, place: &Place, (p, w, free): (u32, f32, f32), amount: f32, sign: f32, stroke: &Stroke) -> Vec3 {
        let &Place { at, travel, normal, middle } = place;
        let (here, own, radius) = (self.mesh.point(p), self.normals[p as usize], brush.radius);
        let w = w * free;
        let lift = amount * LIFT * radius;
        // How far it goes towards where it settles.
        let settle = |fast: f32| (amount * LIFT * fast * w).min(1.0);
        let height = (here - middle).dot(normal);
        match brush.kind {
            Kind::Draw => here + normal * lift * w * sign,
            Kind::Sharp => {
                let close = (1.0 - here.distance(at) / radius).max(0.0);
                here + own * lift * close.powi(3) * free * RIDGE * sign
            }
            Kind::Clay => {
                let up = radius * CLAY * sign - height;
                if up * sign > 0.0 { here + normal * up * settle(SETTLES) } else { here }
            }
            Kind::Strips => {
                let from = here - at;
                let far = match along(travel, normal).try_normalize() {
                    Some(way) => from.dot(way).abs().max(from.dot(way.cross(normal)).abs()) / (radius * SQUARE),
                    None => from.length() / radius,
                };
                let up = radius * STRIP * sign - height;
                let share = (amount * LIFT * STRIP_SETTLES * free * (1.0 - far.powi(4))).clamp(0.0, 1.0);
                if up * sign > 0.0 { here + normal * up * share } else { here }
            }
            Kind::ClayThumb => here - normal * height * settle(SETTLES) + travel * w * SMEARS,
            Kind::Layer => {
                let from = stroke.before.get(&p).copied().unwrap_or(here);
                from + own * stroke.raised.get(&p).copied().unwrap_or(0.0) * free * sign
            }
            Kind::Inflate => here + own * lift * w * sign,
            Kind::Blob => here + (here - (at - normal * radius * BALL)).normalize_or_zero() * lift * w * sign,
            Kind::Crease => here + along(at - here, normal) * settle(CREASES) + normal * lift * w * w * sign,
            Kind::Pinch => here + along(at - here, normal) * settle(PINCHES) * sign,
            Kind::Smooth => here + (self.between(p) - here) * settle(SETTLES),
            Kind::Relax => here + along(self.between(p) - here, own) * settle(SETTLES),
            Kind::Flatten => here - normal * height * settle(SETTLES),
            Kind::Fill if height * sign < 0.0 => here - normal * height * settle(SETTLES),
            Kind::Scrape if height * sign > 0.0 => here - normal * height * settle(SETTLES),
            Kind::SnakeHook | Kind::Cloth => here + travel * w,
            Kind::Nudge => here + along(travel, own) * w,
            Kind::Fill | Kind::Scrape | Kind::Mask | Kind::FaceSet => here,
        }
    }
    /// Pulls the edges around a place back to the length they had before the stroke, as threads do.
    fn keep_lengths(&mut self, middle: Vec3, reach: f32, stroke: &mut Stroke) {
        let near = self.near(middle, reach);
        for (p, _) in &near {
            stroke.before.entry(*p).or_insert(self.mesh.points[*p as usize]);
        }
        let free: HashMap<u32, f32> =
            near.iter().map(|(p, far)| (*p, self.free[*p as usize] * (1.0 - (far / reach).powi(2)).clamp(0.0, 1.0))).collect();
        let mut now: HashMap<u32, Vec3> = near.iter().map(|(p, _)| (*p, self.mesh.point(*p))).collect();
        let mesh = &self.mesh;
        let mut threads: Vec<u32> = near.iter().flat_map(|(p, _)| mesh.topology().point_edges.row(*p).iter().copied()).collect();
        threads.sort_unstable();
        threads.dedup();
        let before = |p: u32| stroke.before.get(&p).copied().unwrap_or_else(|| mesh.point(p));
        let threads: Vec<(u32, u32, f32)> =
            threads.into_iter().map(|e| mesh.edges()[e as usize]).map(|e| (e.0, e.1, before(e.0).distance(before(e.1)))).collect();
        for _ in 0..PULLS {
            for &(a, b, length) in &threads {
                let place = |p: u32| now.get(&p).copied().unwrap_or_else(|| mesh.point(p));
                let [share_a, share_b] = [a, b].map(|p| free.get(&p).copied().unwrap_or(0.0));
                let (apart, both) = (place(b) - place(a), share_a + share_b);
                let is = apart.length();
                if is < f32::EPSILON || both < f32::EPSILON {
                    continue;
                }
                let fix = apart * ((is - length) / is) * 0.5;
                for (p, share, way) in [(a, share_a, 1.0), (b, share_b, -1.0)] {
                    if let Some(at) = now.get_mut(&p) {
                        *at += fix * way * (share / both) * share.sqrt();
                    }
                }
            }
        }
        let to: Vec<(u32, Vec3)> = now.into_iter().collect();
        self.put(&to);
    }
    /// Gives the faces under the brush the number of the stroke's face set. Carving takes them out of any.
    fn paint_set(&mut self, brush: &Brush, at: Vec3, stroke: &mut Stroke) {
        let faces: Vec<u32> = self.near(at, brush.radius).iter().flat_map(|(p, _)| self.mesh.point_faces(*p)).collect();
        let is_under = |f: &u32| {
            let is_seen = brush.faces.is_none_or(|way| self.mesh.face_area(*f).dot(way) > 0.0);
            is_seen
                && !self.mesh.is_hidden(super::super::choice::Element::Face, *f)
                && self.mesh.face_centre(*f).distance(at) < brush.radius
        };
        let faces: Vec<u32> = faces.into_iter().filter(is_under).collect();
        if faces.is_empty() {
            return;
        }
        let fresh = self.mesh.next_face_set();
        let sets = self.mesh.layer_mut(FACE_SET, "");
        let set = if brush.is_inverse { 0 } else { stroke.set.unwrap_or(fresh) };
        stroke.set = Some(set);
        for f in faces {
            sets[f as usize] = set;
        }
    }
}
