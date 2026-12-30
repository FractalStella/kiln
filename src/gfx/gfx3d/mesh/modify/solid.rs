//! Boolean: two solids become one. The cutting leaves slivers that do not meet edge to edge; here they are closed up
//! and joined, so that a flat side is one face again, or a few when it has holes.
use super::{
    BoolOp, Mesh, Trouble,
    holes::without_holes,
    pieces::{Piece, pieces},
};
use crate::gfx::gfx3d::mesh::{
    Edge,
    choice::{Choice, Element},
    draft::{Corner, Draft, Finished, Origin},
    edge,
    edit::weld::without_repeats,
    topology::Topology,
};
use glam::{DVec2, IVec3, Mat4, Vec3};
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// More takes too long to wait for at every change.
pub const MOST_CORNERS: usize = 400_000;
/// Points nearer than this are one, and a point this near an edge is on it. In metres.
const NEAR: f32 = 1e-4;

pub fn boolean(mesh: &Mesh, other: &Mesh, place: Mat4, slots: &[i32], op: BoolOp) -> Result<Mesh, Trouble> {
    // Edges and points without a face are no part of a solid.
    let faces = 0..other.face_count() as u32;
    let is_loose = |p: u32| other.point_faces(p).next().is_none();
    let has_loose =
        (0..other.points().len() as u32).any(is_loose) || (0..other.edges().len() as u32).any(|e| other.edge_faces(e).next().is_none());
    let bare = has_loose.then(|| other.only(&Choice::new(Element::Face, faces)).mesh);
    let other = bare.as_ref().unwrap_or(other);
    let own = |part: usize, slot: i32| if part == 0 { slot } else { slots.get(slot as usize).copied().unwrap_or(slot) };
    let both = Mesh::joined(&[(mesh, Mat4::IDENTITY), (other, place)], own);
    let first = mesh.face_count() as u32;
    let (target, cutter) = (0..first, first..both.face_count() as u32);
    if !is_solid(&both, cutter.clone()) {
        return Err(Trouble::OpenOther);
    }
    let closed = is_solid(&both, target.clone());
    if !closed && op != BoolOp::Subtract {
        return Err(Trouble::Open);
    }
    Ok(tidy(&both, pieces(&both, target, cutter, closed, op)))
}

fn is_solid(mesh: &Mesh, faces: std::ops::Range<u32>) -> bool {
    let t: &Topology = mesh.topology();
    let closed = |f: u32| mesh.face_edges(f).iter().all(|e| t.edge_corners.row(*e).len() == 2);
    let size = |f: u32| {
        let p = |c: u32| mesh.point(mesh.corner_point(c)).as_dvec3();
        mesh.cut_face(f).into_iter().map(|[a, b, c]| p(a).dot(p(b).cross(p(c)))).sum::<f64>()
    };
    faces.clone().all(closed) && faces.map(size).sum::<f64>() > 0.0
}
/// Points sorted into boxes, to find those near a place.
struct Boxes {
    size: f32,
    held: HashMap<IVec3, Vec<u32>>,
}
/// The boxes that touch one, and itself.
const NEIGHBOURS: u32 = 27;
impl Boxes {
    fn cell(&self, at: Vec3) -> IVec3 {
        (at / self.size).floor().as_ivec3()
    }
    fn add(&mut self, p: u32, at: Vec3) {
        self.held.entry(self.cell(at)).or_default().push(p);
    }
    fn around(&self, at: Vec3) -> impl Iterator<Item = u32> + '_ {
        let (low, high) = (self.cell(at - NEAR), self.cell(at + NEAR));
        let cells =
            (low.x..=high.x).flat_map(move |x| (low.y..=high.y).flat_map(move |y| (low.z..=high.z).map(move |z| IVec3::new(x, y, z))));
        cells.filter_map(|c| self.held.get(&c)).flatten().copied()
    }
    /// The points in the boxes along a line, and some more.
    fn beside(&self, a: Vec3, b: Vec3) -> Vec<u32> {
        let steps = (a.distance(b) / self.size).ceil() as u32 * 2 + 1;
        // Along a line that is long beside the others, asking every point is less work.
        if steps.saturating_mul(NEIGHBOURS) as usize > self.held.len() {
            return self.held.values().flatten().copied().collect();
        }
        let mut on_line: Vec<IVec3> = (0..=steps).map(|i| self.cell(a.lerp(b, i as f32 / steps as f32))).collect();
        on_line.dedup();
        let cells: BTreeSet<[i32; 3]> = on_line
            .into_iter()
            .flat_map(|c| {
                (-1..=1).flat_map(move |x| (-1..=1).flat_map(move |y| (-1..=1).map(move |z| (c + IVec3::new(x, y, z)).to_array())))
            })
            .collect();
        cells.iter().filter_map(|c| self.held.get(&IVec3::from_array(*c))).flatten().copied().collect()
    }
}

/// How far along a line a place is, 0 to 1, and how far from it.
fn along(a: Vec3, b: Vec3, at: Vec3) -> (f32, f32) {
    let line = b - a;
    let share = ((at - a).dot(line) / line.length_squared().max(f32::MIN_POSITIVE)).clamp(0.0, 1.0);
    (share, a.lerp(b, share).distance(at))
}

/// A mesh from the pieces, `of` whose faces they are parts.
fn tidy(of: &Mesh, parts: Vec<Piece>) -> Mesh {
    let long: f32 = of.edges().iter().map(|e| of.point(e.0).distance(of.point(e.1))).sum();
    let size = (long / of.edges().len().max(1) as f32).max(NEAR * 4.0);
    let mut boxes = Boxes { size, held: HashMap::new() };
    let mut draft = Draft::new(of);
    let old = of.points().len() as u32;
    // The old points come first, so that a corner that was not cut keeps its point.
    for p in (0..of.corner_count() as u32).map(|c| of.corner_point(c)).collect::<BTreeSet<u32>>() {
        if boxes.around(of.point(p)).all(|q| of.point(q) != of.point(p)) {
            boxes.add(p, of.point(p));
        }
    }
    let mut outlines: Vec<(u32, Vec<u32>)> = vec![];
    for Piece { face, outline } in parts {
        let mut points: Vec<u32> = vec![];
        for at in outline {
            let at = at.as_vec3();
            let far = |p: &u32| draft.point(*p).distance(at);
            let near = boxes.around(at).filter(|p| far(p) <= NEAR).min_by(|a, b| far(a).total_cmp(&far(b)));
            points.push(near.unwrap_or_else(|| {
                let from = match of.corner_at(face, at) {
                    Origin::Same(c) => Origin::like(of.corner_point(c)),
                    Origin::Mix(parts) => Origin::Mix(parts.into_iter().map(|(c, share)| (of.corner_point(c), share)).collect()),
                    Origin::New => Origin::New,
                };
                let p = draft.add_point(at, from);
                boxes.add(p, at);
                p
            }));
        }
        points.dedup();
        if points.first() == points.last() {
            points.pop();
        }
        outlines.push((face, points));
    }
    // Points that no piece uses must not cut an edge.
    let used: BTreeSet<u32> = outlines.iter().flat_map(|o| &o.1).copied().collect();
    boxes.held.values_mut().for_each(|held| held.retain(|p| used.contains(p)));

    (0..of.face_count() as u32).for_each(|f| draft.remove_face(f));
    let mut source: Vec<(u32, u32)> = vec![];
    for (f, points) in closed_up(outlines, &boxes, &|p| draft.point(p)) {
        let on = |p: u32, k: usize| {
            let (a, b) = (of.point(of.face(f)[k]), of.point(of.face(f)[(k + 1) % of.face(f).len()]));
            along(a, b, draft.point(p)).1 <= NEAR
        };
        let sides = 0..of.face(f).len();
        let next = points.iter().cycle().skip(1);
        let like: Vec<(u32, u32, u32)> = points
            .iter()
            .zip(next)
            .filter_map(|(a, b)| Some((*a, *b, of.face_edges(f)[sides.clone().find(|k| on(*a, *k) && on(*b, *k))?])))
            .collect();
        like.into_iter().for_each(|(a, b, e)| draft.edge_like(a, b, e));
        let corners = points.iter().map(|p| Corner { point: *p, from: of.corner_at(f, draft.point(*p)) }).collect();
        source.push((draft.add_face(corners, Origin::Same(f)), f));
    }
    let Finished { mesh, points, faces } = draft.finish();
    let source: BTreeMap<u32, u32> = source.into_iter().filter_map(|(new, f)| Some((faces[new as usize]?, f))).collect();

    let was_there = points[..old as usize].iter().flatten().copied().collect();
    whole_sides(&mesh, &source, was_there)
}

/// The parts of one old face that hang together.
struct Side {
    faces: Vec<u32>,
    /// The corners whose edge is on the outside, by the point they start at. None where the side touches itself.
    rim: Option<BTreeMap<u32, u32>>,
}

/// Joins the parts of each old face again, and takes out the points that the cutting put on a straight line. `source`:
/// the old face of each part. `keep`: the points that were there before.
fn whole_sides(mesh: &Mesh, source: &BTreeMap<u32, u32>, mut keep: BTreeSet<u32>) -> Mesh {
    let is_inner = |e: u32| matches!(mesh.edge_faces(e).collect::<Vec<u32>>()[..], [a, b] if source.get(&a) == source.get(&b));
    let mut sides: Vec<Side> = vec![];
    let mut seen: BTreeSet<u32> = BTreeSet::new();
    for f in 0..mesh.face_count() as u32 {
        if !seen.insert(f) {
            continue;
        }
        let mut faces = vec![f];
        let mut next = 0;
        while let Some(&f) = faces.get(next) {
            next += 1;
            let inner = mesh.face_edges(f).iter().filter(|e| is_inner(**e));
            faces.extend(inner.flat_map(|e| mesh.edge_faces(*e)).filter(|g| seen.insert(*g)).collect::<Vec<u32>>());
        }
        let rim: Vec<(u32, u32)> = faces
            .iter()
            .flat_map(|f| mesh.corners(*f))
            .map(|c| c as u32)
            .filter(|c| !is_inner(mesh.corner_edge(*c)))
            .map(|c| (mesh.corner_point(c), c))
            .collect();
        let count = rim.len();
        let rim: BTreeMap<u32, u32> = rim.into_iter().collect();
        sides.push(Side { rim: (rim.len() == count).then_some(rim), faces });
    }
    for side in sides.iter().filter(|s| s.rim.is_none()) {
        keep.extend(side.faces.iter().flat_map(|f| mesh.face(*f)));
    }
    let outer = |p: u32| mesh.topology().point_edges.row(p).iter().copied().filter(|e| !is_inner(*e)).collect::<Vec<u32>>();
    let mut is_needed: Vec<bool> = (0..mesh.points().len() as u32)
        .map(|p| {
            let [a, b] = outer(p)[..] else { return true };
            let [a, b] = [a, b].map(|e| mesh.point(mesh.other_end(e, p)));
            keep.contains(&p) || along(a, b, mesh.point(p)).1 > NEAR
        })
        .collect();
    // A side that finds no plain outlines stays in parts, and then its neighbours need all its points.
    let mut outlines: Vec<Option<Vec<Vec<u32>>>>;
    loop {
        outlines = sides.iter().map(|s| s.outlines(mesh, |p| is_needed[p as usize])).collect();
        let mut is_settled = true;
        for (side, _) in sides.iter().zip(&outlines).filter(|(_, o)| o.is_none()) {
            for p in side.faces.iter().flat_map(|f| mesh.face(*f)) {
                is_settled &= std::mem::replace(&mut is_needed[*p as usize], true);
            }
        }
        if is_settled {
            break;
        }
    }

    let mut draft = Draft::new(mesh);
    for (side, outlines) in sides.iter().zip(outlines) {
        let (Some(rim), Some(outlines)) = (&side.rim, outlines) else { continue };
        if side.faces.len() == 1 && outlines.len() == 1 && outlines[0].len() == rim.len() {
            continue;
        }
        side.faces.iter().for_each(|f| draft.remove_face(*f));
        for points in outlines {
            for (a, b) in points.iter().zip(points.iter().cycle().skip(1)) {
                // A run of edges that is one now is like the first of them.
                let edge = mesh.corner_edge(rim[a]);
                let mut end = mesh.other_end(edge, *a);
                while !is_needed[end as usize] {
                    end = mesh.other_end(mesh.corner_edge(rim[&end]), end);
                }
                if end == *b {
                    draft.edge_like(*a, *b, edge);
                }
            }
            draft.add_face(points.iter().map(|p| Corner { point: *p, from: Origin::Same(rim[p]) }).collect(), Origin::Same(side.faces[0]));
        }
    }
    draft.finish().mesh
}
impl Side {
    /// What the side looks like without the points that are not needed.
    fn outlines(&self, mesh: &Mesh, is_needed: impl Fn(u32) -> bool) -> Option<Vec<Vec<u32>>> {
        let mut rim = self.rim.clone()?;
        let mut loops: Vec<Vec<u32>> = vec![];
        while let Some((&start, _)) = rim.iter().next() {
            let (mut points, mut at) = (vec![], start);
            while let Some(c) = rim.remove(&at) {
                points.push(at);
                at = mesh.other_end(mesh.corner_edge(c), at);
            }
            if at != start {
                return None;
            }
            points.retain(|p| is_needed(*p));
            loops.push(points);
        }
        if loops.iter().any(|l| l.len() < 3) {
            return None;
        }
        let normal = self.faces.iter().map(|f| mesh.face_area(*f)).sum::<Vec3>().try_normalize()?.as_dvec3();
        let (across, up) = normal.any_orthonormal_pair();
        let flat = |p: u32| DVec2::new(mesh.point(p).as_dvec3().dot(across), mesh.point(p).as_dvec3().dot(up));
        let size = |l: &[u32]| l.iter().zip(l.iter().cycle().skip(1)).map(|(a, b)| flat(*a).perp_dot(flat(*b))).sum::<f64>();
        loops.sort_by(|a, b| size(b).total_cmp(&size(a)));
        if loops.iter().enumerate().any(|(i, l)| (size(l) > 0.0) != (i == 0)) {
            return None;
        }
        without_holes(&loops, flat)
    }
}

/// The outlines with all points that lie on their sides, so that they meet edge to edge.
fn closed_up(outlines: Vec<(u32, Vec<u32>)>, boxes: &Boxes, at: &(impl Fn(u32) -> Vec3 + Sync)) -> Vec<(u32, Vec<u32>)> {
    let fill = |outlines: Vec<(u32, Vec<u32>)>, near: &(dyn Fn(u32, u32) -> Vec<u32> + Sync), reach: f32| -> Vec<(u32, Vec<u32>)> {
        let of = |(f, points): (u32, Vec<u32>)| {
            // A sliver thinner than the reach folds up here and goes.
            let parts = without_repeats(with_points_between(&points, near, at, reach), |p| *p);
            parts.into_iter().filter(|p| p.len() > 2).map(move |p| (f, p))
        };
        outlines.into_par_iter().flat_map_iter(of).collect()
    };
    let mut out = fill(outlines, &|a, b| boxes.beside(at(a), at(b)), NEAR);
    // Where two surfaces almost touch, the faces on both sides of an edge can disagree about a point that is just near
    // enough. The edges that are still open are asked again, a little wider and only about each other's ends.
    for _ in 0..3 {
        let mut count: HashMap<Edge, u32> = HashMap::new();
        for (_, points) in &out {
            points.iter().zip(points.iter().cycle().skip(1)).for_each(|(a, b)| *count.entry(edge(*a, *b)).or_default() += 1);
        }
        count.retain(|_, n| *n != 2);
        if count.is_empty() {
            break;
        }
        let mut ends = Boxes { size: boxes.size, held: HashMap::new() };
        count.keys().flat_map(|e| [e.0, e.1]).collect::<BTreeSet<u32>>().into_iter().for_each(|p| ends.add(p, at(p)));
        let near = |a: u32, b: u32| if count.contains_key(&edge(a, b)) { ends.beside(at(a), at(b)) } else { vec![] };
        out = fill(out, &near, NEAR * 2.0);
    }
    out
}
/// The outline with every point that lies on one of its sides. `near` gives those that might.
fn with_points_between(outline: &[u32], near: &dyn Fn(u32, u32) -> Vec<u32>, at: &impl Fn(u32) -> Vec3, reach: f32) -> Vec<u32> {
    let mut out = vec![];
    for (k, &a) in outline.iter().enumerate() {
        let b = outline[(k + 1) % outline.len()];
        // Faces on both sides of an edge must find the same points, so both look at it from the same end.
        let mut between = vec![];
        points_between(&near(a.min(b), a.max(b)), (a.min(b), a.max(b)), at, reach, &mut between);
        if a > b {
            between.reverse();
        }
        out.push(a);
        out.extend(between);
    }
    out
}
/// The points on a line in their order. The one nearest to the line comes first and the rest is asked again for both
/// halves: a face that has only one half as its side then finds the same.
fn points_between(near: &[u32], (a, b): Edge, at: &impl Fn(u32) -> Vec3, reach: f32, out: &mut Vec<u32>) {
    let on = |p: &u32| {
        let (share, far) = along(at(a), at(b), at(*p));
        (*p != a && *p != b && far <= reach && share > 0.0 && share < 1.0).then_some((far, *p))
    };
    let Some((_, middle)) = near.iter().filter_map(on).min_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1))) else { return };
    let rest: Vec<u32> = near.iter().copied().filter(|p| *p != middle).collect();
    // The halves are looked at from the lower number too.
    for (from, to) in [(a, middle), (middle, b)] {
        let mut part = vec![];
        points_between(&rest, edge(from, to), at, reach, &mut part);
        if from > to {
            part.reverse();
        }
        out.extend(part);
        if to == middle {
            out.push(middle);
        }
    }
}
