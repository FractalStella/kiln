//! Cuts the faces of two solids where they run through each other and keeps the pieces that a Boolean wants. A face is
//! cut only by the faces that touch it, so most of a large mesh costs one question each: inside or outside?
use super::{BoolOp, Mesh};
use crate::gfx::gfx3d::pick::{Bvh, MeshBvh};
use glam::{DVec2, DVec3, Vec3};
use rayon::prelude::*;
use std::ops::Range;

/// How far from a plane or a line still counts as on it, in metres.
const ON: f64 = 1e-5;
/// Looked along to tell inside from outside. Crooked, so that it seldom runs along a face, and three for a vote.
const LOOKS: [Vec3; 3] = [Vec3::new(0.5377, 0.7213, 0.4367), Vec3::new(-0.8123, 0.3371, 0.4760), Vec3::new(0.2711, -0.5297, 0.8037)];

/// A part of a face of the old mesh.
pub struct Piece {
    pub face: u32,
    pub outline: Vec<DVec3>,
}

/// A flat part of a face, without hollows.
struct Flat {
    face: u32,
    outline: Vec<DVec3>,
    normal: DVec3,
}
impl Flat {
    fn new(face: u32, outline: Vec<DVec3>) -> Option<Flat> {
        let next = outline.iter().cycle().skip(1);
        let normal = outline.iter().zip(next).map(|(a, b)| (*a - outline[0]).cross(*b - outline[0])).sum::<DVec3>().try_normalize()?;
        Some(Flat { face, outline, normal })
    }
    fn all(mesh: &Mesh, f: u32) -> Vec<Flat> {
        let at = |p: u32| mesh.point(p).as_dvec3();
        let whole = Flat::new(f, mesh.face(f).iter().map(|p| at(*p)).collect()).filter(Flat::is_plain);
        let cut = || mesh.cut_face(f).into_iter().filter_map(|t| Flat::new(f, t.map(|c| at(mesh.corner_point(c))).to_vec())).collect();
        whole.map_or_else(cut, |w| vec![w])
    }
    fn is_plain(&self) -> bool {
        let count = self.outline.len();
        let at = |i: usize| self.outline[i % count];
        let turns_left = |i: usize| (at(i + 1) - at(i)).cross(at(i + 2) - at(i + 1)).dot(self.normal) >= 0.0;
        (0..count).all(|i| self.height(at(i)).abs() <= ON && turns_left(i))
    }
    fn height(&self, at: DVec3) -> f64 {
        (at - self.outline[0]).dot(self.normal)
    }
    fn bounds(&self) -> (Vec3, Vec3) {
        let (low, high) = self.outline.iter().fold((DVec3::MAX, DVec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
        ((low - ON * 2.0).as_vec3(), (high + ON * 2.0).as_vec3())
    }
    fn lies_on(&self, plane: &Flat) -> bool {
        self.outline.iter().all(|p| plane.height(*p).abs() <= ON)
    }
    /// The lines along which this touches the plane of another.
    fn lines_on(&self, plane: &Flat) -> Vec<[DVec3; 2]> {
        let count = self.outline.len();
        let next = |i: usize| (i + 1) % count;
        if self.lies_on(plane) {
            return (0..count).map(|i| [self.outline[i], self.outline[next(i)]]).collect();
        }
        let heights: Vec<f64> = self.outline.iter().map(|p| plane.height(*p)).map(|h| if h.abs() <= ON { 0.0 } else { h }).collect();
        let mut met: Vec<DVec3> = vec![];
        for i in 0..count {
            let (here, there) = (heights[i], heights[next(i)]);
            if here == 0.0 {
                met.push(self.outline[i]);
            } else if here * there < 0.0 {
                met.push(self.outline[i].lerp(self.outline[next(i)], here / (here - there)));
            }
        }
        // The two that are furthest apart: more than two lie on one line.
        let pairs = (0..met.len()).flat_map(|i| (0..i).map(move |j| (i, j)));
        let far = |&(i, j): &(usize, usize)| met[i].distance_squared(met[j]);
        pairs.max_by(|a, b| far(a).total_cmp(&far(b))).map(|(i, j)| [met[i], met[j]]).into_iter().collect()
    }
}

/// One of the two solids, ready for questions.
struct Solid {
    flats: Vec<Flat>,
    boxes: Bvh,
    surface: MeshBvh,
}
impl Solid {
    fn new(mesh: &Mesh, faces: Range<u32>) -> Solid {
        let flats: Vec<Flat> = faces.into_par_iter().flat_map_iter(|f| Flat::all(mesh, f)).collect();
        let (low, high): (Vec<Vec3>, Vec<Vec3>) = flats.iter().map(Flat::bounds).unzip();
        let fan = |(i, f): (usize, &Flat)| {
            let at = |k: usize| f.outline[k].as_vec3();
            (1..f.outline.len() - 1).map(move |k| ([at(0), at(k), at(k + 1)], i as u32)).collect::<Vec<_>>()
        };
        let (triangles, of) = flats.iter().enumerate().flat_map(fan).unzip();
        Solid { boxes: Bvh::build(&low, &high), surface: MeshBvh::new(triangles, of), flats }
    }
    fn holds(&self, at: DVec3) -> bool {
        let sees_inside =
            |look: &&Vec3| self.surface.raycast(at.as_vec3(), **look, f32::MAX).is_some_and(|hit| hit.normal.dot(**look) > 0.0);
        LOOKS.iter().filter(sees_inside).count() > 1
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Lies {
    Inside,
    Outside,
    /// On the other's surface, which looks the same way or the other way.
    With,
    Against,
}

/// The pieces of a face's flat part, and where each lies seen from the other solid.
fn cut(flat: &Flat, other: &Solid) -> Vec<(Vec<DVec3>, Lies)> {
    let (low, high) = flat.bounds();
    let touching: Vec<&Flat> = other.boxes.touching(low, high).into_iter().map(|i| &other.flats[i as usize]).collect();
    let mut pieces = vec![flat.outline.clone()];
    for [a, b] in touching.iter().flat_map(|t| t.lines_on(flat)) {
        let Some(along) = (b - a).try_normalize() else { continue };
        let side = flat.normal.cross(along);
        pieces = pieces.into_iter().flat_map(|p| split(p, (a, along, side), a.distance(b))).collect();
    }
    let lies = |piece: &[DVec3]| {
        let middle = piece.iter().sum::<DVec3>() / piece.len() as f64;
        let under = touching.iter().find(|t| t.lies_on(flat) && t.covers(middle));
        match under {
            Some(t) if t.normal.dot(flat.normal) > 0.0 => Lies::With,
            Some(_) => Lies::Against,
            None if other.holds(middle) => Lies::Inside,
            None => Lies::Outside,
        }
    };
    pieces.into_iter().map(|p| (lies(&p), p)).map(|(l, p)| (p, l)).collect()
}
impl Flat {
    fn covers(&self, at: DVec3) -> bool {
        let next = self.outline.iter().cycle().skip(1);
        self.outline.iter().zip(next).all(|(a, b)| self.normal.cross(*b - *a).dot(at - *a) >= 0.0)
    }
}
/// A piece in two along a line (a place, its way, and the way to its left), if the line's `long` part runs through it.
fn split(piece: Vec<DVec3>, (start, along, side): (DVec3, DVec3, DVec3), long: f64) -> Vec<Vec<DVec3>> {
    // How far along the line, and how far to the left of it.
    let flat: Vec<DVec2> = piece.iter().map(|p| *p - start).map(|d| DVec2::new(d.dot(along), d.dot(side))).collect();
    if !flat.iter().any(|p| p.y > ON) || !flat.iter().any(|p| p.y < -ON) {
        return vec![piece];
    }
    let (mut left, mut right) = (vec![], vec![]);
    let (mut from, mut to) = (f64::MAX, f64::MIN);
    for i in 0..piece.len() {
        let j = (i + 1) % piece.len();
        let (here, next) = (flat[i], flat[j]);
        if here.y >= -ON {
            left.push(piece[i]);
        }
        if here.y <= ON {
            right.push(piece[i]);
        }
        let mut meet = |x: f64| (from, to) = (from.min(x), to.max(x));
        if here.y.abs() <= ON {
            meet(here.x);
        } else if next.y.abs() > ON && here.y * next.y < 0.0 {
            let share = here.y / (here.y - next.y);
            meet(here.lerp(next, share).x);
            left.push(piece[i].lerp(piece[j], share));
            right.push(piece[i].lerp(piece[j], share));
        }
    }
    if to.min(long) - from.max(0.0) <= ON { vec![piece] } else { vec![left, right] }
}

/// What the result is made of. `closed`: whether the target is a solid; if not, only its own faces are kept.
pub fn pieces(mesh: &Mesh, target: Range<u32>, cutter: Range<u32>, closed: bool, op: BoolOp) -> Vec<Piece> {
    let (target, cutter) = (Solid::new(mesh, target), Solid::new(mesh, cutter));
    // Where both surfaces are one, the target's own faces are taken.
    let own = |l: Lies| match op {
        BoolOp::Subtract => matches!(l, Lies::Outside | Lies::Against),
        BoolOp::Union => matches!(l, Lies::Outside | Lies::With),
        BoolOp::Intersect => matches!(l, Lies::Inside | Lies::With),
    };
    let taken = |l: Lies| l == if op == BoolOp::Union { Lies::Outside } else { Lies::Inside };
    let keep = |solid: &Solid, other: &Solid, wants: &(dyn Fn(Lies) -> bool + Sync), turned: bool| -> Vec<Piece> {
        let of = |flat: &Flat| {
            let face = flat.face;
            let wanted = cut(flat, other).into_iter().filter(|(_, l)| wants(*l));
            wanted
                .map(|(mut outline, _)| {
                    if turned {
                        outline.reverse();
                    }
                    Piece { face, outline }
                })
                .collect::<Vec<_>>()
        };
        solid.flats.par_iter().flat_map_iter(of).collect()
    };
    let mut out = keep(&target, &cutter, &own, false);
    if closed {
        out.extend(keep(&cutter, &target, &taken, op == BoolOp::Subtract));
    }
    out
}
