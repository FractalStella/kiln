//! What lies under a box or a brush that is drawn over the view.
use crate::{
    gfx::gfx3d::{
        grab::Eye,
        mesh::{Mesh, choice::Element},
    },
    modules::model::doc::{Body, Id, work::State},
};
use glam::{Mat4, Vec2, Vec3};
use rayon::prelude::*;
use std::collections::BTreeSet;

/// How things in one space are seen in the view.
#[derive(Clone, Copy)]
pub struct Sight {
    matrix: Mat4,
    size: Vec2,
}
impl Sight {
    pub fn new(eye: Eye, world: Mat4) -> Sight {
        Sight { matrix: eye.cam.view_proj(eye.size.x / eye.size.y.max(1.0)) * world, size: eye.size }
    }
    /// The place in the view, and as Z how far away it is; not above 0 behind the eye.
    pub fn seen(&self, p: Vec3) -> Vec3 {
        let c = self.matrix * p.extend(1.0);
        let at = Vec2::new(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5) * self.size;
        at.extend(c.w)
    }
    fn place(&self, p: Vec3) -> Option<Vec2> {
        let seen = self.seen(p);
        (seen.z > 0.0 && seen.is_finite()).then(|| seen.truncate())
    }
}

/// A part of the view.
#[derive(Clone, Copy, Debug)]
pub enum Area {
    Frame {
        low: Vec2,
        high: Vec2,
    },
    /// Where a round brush went from one place to another.
    Stroke {
        from: Vec2,
        to: Vec2,
        reach: f32,
    },
}
impl Area {
    /// A box that was drawn from one corner to the other.
    pub fn frame(a: Vec2, b: Vec2) -> Area {
        Area::Frame { low: a.min(b), high: a.max(b) }
    }
    fn holds(&self, p: Vec2) -> bool {
        match *self {
            Area::Frame { low, high } => p.cmpge(low).all() && p.cmple(high).all(),
            Area::Stroke { from, to, reach } => beside_line(p, from, to) <= reach,
        }
    }
    /// Whether any part of the line from `a` to `b` is in it.
    fn touches(&self, a: Vec2, b: Vec2) -> bool {
        let (low, high) = match *self {
            Area::Frame { low, high } => (low, high),
            Area::Stroke { from, to, reach } => {
                let ends = [(a, from, to), (b, from, to), (from, a, b), (to, a, b)];
                return cross(a, b, from, to) || ends.into_iter().any(|(p, a, b)| beside_line(p, a, b) <= reach);
            }
        };
        let way = b - a;
        // The shares of the line between which it is within both the width and the height.
        let (mut from, mut to) = (0.0f32, 1.0f32);
        for k in 0..2 {
            if way[k] == 0.0 {
                if a[k] < low[k] || a[k] > high[k] {
                    return false;
                }
                continue;
            }
            let (s, t) = ((low[k] - a[k]) / way[k], (high[k] - a[k]) / way[k]);
            (from, to) = (from.max(s.min(t)), to.min(s.max(t)));
        }
        from <= to
    }
}
/// How far a place is from the line from `a` to `b`.
fn beside_line(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let way = b - a;
    let share = if way == Vec2::ZERO { 0.0 } else { ((p - a).dot(way) / way.length_squared()).clamp(0.0, 1.0) };
    p.distance(a + way * share)
}
/// Whether the lines from `a` to `b` and from `c` to `d` cross.
fn cross(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let parted = |a: Vec2, b: Vec2, c: Vec2, d: Vec2| (b - a).perp_dot(c - a) * (b - a).perp_dot(d - a) < 0.0;
    parted(a, b, c, d) && parted(c, d, a, b)
}

/// The pieces of a mesh in an area: points and the middles of faces that are in it, and edges that reach into it. `open`
/// says whether a place on the mesh can be seen.
pub fn pieces_in(mesh: &Mesh, kind: Element, sight: Sight, area: Area, open: &(dyn Fn(Vec3) -> bool + Sync)) -> BTreeSet<u32> {
    let holds = |p: Vec3| sight.place(p).is_some_and(|at| area.holds(at)) && open(p);
    let taken = |piece: u32| match kind {
        Element::Point => holds(mesh.point(piece)),
        Element::Face => holds(mesh.face_centre(piece)),
        Element::Edge => {
            let (a, b) = mesh.edges()[piece as usize];
            let (a, b) = (mesh.point(a), mesh.point(b));
            let reaches = sight.place(a).zip(sight.place(b)).is_some_and(|(a, b)| area.touches(a, b));
            reaches && open((a + b) / 2.0)
        }
    };
    let count = crate::gfx::gfx3d::mesh::choice::count(kind, mesh);
    let found: Vec<u32> = (0..count).into_par_iter().filter(|p| !mesh.is_hidden(kind, *p) && taken(*p)).collect();
    found.into_iter().collect()
}

/// The objects of `among` that an area touches: any edge of their mesh, or their origin when they have none.
/// `body`: the mesh of an object as it is seen.
pub fn objects_in<'a>(state: &State, among: &[Id], body: &(dyn Fn(Id) -> Option<&'a Body> + Sync), eye: Eye, area: Area) -> Vec<Id> {
    let touched = |id: Id| {
        let sight = Sight::new(eye, state.doc.world(id));
        let Some(body) = body(id).filter(|b| !b.mesh.points().is_empty()) else {
            return sight.place(Vec3::ZERO).is_some_and(|at| area.holds(at));
        };
        let places: Vec<Option<Vec2>> = body.mesh.points().iter().map(|p| sight.place(*p)).collect();
        let at = |p: u32| places[p as usize];
        places.iter().flatten().any(|p| area.holds(*p))
            || body.mesh.edges().iter().any(|&(a, b)| at(a).zip(at(b)).is_some_and(|(a, b)| area.touches(a, b)))
    };
    among.par_iter().copied().filter(|id| touched(*id)).collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/screen/aim/tests.rs"]
mod tests;
