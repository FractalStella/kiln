//! Tools that lift faces, edges and points off the mesh: extrude, inset, split off.
use crate::gfx::gfx3d::mesh::{
    Mesh,
    draft::{Corner, Draft, Made, Origin},
};
use glam::Vec3;
use std::collections::{BTreeSet, HashMap, HashSet};

/// Two sides of an inset that nearly turn back on each other would push their point far away: no further than this many
/// times the inset's width.
const MOST_MITRE: f32 = 8.0;

/// Which faces go together.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Together {
    /// Faces side by side stay joined.
    Region,
    Each,
}

struct Group {
    faces: Vec<u32>,
    /// The corners whose edge runs along the outside of the group: the face, and the place in it.
    rim: Vec<(u32, usize)>,
}

impl Mesh {
    fn groups(&self, chosen: &BTreeSet<u32>, how: Together) -> Vec<Group> {
        let lists: Vec<Vec<u32>> = match how {
            Together::Region => vec![chosen.iter().copied().collect()],
            Together::Each => chosen.iter().map(|f| vec![*f]).collect(),
        };
        let group = |faces: Vec<u32>| {
            let inside: HashSet<u32> = faces.iter().copied().collect();
            let corners = faces.iter().flat_map(|&f| (0..self.face(f).len()).map(move |k| (f, k)));
            // An edge that a face of the group shares with no other face of it.
            let on_rim = |&(f, k): &(u32, usize)| self.edge_faces(self.face_edges(f)[k]).filter(|g| inside.contains(g)).count() == 1;
            Group { rim: corners.filter(on_rim).collect(), faces }
        };
        lists.into_iter().map(group).collect()
    }
    /// Lifts groups of faces off, each as one piece. Points on the rim, and those that something else holds too, get a
    /// copy that goes along with the faces; the old one stays with the rest. Points inside go along as they are. `to`
    /// says where the points of a group go, None for one that stays where it is. With `walls`, the gap is closed.
    fn lift(&self, groups: &[Group], walls: bool, to: impl Fn(&Group) -> HashMap<u32, Vec3>) -> Made {
        let mut draft = Draft::new(self);
        let topology = self.topology();
        for group in groups {
            let to = to(group);
            let inside: HashSet<u32> = group.faces.iter().copied().collect();
            let rim: HashSet<u32> =
                group.rim.iter().flat_map(|&(f, k)| [k, (k + 1) % self.face(f).len()].map(|k| self.face(f)[k])).collect();
            let held = |p: u32| {
                self.point_faces(p).any(|f| !inside.contains(&f))
                    || topology.point_edges.row(p).iter().any(|e| topology.edge_corners.row(*e).is_empty())
            };
            let mut lifted: HashMap<u32, u32> = HashMap::new();
            for &p in group.faces.iter().flat_map(|f| self.face(*f)) {
                if lifted.contains_key(&p) {
                    continue;
                }
                let new = if rim.contains(&p) || held(p) { draft.copy_point(p) } else { p };
                if let Some(at) = to.get(&p) {
                    draft.move_point(new, *at);
                }
                lifted.insert(p, new);
            }
            // The corner of a face for a point that has been lifted: UVs and colours of where it is now.
            let raised = |f: u32, k: usize| {
                let p = self.face(f)[k];
                let from = to.get(&p).map_or(Origin::Same((self.corners(f).start + k) as u32), |at| self.corner_at(f, *at));
                Corner { point: lifted[&p], from }
            };
            for &f in &group.faces {
                draft.set_face(f, (0..self.face(f).len()).map(|k| raised(f, k)).collect());
            }
            for &(f, k) in group.rim.iter().filter(|_| walls) {
                let next = (k + 1) % self.face(f).len();
                let low = |k: usize| Corner { point: self.face(f)[k], from: Origin::Same((self.corners(f).start + k) as u32) };
                draft.add_face(vec![low(k), low(next), raised(f, next), raised(f, k)], Origin::Same(f));
            }
        }
        draft.finish().choose_faces(groups.iter().flat_map(|g| g.faces.iter().copied()))
    }

    /// Lifts faces off and closes the gap with walls. Nothing has moved yet: what is chosen afterwards is what to move.
    pub fn extrude_faces(&self, chosen: &BTreeSet<u32>, how: Together) -> Made {
        self.lift(&self.groups(chosen, how), true, |_| HashMap::new())
    }
    /// Gives faces points of their own, so that they come off the rest.
    pub fn split_faces(&self, chosen: &BTreeSet<u32>) -> Made {
        self.lift(&self.groups(chosen, Together::Region), false, |_| HashMap::new())
    }
    /// Makes faces smaller by a rim of faces around them, `width` wide all along (or bigger, with a negative width), and
    /// lifts them by `depth`.
    pub fn inset_faces(&self, chosen: &BTreeSet<u32>, how: Together, width: f32, depth: f32) -> Made {
        let place = |group: &Group| {
            let mut inward: HashMap<u32, Vec<Vec3>> = HashMap::new();
            for &(f, k) in &group.rim {
                let (a, b) = (self.face(f)[k], self.face(f)[(k + 1) % self.face(f).len()]);
                let side = self.face_normal(f).cross(self.point(b) - self.point(a)).normalize_or_zero();
                for p in [a, b] {
                    inward.entry(p).or_default().push(side);
                }
            }
            let mut up: HashMap<u32, Vec3> = HashMap::new();
            for &f in &group.faces {
                self.face(f).iter().for_each(|p| *up.entry(*p).or_default() += self.face_normal(f));
            }
            up.into_iter()
                .map(|(p, up)| {
                    let sides = inward.get(&p).map_or(&[][..], Vec::as_slice);
                    let sum: Vec3 = sides.iter().sum();
                    // As far as it takes for the point to be `width` away from both sides.
                    let mitre = sum * (sides.len() as f32 / sum.length_squared().max(1.0 / MOST_MITRE));
                    (p, self.point(p) + mitre * width + up.normalize_or_zero() * depth)
                })
                .collect()
        };
        self.lift(&self.groups(chosen, how), true, place)
    }

    /// Puts a face on each of these edges, folded shut: the far edges are chosen to be moved.
    pub fn extrude_edges(&self, chosen: &BTreeSet<u32>) -> Made {
        let mut draft = Draft::new(self);
        let mut lifted: HashMap<u32, u32> = HashMap::new();
        let mut far = vec![];
        let topology = self.topology();
        let way = self.in_line(&chosen.iter().copied().filter(|e| topology.edge_corners.row(*e).is_empty()).collect());
        for &e in chosen {
            let (mut a, mut b) = self.edges()[e as usize];
            if way.get(&e) == Some(&b) {
                (a, b) = (b, a);
            }
            let corner = self.topology().edge_corners.row(e).first().copied();
            // The new face runs along the edge the other way than its neighbour, so that both look to the same side.
            if corner.is_some_and(|c| self.corner_point(c) == a) {
                (a, b) = (b, a);
            }
            let face = corner.map(|c| self.topology().corner_face[c as usize]);
            let [new_a, new_b] = [a, b].map(|p| *lifted.entry(p).or_insert_with(|| draft.copy_point(p)));
            let from = |p: u32| match face {
                Some(f) => self.corners(f).find(|c| self.corner_point(*c as u32) == p).map_or(Origin::New, |c| Origin::Same(c as u32)),
                None => Origin::New,
            };
            let corners = [(a, a), (b, b), (new_b, b), (new_a, a)].map(|(point, old)| Corner { point, from: from(old) });
            draft.add_face(corners.to_vec(), face.map_or(Origin::New, Origin::Same));
            far.push((new_a, new_b));
        }
        draft.finish().choose_edges(far)
    }
    /// Draws an edge out of each of these points. The far points are chosen to be moved.
    pub fn extrude_points(&self, chosen: &BTreeSet<u32>) -> Made {
        let mut draft = Draft::new(self);
        let mut far = vec![];
        for &p in chosen {
            let new = draft.copy_point(p);
            draft.add_edge(p, new);
            far.push(new);
        }
        draft.finish().choose_points(far)
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/gfx/gfx3d/mesh/edit/lift/tests.rs"]
mod tests;
