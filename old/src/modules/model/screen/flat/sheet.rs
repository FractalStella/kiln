//! A UV map as the flat view shows it, and what lies at a place of it. Places are UVs: 0 to 1, and up.
use crate::gfx::gfx3d::mesh::{
    Mesh,
    choice::Element,
    uv::{Spots, measure::Report},
};
use glam::Vec2;
use std::collections::BTreeSet;

/// By what the flat view selects.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum By {
    Piece(Element),
    Island,
}

/// What a click or a box takes: the pieces of the mesh, and their corners in the map.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Found {
    pub pieces: BTreeSet<u32>,
    pub corners: BTreeSet<u32>,
}

pub struct Sheet {
    pub places: Vec<Vec2>,
    pub spots: Spots,
    pub islands: Vec<Vec<u32>>,
    pub report: Report,
    pub stretch: Vec<f32>,
    /// The faces on view.
    pub faces: Vec<u32>,
    /// Their triangles, as corners, and the face of each.
    pub triangles: Vec<([u32; 3], u32)>,
}
impl Sheet {
    pub fn new(mesh: &Mesh, map: &str) -> Sheet {
        let places = mesh.uv_places(map);
        let faces: Vec<u32> = (0..mesh.face_count() as u32).filter(|f| !mesh.is_hidden(Element::Face, *f)).collect();
        let triangles = faces.iter().flat_map(|f| mesh.cut_face(*f).into_iter().map(|t| (t, *f))).collect();
        Sheet {
            spots: mesh.uv_spots(&places),
            islands: mesh.uv_islands(&places),
            report: mesh.uv_report(&places),
            stretch: mesh.uv_stretch(&places),
            places,
            faces,
            triangles,
        }
    }
    /// The average stretch and the worst, over the faces on view.
    pub fn stretched(&self) -> (f32, f32) {
        let all = || self.faces.iter().map(|f| self.stretch[*f as usize]);
        (all().sum::<f32>() / self.faces.len().max(1) as f32, all().fold(0.0, f32::max))
    }
    fn at(&self, corner: u32) -> Vec2 {
        self.places[corner as usize]
    }
    /// The corners of the faces on view.
    pub fn corners<'a>(&'a self, mesh: &'a Mesh) -> impl Iterator<Item = u32> + 'a {
        self.faces.iter().flat_map(|f| mesh.corners(*f)).map(|c| c as u32)
    }
    fn face_at(&self, p: Vec2) -> Option<u32> {
        let is_in = |t: &[u32; 3]| {
            let [a, b, c] = t.map(|c| self.at(c));
            let sides = [(a, b), (b, c), (c, a)].map(|(a, b)| (b - a).perp_dot(p - a));
            sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0)
        };
        // The one drawn last lies on top.
        self.triangles.iter().rev().find(|(t, _)| is_in(t)).map(|(_, face)| *face)
    }
    fn faces_found(&self, mesh: &Mesh, faces: impl IntoIterator<Item = u32>) -> Found {
        let pieces: BTreeSet<u32> = faces.into_iter().filter(|f| !mesh.is_hidden(Element::Face, *f)).collect();
        Found { corners: mesh.corners_of(&pieces), pieces }
    }
    fn found(&self, by: Element, mesh: &Mesh, corner: u32) -> Found {
        match by {
            Element::Point => {
                Found { pieces: BTreeSet::from([mesh.corner_point(corner)]), corners: self.spots.grown(&BTreeSet::from([corner])) }
            }
            Element::Edge => Found {
                pieces: BTreeSet::from([mesh.corner_edge(corner)]),
                corners: self.spots.grown(&BTreeSet::from([corner, mesh.next_corner(corner)])),
            },
            Element::Face => self.faces_found(mesh, [mesh.topology().corner_face[corner as usize]]),
        }
    }
    /// What lies nearest to a place, no further than `reach`.
    pub fn pick(&self, mesh: &Mesh, by: By, p: Vec2, reach: f32) -> Option<Found> {
        let nearest = |far: &dyn Fn(u32) -> f32| {
            let all = self.corners(mesh).map(|c| (far(c), c)).filter(|(d, _)| *d <= reach);
            all.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, c)| c)
        };
        match by {
            By::Island => {
                let face = self.face_at(p)?;
                let island = self.islands.iter().find(|i| i.contains(&face))?;
                Some(self.faces_found(mesh, island.iter().copied()))
            }
            By::Piece(Element::Face) => Some(self.faces_found(mesh, [self.face_at(p)?])),
            By::Piece(Element::Point) => nearest(&|c| self.at(c).distance(p)).map(|c| self.found(Element::Point, mesh, c)),
            By::Piece(Element::Edge) => {
                let far = |c: u32| {
                    let (a, b) = (self.at(c), self.at(mesh.next_corner(c)));
                    let share = (p - a).dot(b - a) / (b - a).length_squared().max(1e-12);
                    a.lerp(b, share.clamp(0.0, 1.0)).distance(p)
                };
                nearest(&far).map(|c| self.found(Element::Edge, mesh, c))
            }
        }
    }
    /// What a box takes: points in it, edges with both ends in it, and faces and islands with a middle in it.
    pub fn pick_in(&self, mesh: &Mesh, by: By, from: Vec2, to: Vec2) -> Found {
        let (low, high) = (from.min(to), from.max(to));
        let is_in = |p: Vec2| p.cmpge(low).all() && p.cmple(high).all();
        let middle = |f: u32| mesh.corners(f).map(|c| self.places[c]).sum::<Vec2>() / mesh.corners(f).len() as f32;
        let faces = || self.faces.iter().copied().filter(|f| is_in(middle(*f)));
        match by {
            By::Piece(Element::Face) => self.faces_found(mesh, faces()),
            By::Island => {
                let touched: BTreeSet<u32> = faces().collect();
                let islands = self.islands.iter().filter(|i| i.iter().any(|f| touched.contains(f)));
                self.faces_found(mesh, islands.flatten().copied())
            }
            By::Piece(kind) => {
                let is_taken = |c: &u32| is_in(self.at(*c)) && (kind == Element::Point || is_in(self.at(mesh.next_corner(*c))));
                let mut all = Found::default();
                for corner in self.corners(mesh).filter(is_taken) {
                    let found = self.found(kind, mesh, corner);
                    all.pieces.extend(found.pieces);
                    all.corners.extend(found.corners);
                }
                all
            }
        }
    }
    /// The corners of all faces that touch these.
    pub fn more(&self, mesh: &Mesh, corners: &BTreeSet<u32>) -> BTreeSet<u32> {
        let has = |f: &&u32| mesh.corners(**f).any(|c| corners.contains(&(c as u32)));
        self.spots.grown(&self.faces.iter().filter(has).flat_map(|f| mesh.corners(*f)).map(|c| c as u32).collect())
    }
    /// These without the corners at places where a face lies that is not wholly among them.
    pub fn less(&self, mesh: &Mesh, corners: &BTreeSet<u32>) -> BTreeSet<u32> {
        let is_part = |f: &&u32| !mesh.corners(**f).all(|c| corners.contains(&(c as u32)));
        let edge = self.spots.grown(&self.faces.iter().filter(is_part).flat_map(|f| mesh.corners(*f)).map(|c| c as u32).collect());
        corners.difference(&edge).copied().collect()
    }
    /// The whole islands that hold any of the corners.
    pub fn islands_of(&self, mesh: &Mesh, corners: &BTreeSet<u32>) -> Found {
        let has = |f: &u32| mesh.corners(*f).any(|c| corners.contains(&(c as u32)));
        self.faces_found(mesh, self.islands.iter().filter(|i| i.iter().any(has)).flatten().copied())
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/model/screen/flat/sheet/tests.rs"]
mod tests;
