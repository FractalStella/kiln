//! The knife: cuts faces along a line that is drawn over the mesh as it is seen.
use super::super::{
    Mesh,
    draft::{Corner, Draft, Made, Origin},
};
use crate::{
    gfx::gfx3d::{mesh::choice::Element, pick::Ray},
    util::geom,
};
use glam::{Vec2, Vec3};
use std::collections::{BTreeMap, HashMap};

/// A line that passes a point or an edge this near, in points of the view, goes through it.
const NEAR: f32 = 0.5;
/// Two cuts of an edge nearer to each other than this share of it are one.
const SAME: f32 = 1e-4;

/// How the mesh is seen while the line is drawn.
pub struct Look<'a> {
    /// The place in the view, and as Z how far away it is, or 1 everywhere in a view without perspective. Not above 0
    /// behind the eye.
    pub seen: &'a dyn Fn(Vec3) -> Vec3,
    pub ray: &'a dyn Fn(Vec2) -> Ray,
    /// Whether a face is cut where it is seen at a place: false when something stands before it.
    pub open: &'a dyn Fn(u32, Vec2) -> bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Node {
    Point(u32),
    /// An edge and the share of it.
    Edge(u32, f32),
}
/// Where the line meets a point or an edge, by how far along the line it is.
#[derive(Clone, Copy, Debug)]
struct Meeting {
    along: f32,
    at: Vec2,
    node: Node,
}
/// A piece of the line that goes through one face from side to side.
struct Cut {
    face: u32,
    from: Meeting,
    to: Meeting,
    /// The places within the face where the line turns.
    turns: Vec<Vec2>,
}

/// The nearest place to `p` on the way from `a` to `b`, as a share of it, and how far away that is.
fn nearest(p: Vec2, a: Vec2, b: Vec2) -> (f32, f32) {
    let share = geom::nearest_on_segment(p.to_array(), a.to_array(), b.to_array()).0;
    (share, a.lerp(b, share).distance(p))
}
/// Where two lines cross, as a share of each.
pub fn crossing(a: (Vec2, Vec2), b: (Vec2, Vec2)) -> Option<(f32, f32)> {
    let (way, other, between) = (a.1 - a.0, b.1 - b.0, b.0 - a.0);
    let slant = way.perp_dot(other);
    if slant.abs() <= f32::EPSILON * way.length() * other.length() {
        return None;
    }
    let (here, there) = (between.perp_dot(other) / slant, between.perp_dot(way) / slant);
    ((0.0..=1.0).contains(&here) && (0.0..=1.0).contains(&there)).then_some((here, there))
}
fn is_within(outline: &[Vec2], p: Vec2) -> bool {
    geom::inside_polygon(p.to_array(), outline.iter().map(|c| c.to_array()))
}

impl Mesh {
    /// Cuts the faces that the line passes from side to side. The line ends nowhere within a face: what does not reach the
    /// other side cuts nothing. The new edges are chosen; None when nothing was cut.
    pub fn knife(&self, line: &[Vec2], look: &Look) -> Option<Made> {
        let seen: Vec<Vec3> = self.points().iter().map(|p| (look.seen)(*p)).collect();
        let cuts = self.cuts(line, look, &seen);
        let mut draft = Draft::new(self);

        // Every edge is cut once, at all the places where it is.
        let mut places: BTreeMap<u32, Vec<f32>> = BTreeMap::new();
        for node in cuts.iter().flat_map(|c| [c.from.node, c.to.node]) {
            if let Node::Edge(e, share) = node {
                places.entry(e).or_default().push(share);
            }
        }
        let mut made: HashMap<u32, Vec<(f32, u32)>> = HashMap::new();
        for (e, mut shares) in places {
            shares.sort_by(f32::total_cmp);
            shares.dedup_by(|b, a| *b - *a < SAME);
            let points = draft.split_edge(e, &shares);
            made.insert(e, shares.into_iter().zip(points).collect());
        }
        let point_of = |node: Node| match node {
            Node::Point(p) => p,
            Node::Edge(e, share) => {
                let near = made[&e].iter().min_by(|a, b| (a.0 - share).abs().total_cmp(&(b.0 - share).abs()));
                near.map_or(self.edges()[e as usize].0, |(_, p)| *p)
            }
        };

        let mut pieces: HashMap<u32, Vec<u32>> = HashMap::new();
        let mut edges = vec![];
        for cut in &cuts {
            let (a, b) = (point_of(cut.from.node), point_of(cut.to.node));
            let turns: Option<Vec<(Vec3, Origin)>> = cut.turns.iter().map(|at| self.place_within(cut.face, *at, look)).collect();
            let Some(turns) = turns else { continue };
            let middle = (cut.from.at + *cut.turns.first().unwrap_or(&cut.to.at)) / 2.0;
            let here = pieces.entry(cut.face).or_insert_with(|| vec![cut.face]);
            let holds = |f: &u32| {
                let outline: Vec<Vec2> = draft.face(*f).iter().map(|c| (look.seen)(draft.point(c.point)).truncate()).collect();
                is_within(&outline, middle)
            };
            let Some(piece) = here.iter().copied().find(holds) else { continue };
            let by: Vec<Corner> =
                turns.into_iter().map(|(at, from)| Corner { point: draft.add_point(at, self.of_points(&from)), from }).collect();
            if let Some(new) = draft.split_face_along(piece, a, &by, b) {
                here.push(new);
                let way: Vec<u32> = std::iter::once(a).chain(by.iter().map(|c| c.point)).chain([b]).collect();
                edges.extend(way.windows(2).map(|w| (w[0], w[1])));
            }
        }
        (!edges.is_empty()).then(|| draft.finish().choose_edges(edges))
    }

    /// The place on a face that is seen there, and the corner it would have.
    fn place_within(&self, face: u32, at: Vec2, look: &Look) -> Option<(Vec3, Origin)> {
        let place = crate::gfx::gfx3d::pick::line_plane((look.ray)(at), self.face_centre(face), self.face_normal(face))?;
        Some((place, self.corner_at(face, place)))
    }
    /// The mix of a face's points that goes with a mix of its corners.
    fn of_points(&self, corners: &Origin) -> Origin {
        match corners {
            Origin::New => Origin::New,
            Origin::Same(c) => Origin::like(self.corner_point(*c)),
            Origin::Mix(parts) => Origin::Mix(parts.iter().map(|(c, share)| (self.corner_point(*c), *share)).collect()),
        }
    }

    fn cuts(&self, line: &[Vec2], look: &Look, seen: &[Vec3]) -> Vec<Cut> {
        let mut by_face: BTreeMap<u32, Vec<Meeting>> = BTreeMap::new();
        for (p, place) in (0u32..).zip(seen).filter(|(_, s)| s.z > 0.0) {
            for (k, ends) in (0u16..).zip(line.windows(2)) {
                let (share, away) = nearest(place.truncate(), ends[0], ends[1]);
                if away < NEAR {
                    let meeting = Meeting { along: f32::from(k) + share, at: place.truncate(), node: Node::Point(p) };
                    self.point_faces(p).for_each(|f| by_face.entry(f).or_default().push(meeting));
                }
            }
        }
        for (e, (a, b)) in (0u32..).zip(self.edges()) {
            let (a, b) = (seen[*a as usize], seen[*b as usize]);
            if a.z <= 0.0 || b.z <= 0.0 {
                continue;
            }
            for meeting in meetings(line, a, b, e) {
                self.edge_faces(e).for_each(|f| by_face.entry(f).or_default().push(meeting));
            }
        }
        by_face.retain(|f, _| !self.is_hidden(Element::Face, *f));
        by_face.into_iter().flat_map(|(f, meetings)| self.cuts_of(f, meetings, line, look, seen)).collect()
    }
    /// The pieces of the line between where it meets the outline of a face, as far as they lie within the face.
    fn cuts_of(&self, face: u32, mut meetings: Vec<Meeting>, line: &[Vec2], look: &Look, seen: &[Vec3]) -> Vec<Cut> {
        let outline: Vec<Vec2> = self.face(face).iter().map(|p| seen[*p as usize].truncate()).collect();
        if self.face(face).iter().any(|p| seen[*p as usize].z <= 0.0) {
            return vec![];
        }
        meetings.sort_by(|a, b| a.along.total_cmp(&b.along));
        let side_by_side = |a: Node, b: Node| {
            let on = |e: u32| {
                let (p, q) = self.edges()[e as usize];
                move |n: Node| n == Node::Point(p) || n == Node::Point(q) || matches!(n, Node::Edge(o, _) if o == e)
            };
            self.face_edges(face).iter().any(|e| on(*e)(a) && on(*e)(b))
        };
        let open = |a: Vec2, b: Vec2| {
            let middle = (a + b) / 2.0;
            is_within(&outline, middle) && (look.open)(face, middle)
        };
        let mut cuts = vec![];
        for pair in meetings.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            let turns: Vec<Vec2> = (0u16..)
                .zip(line)
                .filter(|(k, at)| {
                    let along = f32::from(*k);
                    along > from.along && along < to.along && at.distance(from.at) > NEAR && at.distance(to.at) > NEAR
                })
                .map(|(_, at)| *at)
                .collect();
            if from.node == to.node || turns.is_empty() && side_by_side(from.node, to.node) {
                continue;
            }
            let way: Vec<Vec2> = std::iter::once(from.at).chain(turns.iter().copied()).chain([to.at]).collect();
            if way.windows(2).all(|w| open(w[0], w[1])) {
                cuts.push(Cut { face, from, to, turns });
            }
        }
        cuts
    }
}

/// Where the line meets an edge that is seen from `a` to `b`, apart from its two ends.
fn meetings(line: &[Vec2], a: Vec3, b: Vec3, edge: u32) -> Vec<Meeting> {
    let (from, to) = (a.truncate(), b.truncate());
    let meeting = |along: f32, share: f32| {
        let at = from.lerp(to, share);
        // Halfway along an edge as it is seen is nearer to its far end.
        let share = share * a.z / (share * a.z + (1.0 - share) * b.z);
        (at.distance(from) > NEAR && at.distance(to) > NEAR).then_some(Meeting { along, at, node: Node::Edge(edge, share) })
    };
    let (low, high) = (from.min(to) - NEAR, from.max(to) + NEAR);
    let mut out = vec![];
    // The places where the line turns lie on an edge when they were put there; the crossing beside them is the same one.
    let turns: Vec<bool> = line.iter().map(|p| nearest(*p, from, to).1 < NEAR).collect();
    for (k, p) in (0u16..).zip(line).filter(|(k, _)| turns[usize::from(*k)]) {
        out.extend(meeting(f32::from(k), nearest(*p, from, to).0));
    }
    for (k, ends) in (0u16..).zip(line.windows(2)) {
        let away = ends[0].max(ends[1]).cmplt(low).any() || ends[0].min(ends[1]).cmpgt(high).any();
        if away || turns[usize::from(k)] || turns[usize::from(k) + 1] {
            continue;
        }
        if let Some((here, there)) = crossing((ends[0], ends[1]), (from, to)) {
            out.extend(meeting(f32::from(k) + here, there));
        }
    }
    out
}

#[cfg(test)]
#[path = "../../../../../tests/unit/gfx/gfx3d/mesh/edit/knife/tests.rs"]
mod tests;
