//! The shortest way over a mesh from one piece to another of the same kind.
use super::{Mesh, choice::Element};
use crate::gfx::gfx3d::transform::Reach;
use glam::Vec3;
use std::collections::{BinaryHeap, HashMap};

impl Mesh {
    fn middle_of(&self, kind: Element, piece: u32) -> Vec3 {
        match kind {
            Element::Point => self.point(piece),
            Element::Edge => {
                let (a, b) = self.edges()[piece as usize];
                (self.point(a) + self.point(b)) / 2.0
            }
            Element::Face => self.face_centre(piece),
        }
    }
    /// The pieces next to one: points along edges, edges that share a point, faces across an edge.
    fn beside(&self, kind: Element, piece: u32) -> Vec<u32> {
        let all: Vec<u32> = match kind {
            Element::Point => self.neighbours(piece).collect(),
            Element::Edge => {
                let (a, b) = self.edges()[piece as usize];
                [a, b].iter().flat_map(|p| self.topology().point_edges.row(*p)).copied().collect()
            }
            Element::Face => self.face_edges(piece).iter().flat_map(|e| self.edge_faces(*e)).collect(),
        };
        all.into_iter().filter(|p| *p != piece && !self.is_hidden(kind, *p)).collect()
    }
    /// The shortest way between two pieces, both included, without going over hidden ones. None when they do not hang
    /// together.
    pub fn shortest_path(&self, kind: Element, from: u32, to: u32) -> Option<Vec<u32>> {
        // How far each piece is, and the one before it on the way there.
        let mut best = HashMap::from([(from, (0.0f32, from))]);
        let mut queue = BinaryHeap::from([Reach(0.0, from)]);
        while let Some(Reach(far, at)) = queue.pop() {
            if at == to {
                let back = |p: &u32| Some(best[p].1).filter(|before| before != p);
                return Some(std::iter::successors(Some(to), back).collect());
            }
            if far > best[&at].0 {
                continue;
            }
            for next in self.beside(kind, at) {
                let further = far + self.middle_of(kind, at).distance(self.middle_of(kind, next));
                if best.get(&next).is_none_or(|(known, _)| further < *known) {
                    best.insert(next, (further, at));
                    queue.push(Reach(further, next));
                }
            }
        }
        None
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/gfx3d/mesh/path/tests.rs"]
mod tests;
