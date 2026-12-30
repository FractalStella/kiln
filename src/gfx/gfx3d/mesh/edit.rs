//! Tools on a mesh, made from drafts.
use super::{
    Mesh,
    draft::{Corner, Draft, Finished, Origin},
};
use std::collections::{HashMap, HashSet};

/// What Delete takes away, as Blender's menu names it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Delete {
    /// Points, with the edges and faces on them. The other edges of those faces stay.
    Points,
    /// Edges, with the faces on them, and points left alone. The other edges of those faces stay.
    Edges,
    /// Faces, with edges and points left alone.
    Faces,
    /// Faces; their edges and points stay.
    OnlyFaces,
}

impl Mesh {
    /// Takes away these points, edges or faces.
    pub fn delete(&self, what: Delete, chosen: &[u32]) -> Finished {
        let mut draft = Draft::new(self);
        // Takes the face away but keeps its edges.
        let open = |draft: &mut Draft, f: u32| {
            draft.remove_face(f);
            for e in self.face_edges(f) {
                let (a, b) = self.edges()[*e as usize];
                draft.add_edge(a, b);
            }
        };
        match what {
            Delete::Points => {
                for &p in chosen {
                    self.point_faces(p).for_each(|f| open(&mut draft, f));
                    draft.remove_point(p);
                }
            }
            Delete::Edges => {
                chosen.iter().flat_map(|e| self.edge_faces(*e)).for_each(|f| open(&mut draft, f));
                for &e in chosen {
                    let (a, b) = self.edges()[e as usize];
                    draft.remove_loose_edge(a, b);
                }
            }
            Delete::Faces => chosen.iter().for_each(|f| draft.remove_face(*f)),
            Delete::OnlyFaces => chosen.iter().for_each(|f| open(&mut draft, *f)),
        }
        draft.finish()
    }

    /// Lifts these faces off as one piece and closes the gap with walls. Nothing has moved yet: the faces keep their
    /// numbers in `Finished::faces`, and their points are what to move.
    pub fn extrude_faces(&self, chosen: &[u32]) -> Finished {
        let mut draft = Draft::new(self);
        let chosen: HashSet<u32> = chosen.iter().copied().collect();
        let mut ordered: Vec<u32> = chosen.iter().copied().collect();
        ordered.sort_unstable();
        // A wall stands on every edge that a chosen face shares with no other chosen one.
        let rim: Vec<(u32, usize)> = ordered
            .iter()
            .flat_map(|&f| (0..self.face(f).len()).map(move |k| (f, k)))
            .filter(|&(f, k)| self.edge_faces(self.face_edges(f)[k]).filter(|g| chosen.contains(g)).count() == 1)
            .collect();
        // Points on the rim get a copy that stays with the rest. Points inside go along as they are.
        let mut lifted: HashMap<u32, u32> = HashMap::new();
        for &(f, k) in &rim {
            let face = self.face(f);
            for p in [face[k], face[(k + 1) % face.len()]] {
                lifted.entry(p).or_insert_with(|| draft.copy_point(p));
            }
        }
        for &f in &ordered {
            let mut corners = draft.face(f);
            for c in &mut corners {
                c.point = lifted.get(&c.point).copied().unwrap_or(c.point);
            }
            draft.set_face(f, corners);
        }
        for (f, k) in rim {
            let face = self.face(f);
            let next = (k + 1) % face.len();
            let first = self.corners(f).start as u32;
            let (here, there) = (Origin::Same(first + k as u32), Origin::Same(first + next as u32));
            let wall = [(face[k], &here), (face[next], &there), (lifted[&face[next]], &there), (lifted[&face[k]], &here)];
            draft.add_face(wall.map(|(point, from)| Corner { point, from: from.clone() }).to_vec(), Origin::Same(f));
        }
        draft.finish()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/gfx3d/mesh/edit/tests.rs"]
mod tests;
