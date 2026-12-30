//! Which way faces look.
use crate::gfx::gfx3d::mesh::{
    Mesh,
    draft::{Draft, Finished},
};
use std::collections::{BTreeSet, HashMap};

impl Mesh {
    /// Turns faces around.
    pub fn flip(&self, chosen: &BTreeSet<u32>) -> Finished {
        let mut draft = Draft::new(self);
        for &f in chosen {
            let mut corners = draft.face(f);
            corners.reverse();
            draft.set_face(f, corners);
        }
        draft.finish()
    }
    /// Makes faces that hang together look the same way: out.
    pub fn face_out(&self, chosen: &BTreeSet<u32>) -> Finished {
        let mut turned: HashMap<u32, bool> = HashMap::new();
        let mut wrong: BTreeSet<u32> = BTreeSet::new();
        for &start in chosen {
            if turned.contains_key(&start) {
                continue;
            }
            turned.insert(start, false);
            let mut piece = vec![start];
            let mut next = 0;
            while let Some(&f) = piece.get(next) {
                next += 1;
                for c in self.corners(f).map(|c| c as u32) {
                    let around = self.topology().edge_corners.row(self.corner_edge(c));
                    let [a, b] = around else { continue };
                    let other = if *a == c { *b } else { *a };
                    let g = self.topology().corner_face[other as usize];
                    if !chosen.contains(&g) || turned.contains_key(&g) {
                        continue;
                    }
                    // Neighbours that look the same way run along their edge in opposite directions.
                    let same_way = self.corner_point(other) != self.corner_point(c);
                    turned.insert(g, turned[&f] != !same_way);
                    piece.push(g);
                }
            }
            let middle = piece.iter().map(|f| self.face_centre(*f)).sum::<glam::Vec3>() / piece.len() as f32;
            // The volume within, counted from the middle: negative when most of the piece looks in.
            let volume: f32 = piece
                .iter()
                .map(|f| {
                    let out = (self.face_centre(*f) - middle).dot(self.face_area(*f));
                    if turned[f] { -out } else { out }
                })
                .sum();
            wrong.extend(piece.into_iter().filter(|f| turned[f] != (volume < 0.0)));
        }
        self.flip(&wrong)
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/gfx/gfx3d/mesh/edit/turn/tests.rs"]
mod tests;
