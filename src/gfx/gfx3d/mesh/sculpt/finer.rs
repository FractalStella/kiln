//! Detail that grows under the brush: long edges are split where it touches the clay.
use super::{Clay, brush::Stroke};
use crate::gfx::gfx3d::mesh::{Mesh, choice::Element, draft::Draft, levels::MOST_FACES};
use glam::Vec3;
use rayon::prelude::*;
use std::collections::BTreeSet;

/// An edge is split when it is this much longer than wanted; its halves are then not much too short.
const TOO_LONG: f32 = 1.33;
/// More than a very coarse mesh needs. A round halves only edges that share no face, so an edge takes a few of them.
const ROUNDS: usize = 64;

impl Clay {
    /// Splits the edges within `reach` of these places that are longer than `length`. Points keep their numbers, new ones
    /// come after them, and the stroke that goes on takes them in. True when it split any.
    pub fn refine(&mut self, places: &[Vec3], reach: f32, length: f32, stroke: &mut Stroke) -> bool {
        let longest = length.max(f32::MIN_POSITIVE) * TOO_LONG;
        let first = self.mesh.points().len() as u32;
        let (mut finer, mut ends): (Option<Mesh>, _) = (None, vec![]);
        for _ in 0..ROUNDS {
            let mesh = finer.as_ref().unwrap_or(&self.mesh);
            let near = if finer.is_none() { self.faces_near(places, reach) } else { faces_near(mesh, places, reach) };
            let Some((next, split)) = split(mesh, &near, longest) else { break };
            ends.extend(split);
            finer = Some(next);
        }
        let Some(mesh) = finer else { return false };
        *self = Clay::new(mesh);
        stroke.grow(first, &ends, |p| self.mesh.point(p));
        true
    }
    /// The faces whose box touches the ball around one of the places, found quickly.
    fn faces_near(&self, places: &[Vec3], reach: f32) -> BTreeSet<u32> {
        let near = |at: &Vec3| self.tree.touching(*at - reach, *at + reach);
        let found: BTreeSet<u32> = places.iter().flat_map(near).map(|t| self.tris[t as usize][3]).collect();
        // The tree gives some that only lie next to those, and each dab would split them again.
        let touches = touching(&self.mesh, places, reach);
        found.into_iter().filter(touches).collect()
    }
}
fn faces_near(mesh: &Mesh, places: &[Vec3], reach: f32) -> BTreeSet<u32> {
    (0..mesh.face_count() as u32).into_par_iter().filter(touching(mesh, places, reach)).collect()
}
fn touching<'a>(mesh: &'a Mesh, places: &'a [Vec3], reach: f32) -> impl Fn(&u32) -> bool + Sync + Send + 'a {
    move |f: &u32| {
        let corners = || mesh.face(*f).iter().map(|p| mesh.point(*p));
        let (low, high) = corners().fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), p| (a.min(p), b.max(p)));
        let is_near = |at: &Vec3| low.cmple(*at + reach).all() && high.cmpge(*at - reach).all();
        places.iter().any(is_near) && !mesh.is_hidden(Element::Face, *f)
    }
}
/// One round: faces with long edges become triangles, or edges that share no face are halved, the longest first. With the
/// ends of each edge that got a point, in the order of those. None when nothing is too long.
fn split(mesh: &Mesh, faces: &BTreeSet<u32>, longest: f32) -> Option<(Mesh, Vec<(u32, u32)>)> {
    if mesh.face_count() >= MOST_FACES {
        return None;
    }
    let length = |e: u32| {
        let (a, b) = mesh.edges()[e as usize];
        mesh.point(a).distance(mesh.point(b))
    };
    let is_coarse = |f: &u32| mesh.face_edges(*f).iter().any(|e| length(*e) > longest);
    let coarse: BTreeSet<u32> = faces.iter().copied().filter(is_coarse).collect();
    let edges: BTreeSet<u32> = coarse.iter().flat_map(|f| mesh.face_edges(*f)).copied().filter(|e| length(*e) > longest).collect();
    // The faces across them are split too.
    let met: BTreeSet<u32> = edges.iter().flat_map(|e| mesh.edge_faces(*e)).collect();
    let wide: BTreeSet<u32> = met.into_iter().filter(|f| mesh.face(*f).len() > 3).collect();
    if !wide.is_empty() {
        return Some((mesh.triangulate(&wide).done.mesh, vec![]));
    }
    let mut edges: Vec<u32> = edges.into_iter().collect();
    edges.sort_by(|a, b| length(*b).total_cmp(&length(*a)).then(a.cmp(b)));
    let (mut draft, mut done, mut ends) = (Draft::new(mesh), BTreeSet::new(), vec![]);
    for e in &edges {
        let sides: Vec<u32> = mesh.edge_faces(*e).collect();
        if sides.iter().any(|f| done.contains(f)) {
            continue;
        }
        let (a, b) = mesh.edges()[*e as usize];
        let Some(middle) = draft.split_edge(*e, &[0.5]).first().copied() else { continue };
        ends.push((a, b));
        for f in sides {
            if let Some(top) = mesh.face(f).iter().find(|p| **p != a && **p != b) {
                draft.split_face(f, middle, *top);
            }
            done.insert(f);
        }
    }
    (!edges.is_empty()).then(|| (draft.finish().mesh, ends))
}

#[cfg(test)]
#[path = "../../../../../tests/unit/gfx/gfx3d/mesh/sculpt/finer/tests.rs"]
mod tests;
