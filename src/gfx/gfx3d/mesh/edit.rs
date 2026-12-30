//! Tools on a mesh, made from drafts.
//!
//! - `lift`: extrude, inset and split off.
//! - `bevel`: bevel edges and points.
//! - `cut`: loop cut, subdivide, connect, cut into triangles.
//! - `knife`: cut along a line drawn over the mesh.
//! - `weld`: merge, bridge and fill.
//! - `dissolve`: take edges and points away and leave the surface.
//! - `smooth`: even a surface out.
//! - `turn`: which way faces look.
use super::{
    Mesh,
    draft::{Draft, Finished},
};

pub mod bevel;
pub mod cut;
pub mod dissolve;
pub mod knife;
pub mod lift;
pub mod smooth;
pub mod turn;
pub mod weld;

/// The most cuts that a tool makes at once: more is a slip of the hand that would fill the memory.
pub const MOST_CUTS: u32 = 100;

/// What Delete takes away, as Blender's menu names it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Delete {
    /// Points, with the edges and faces on them. Everything else stays.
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
                    self.neighbours(p).for_each(|n| draft.keep_point(n));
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
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/gfx3d/mesh/edit/tests.rs"]
mod tests;
