//! The UV map of a mesh: a place on the sheet for each corner, in shares of its side, with V up. Corners of one point
//! at one place belong together; faces that share both ends of an edge there make an island.
//!
//! The tools change a plain list of places, one for each corner, and leave the mesh alone.
use super::{Mesh, layers::UV};
use crate::gfx::gfx3d::flatten::Sets;
use glam::Vec2;
use std::collections::{BTreeSet, HashMap};

pub mod arrange;
pub mod measure;
pub mod pack;
pub mod project;
pub mod unwrap;

/// Places nearer to each other than this are one.
const SAME: f32 = 1e-5;

/// Which corners belong together.
pub struct Spots {
    /// The spot of each corner.
    pub of: Vec<u32>,
    pub corners: Vec<Vec<u32>>,
}

/// Numbers groups in the order that their first members come.
fn numbered(sets: &mut Sets, members: impl Iterator<Item = u32>) -> Vec<Vec<u32>> {
    let mut number: HashMap<usize, usize> = HashMap::new();
    let mut out: Vec<Vec<u32>> = vec![];
    for i in members {
        let k = *number.entry(sets.root(i as usize)).or_insert_with(|| {
            out.push(vec![]);
            out.len() - 1
        });
        out[k].push(i);
    }
    out
}

impl Mesh {
    /// The places of a UV map; all at the origin when the mesh has none of that name.
    pub fn uv_places(&self, name: &str) -> Vec<Vec2> {
        match self.layer(UV, name) {
            Some(all) => all.iter().copied().map(Vec2::from).collect(),
            None => vec![Vec2::ZERO; self.corner_count()],
        }
    }
    pub fn set_uv_places(&mut self, name: &str, places: &[Vec2]) {
        for (uv, place) in self.layer_mut(UV, name).iter_mut().zip(places) {
            *uv = place.to_array();
        }
    }
    /// The corners of some faces.
    pub fn corners_of(&self, faces: &BTreeSet<u32>) -> BTreeSet<u32> {
        faces.iter().flat_map(|f| self.corners(*f)).map(|c| c as u32).collect()
    }
    /// The corner after one on the way round its face.
    pub fn next_corner(&self, corner: u32) -> u32 {
        let around = self.corners(self.topology().corner_face[corner as usize]);
        if corner as usize + 1 == around.end { around.start as u32 } else { corner + 1 }
    }
    /// For an edge with a face on each side: the corners of the two faces that meet at each end.
    fn facing_corners(&self, edge: u32) -> Option<[[u32; 2]; 2]> {
        let &[one, two] = self.topology().edge_corners.row(edge) else { return None };
        let (one, two) = ([one, self.next_corner(one)], [two, self.next_corner(two)]);
        let turned = self.corner_point(one[0]) != self.corner_point(two[0]);
        let two = if turned { [two[1], two[0]] } else { two };
        Some([[one[0], two[0]], [one[1], two[1]]])
    }
    /// The faces of each island, in rising order.
    pub fn uv_islands(&self, places: &[Vec2]) -> Vec<Vec<u32>> {
        let mut joined = Sets::new(self.face_count());
        let near = |[a, b]: [u32; 2]| places[a as usize].abs_diff_eq(places[b as usize], SAME);
        for edge in 0..self.edges().len() as u32 {
            if let Some(ends) = self.facing_corners(edge).filter(|ends| ends.iter().all(|pair| near(*pair))) {
                let [a, b] = ends[0].map(|c| self.topology().corner_face[c as usize] as usize);
                joined.join(a, b);
            }
        }
        numbered(&mut joined, 0..self.face_count() as u32)
    }
    pub fn uv_spots(&self, places: &[Vec2]) -> Spots {
        let mut joined = Sets::new(places.len());
        for point in 0..self.points().len() as u32 {
            let around = self.topology().point_corners.row(point);
            for (i, a) in around.iter().enumerate() {
                for b in &around[i + 1..] {
                    if places[*a as usize].abs_diff_eq(places[*b as usize], SAME) {
                        joined.join(*a as usize, *b as usize);
                    }
                }
            }
        }
        let corners = numbered(&mut joined, 0..places.len() as u32);
        let mut of = vec![0; places.len()];
        for (spot, corners) in (0u32..).zip(&corners) {
            corners.iter().for_each(|c| of[*c as usize] = spot);
        }
        Spots { of, corners }
    }
}
impl Spots {
    /// These corners with all that lie at their places.
    pub fn grown(&self, corners: &BTreeSet<u32>) -> BTreeSet<u32> {
        let spots: BTreeSet<u32> = corners.iter().map(|c| self.of[*c as usize]).collect();
        spots.iter().flat_map(|s| &self.corners[*s as usize]).copied().collect()
    }
}

/// The box around some places.
pub fn bounds(places: impl IntoIterator<Item = Vec2>) -> Option<(Vec2, Vec2)> {
    places.into_iter().map(|p| (p, p)).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/gfx3d/mesh/uv/tests.rs"]
mod tests;
