//! A changed mesh, said in terms of the old one. A tool says which points and faces go, which come, and what the new
//! ones come from; `finish` builds the mesh, and every layer (UVs, colours, weights, seams...) follows by itself.
use super::{
    Edge, Mesh,
    choice::{Choice, Element},
    edge, is_face,
    layers::Domain,
};
use glam::Vec3;
use std::collections::{HashMap, HashSet};

/// Where a piece of the new mesh gets its values from: pieces of the old mesh of the same sort.
#[derive(Clone, Debug, PartialEq)]
pub enum Origin {
    New,
    Same(u32),
    /// Several, each with its share. The shares add up to 1.
    Mix(Vec<(u32, f32)>),
}
impl Origin {
    /// The values of an old piece, for one that is not that piece: an edge between two such points is a new edge.
    pub fn like(piece: u32) -> Origin {
        Origin::Mix(vec![(piece, 1.0)])
    }
    /// `share` of the way from this to the other.
    pub fn toward(&self, other: &Origin, share: f32) -> Origin {
        let mut parts: Vec<(u32, f32)> = vec![];
        for (from, part) in [(self, 1.0 - share), (other, share)] {
            let held = match from {
                Origin::New => vec![],
                Origin::Same(i) => vec![(*i, 1.0)],
                Origin::Mix(parts) => parts.clone(),
            };
            for (i, s) in held {
                match parts.iter_mut().find(|p| p.0 == i) {
                    Some(p) => p.1 += s * part,
                    None => parts.push((i, s * part)),
                }
            }
        }
        // Next to something new there is nothing to mix with: the rest counts whole.
        let whole: f32 = parts.iter().map(|p| p.1).sum();
        parts.retain(|p| p.1 != 0.0);
        match parts.as_slice() {
            [] => Origin::New,
            [(i, _)] => Origin::Same(*i),
            _ => Origin::Mix(parts.into_iter().map(|(i, s)| (i, s / whole)).collect()),
        }
    }
    /// The middle of several. New ones do not count.
    pub fn middle<'a>(of: impl IntoIterator<Item = &'a Origin>) -> Origin {
        let known = of.into_iter().filter(|o| **o != Origin::New);
        known.zip(1u16..).fold(Origin::New, |sum, (o, count)| sum.toward(o, 1.0 / f32::from(count)))
    }
}

/// A corner of a face in a draft: its point, and the old corner its UVs and colours come from.
#[derive(Clone, Debug, PartialEq)]
pub struct Corner {
    pub point: u32,
    pub from: Origin,
}

#[derive(Clone)]
enum Face {
    /// As in the old mesh.
    Kept,
    Gone,
    Made(Vec<Corner>, Origin),
}

/// Points and faces of the old mesh keep their numbers in the draft; new ones are numbered on from there.
pub struct Draft<'a> {
    old: &'a Mesh,
    points: Vec<(Vec3, Origin)>,
    gone: HashSet<u32>,
    /// Points that stay even when nothing is left on them.
    kept: HashSet<u32>,
    faces: Vec<Face>,
    /// Edges that stay without a face.
    loose: HashSet<Edge>,
    edge_from: HashMap<Edge, u32>,
}
/// The changed mesh, and where the draft's points and faces are in it (None: gone).
pub struct Finished {
    pub mesh: Mesh,
    pub points: Vec<Option<u32>>,
    pub faces: Vec<Option<u32>>,
}

impl Finished {
    /// With these faces, edges or points of the draft chosen.
    pub fn choose_faces(self, faces: impl IntoIterator<Item = u32>) -> Made {
        let pieces: Vec<u32> = faces.into_iter().filter_map(|f| self.faces[f as usize]).collect();
        Made { choice: Choice::new(Element::Face, pieces), done: self }
    }
    pub fn choose_edges(self, edges: impl IntoIterator<Item = Edge>) -> Made {
        let place = |e: Edge| self.mesh.edge_between(self.points[e.0 as usize]?, self.points[e.1 as usize]?);
        let pieces: Vec<u32> = edges.into_iter().filter_map(place).collect();
        Made { choice: Choice::new(Element::Edge, pieces), done: self }
    }
    pub fn choose_points(self, points: impl IntoIterator<Item = u32>) -> Made {
        let pieces: Vec<u32> = points.into_iter().filter_map(|p| self.points[p as usize]).collect();
        Made { choice: Choice::new(Element::Point, pieces), done: self }
    }
}
/// What a tool made, and what of it is chosen to go on with.
pub struct Made {
    pub done: Finished,
    pub choice: Choice,
}

impl<'a> Draft<'a> {
    pub fn new(old: &'a Mesh) -> Draft<'a> {
        let t = old.topology();
        let alone = (0u32..).zip(old.edges()).filter(|(i, _)| t.edge_corners.row(*i).is_empty());
        Draft {
            old,
            points: (0u32..).zip(old.points()).map(|(i, p)| (*p, Origin::Same(i))).collect(),
            gone: HashSet::new(),
            kept: HashSet::new(),
            faces: vec![Face::Kept; old.face_count()],
            loose: alone.map(|(_, e)| *e).collect(),
            edge_from: HashMap::new(),
        }
    }
    pub fn point(&self, p: u32) -> Vec3 {
        self.points[p as usize].0
    }
    pub fn move_point(&mut self, p: u32, to: Vec3) {
        self.points[p as usize].0 = to;
    }
    pub fn add_point(&mut self, at: Vec3, from: Origin) -> u32 {
        self.points.push((at, from));
        self.points.len() as u32 - 1
    }
    /// Another point at the same place, with the same weights.
    pub fn copy_point(&mut self, p: u32) -> u32 {
        let (at, from) = self.points[p as usize].clone();
        self.add_point(at, from)
    }
    /// Keeps a point even when it loses its last face and edge.
    pub fn keep_point(&mut self, p: u32) {
        self.kept.insert(p);
    }
    /// Takes away a point with the faces and edges on it.
    pub fn remove_point(&mut self, p: u32) {
        self.gone.insert(p);
    }
    pub fn face(&self, f: u32) -> Vec<Corner> {
        match &self.faces[f as usize] {
            Face::Kept => {
                self.old.corners(f).map(|c| c as u32).map(|c| Corner { point: self.old.corner_point(c), from: Origin::Same(c) }).collect()
            }
            Face::Gone => vec![],
            Face::Made(corners, _) => corners.clone(),
        }
    }
    /// A new face. `from` is the old face its material and shading come from.
    pub fn add_face(&mut self, corners: Vec<Corner>, from: Origin) -> u32 {
        self.faces.push(Face::Made(corners, from));
        self.faces.len() as u32 - 1
    }
    /// Gives a face other corners; it keeps its material and shading.
    pub fn set_face(&mut self, f: u32, corners: Vec<Corner>) {
        let from = match &self.faces[f as usize] {
            Face::Made(_, from) => from.clone(),
            Face::Kept | Face::Gone => Origin::Same(f),
        };
        self.faces[f as usize] = Face::Made(corners, from);
    }
    /// Cuts a face in two between two of its points. The part that begins at `a` keeps the number; returns that of the
    /// other. None when the points are not both corners, or side by side.
    pub fn split_face(&mut self, f: u32, a: u32, b: u32) -> Option<u32> {
        self.split_face_along(f, a, &[], b)
    }
    /// The same by way of these new corners, which lie within the face. Then the points may lie side by side.
    pub fn split_face_along(&mut self, f: u32, a: u32, by: &[Corner], b: u32) -> Option<u32> {
        let mut corners = self.face(f);
        let start = corners.iter().position(|c| c.point == a)?;
        corners.rotate_left(start);
        let end = corners.iter().position(|c| c.point == b)?;
        if end == 0 || by.is_empty() && (end < 2 || corners.len() - end < 2) {
            return None;
        }
        let other = corners[end..].iter().chain(&corners[..1]).chain(by).cloned().collect();
        let from = match &self.faces[f as usize] {
            Face::Made(_, from) => from.clone(),
            Face::Kept | Face::Gone => Origin::Same(f),
        };
        corners.truncate(end + 1);
        corners.extend(by.iter().rev().cloned());
        self.set_face(f, corners);
        Some(self.add_face(other, from))
    }
    /// Takes away a face. Edges and points that had nothing else go with it.
    pub fn remove_face(&mut self, f: u32) {
        self.faces[f as usize] = Face::Gone;
    }
    /// An edge that is there with or without a face.
    pub fn add_edge(&mut self, a: u32, b: u32) {
        self.loose.insert(edge(a, b));
    }
    /// Takes away an edge that has no face.
    pub fn remove_loose_edge(&mut self, a: u32, b: u32) {
        self.loose.remove(&edge(a, b));
    }
    /// The edge between two points gets the seam, crease and such of an edge of the old mesh. Without this an edge
    /// between copies of two points gets those of the edge between the two.
    pub fn edge_like(&mut self, a: u32, b: u32, old: u32) {
        self.edge_from.insert(edge(a, b), old);
    }
    /// Cuts an edge of the old mesh at these places (0 to 1, from its first point, rising) in every face on it. Returns
    /// the new points in the same order. All cuts of one edge go in one call.
    pub fn split_edge(&mut self, old_edge: u32, at: &[f32]) -> Vec<u32> {
        let (a, b) = self.old.edges()[old_edge as usize];
        let ((pa, fa), (pb, fb)) = (self.points[a as usize].clone(), self.points[b as usize].clone());
        let new: Vec<u32> = at.iter().map(|&t| self.add_point(pa.lerp(pb, t), fa.toward(&fb, t))).collect();
        let faces: Vec<u32> = self.old.edge_faces(old_edge).collect();
        for f in faces {
            let mut corners = self.face(f);
            let count = corners.len();
            let Some(k) = (0..count).find(|&k| edge(corners[k].point, corners[(k + 1) % count].point) == (a, b)) else { continue };
            let (here, next) = (corners[k].clone(), corners[(k + 1) % count].clone());
            let forward = here.point == a;
            let along =
                |(&point, &t): (&u32, &f32)| Corner { point, from: here.from.toward(&next.from, if forward { t } else { 1.0 - t }) };
            let mut between: Vec<Corner> = new.iter().zip(at).map(along).collect();
            if !forward {
                between.reverse();
            }
            corners.splice(k + 1..k + 1, between);
            self.set_face(f, corners);
        }
        let chain: Vec<u32> = std::iter::once(a).chain(new.iter().copied()).chain([b]).collect();
        let was_loose = self.loose.remove(&(a, b));
        for pair in chain.windows(2) {
            self.edge_like(pair[0], pair[1], old_edge);
            if was_loose {
                self.add_edge(pair[0], pair[1]);
            }
        }
        new
    }

    /// The changed mesh. A point that lost its last face and edge goes, unless it is to be kept; one that never had any stays.
    pub fn finish(self) -> Finished {
        let old = self.old;
        let count = self.points.len();
        let faces: Vec<Option<(Vec<Corner>, Origin)>> = (0..self.faces.len() as u32)
            .map(|f| {
                let from = match &self.faces[f as usize] {
                    Face::Gone => return None,
                    Face::Kept => Origin::Same(f),
                    Face::Made(_, from) => from.clone(),
                };
                let corners = self.face(f);
                let points: Vec<u32> = corners.iter().map(|c| c.point).collect();
                (is_face(&points, count) && !points.iter().any(|p| self.gone.contains(p))).then_some((corners, from))
            })
            .collect();
        let mut loose: Vec<Edge> =
            self.loose.iter().copied().filter(|e| e.0 != e.1 && !self.gone.contains(&e.0) && !self.gone.contains(&e.1)).collect();
        // The same draft always gives the same mesh.
        loose.sort_unstable();

        let mut used = vec![false; count];
        for p in faces.iter().flatten().flat_map(|f| f.0.iter().map(|c| c.point)).chain(loose.iter().flat_map(|e| [e.0, e.1])) {
            used[p as usize] = true;
        }
        let old_count = old.points().len() as u32;
        let had_an_edge = |p: u32| p < old_count && !old.topology().point_edges.row(p).is_empty();
        let (mut points, mut point_from, mut place) = (vec![], vec![], vec![None; count]);
        for (p, (at, from)) in (0u32..).zip(self.points) {
            if self.gone.contains(&p) || (!used[p as usize] && had_an_edge(p) && !self.kept.contains(&p)) {
                continue;
            }
            place[p as usize] = Some(points.len() as u32);
            points.push(at);
            point_from.push(from);
        }
        let to = |p: u32| place[p as usize].expect("a point in use has a place");

        let (mut start, mut corner_point, mut corner_from) = (vec![0], vec![], vec![]);
        let (mut face_from, mut face_place) = (vec![], vec![]);
        // The edges that say themselves what they are like, in the new numbers.
        let edge_from: HashMap<Edge, u32> =
            self.edge_from.iter().filter_map(|(e, old)| Some((edge(place[e.0 as usize]?, place[e.1 as usize]?), *old))).collect();
        for face in faces {
            let Some((corners, from)) = face else {
                face_place.push(None);
                continue;
            };
            face_place.push(Some(face_from.len() as u32));
            for c in corners {
                corner_point.push(to(c.point));
                corner_from.push(c.from);
            }
            start.push(corner_point.len() as u32);
            face_from.push(from);
        }
        let loose: Vec<Edge> = loose.iter().map(|e| edge(to(e.0), to(e.1))).collect();
        let mut mesh = Mesh::assemble(points, &loose, start, corner_point);
        if !old.layers().is_empty() {
            let source = |p: u32| if let Origin::Same(i) = point_from[p as usize] { Some(i) } else { None };
            let of_edge = |e: &Edge| {
                let found = edge_from.get(e).copied().or_else(|| old.edge_between(source(e.0)?, source(e.1)?));
                found.map_or(Origin::New, Origin::Same)
            };
            let edges: Vec<Origin> = mesh.edges().iter().map(of_edge).collect();
            mesh.layers = old
                .layers()
                .iter()
                .map(|l| {
                    l.follow(match l.role.domain() {
                        Domain::Point => &point_from,
                        Domain::Edge => &edges,
                        Domain::Corner => &corner_from,
                        Domain::Face => &face_from,
                    })
                })
                .collect();
        }
        Finished { mesh, points: place, faces: face_place }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/gfx3d/mesh/draft/tests.rs"]
mod tests;
