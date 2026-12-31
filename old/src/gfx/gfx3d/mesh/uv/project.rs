//! Puts the map on by shining it through the mesh, or by walking from face to face.
use super::{Mesh, bounds};
use glam::{Vec2, Vec3};
use std::collections::{BTreeSet, VecDeque};
use std::f32::consts::{PI, TAU};

/// What the sheet is wrapped around, along the mesh's own Y.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Around {
    Box,
    Cylinder,
    Sphere,
}

impl Mesh {
    pub fn project(&self, places: &mut [Vec2], faces: &BTreeSet<u32>, around: Around) {
        let corners = || faces.iter().flat_map(|f| self.corners(*f));
        let at = |c: usize| self.point(self.corner_point(c as u32));
        let Some(low) = corners().map(at).reduce(Vec3::min) else { return };
        let high = corners().map(at).reduce(Vec3::max).unwrap_or(low);
        let size = (high - low).max(Vec3::splat(1e-6));
        let middle = (low + high) / 2.0;
        for face in faces {
            let normal = self.face_normal(*face);
            for c in self.corners(*face) {
                let (p, from) = (at(c), at(c) - middle);
                let turn = from.x.atan2(from.z) / TAU + 0.5;
                places[c] = match around {
                    Around::Box => on_side((p - low) / size.max_element(), normal),
                    Around::Cylinder => Vec2::new(turn, (p.y - low.y) / size.y),
                    Around::Sphere => Vec2::new(turn, 1.0 - from.normalize_or(Vec3::Y).y.clamp(-1.0, 1.0).acos() / PI),
                };
            }
            if around != Around::Box {
                self.close_ring(places, *face, |c| at(c) - middle);
            }
        }
    }
    /// A face where the sheet ends goes on past its edge, and a corner on the axis lies between its neighbours.
    fn close_ring(&self, places: &mut [Vec2], face: u32, from: impl Fn(usize) -> Vec3) {
        let on_axis = |c: usize| from(c).x.hypot(from(c).z) < 1e-5;
        let Some(first) = self.corners(face).find(|c| !on_axis(*c)).map(|c| places[c].x) else { return };
        for c in self.corners(face) {
            places[c].x += (first - places[c].x).round();
        }
        let beside: Vec<f32> = self.corners(face).filter(|c| !on_axis(*c)).map(|c| places[c].x).collect();
        for c in self.corners(face).filter(|c| on_axis(*c)) {
            places[c].x = beside.iter().sum::<f32>() / beside.len() as f32;
        }
    }
    /// As something sees the faces: `seen` answers where a point is, in any measure. They fill the sheet.
    pub fn project_from(&self, places: &mut [Vec2], faces: &BTreeSet<u32>, seen: impl Fn(Vec3) -> Vec2) {
        let corners = self.corners_of(faces);
        corners.iter().for_each(|c| places[*c as usize] = seen(self.point(self.corner_point(*c))));
        let Some((low, high)) = bounds(corners.iter().map(|c| places[*c as usize])) else { return };
        let size = (high - low).max_element().max(1e-6);
        let edge = (Vec2::splat(size) - (high - low)) / 2.0;
        corners.iter().for_each(|c| places[*c as usize] = (places[*c as usize] - low + edge) / size);
    }
    /// Lays four-sided faces in even rows, going on from one that is laid already. Answers how many there are.
    pub fn follow_quads(&self, places: &mut [Vec2], faces: &BTreeSet<u32>, first: u32) -> usize {
        let mut left: BTreeSet<u32> = faces.iter().copied().filter(|f| *f != first && self.face(*f).len() == 4).collect();
        let mut next = VecDeque::from([first]);
        let mut done = 0;
        while let Some(face) = next.pop_front() {
            done += 1;
            let around: Vec<usize> = self.corners(face).collect();
            for k in 0..4 {
                let Some(ends) = self.facing_corners(self.corner_edge(around[k] as u32)) else { continue };
                let here = usize::from(ends[0][0] != around[k] as u32 && ends[1][0] != around[k] as u32);
                let Some(other) = Some(self.topology().corner_face[ends[0][1 - here] as usize]).filter(|f| left.remove(f)) else {
                    continue;
                };
                // From each end of the shared edge: the corner away from it in this face, and in the other.
                let away = |face: u32, corner: u32, edge_mate: u32| {
                    let c = self.corners(face);
                    let k = corner as usize - c.start;
                    let [a, b] = [(k + 1) % 4, (k + 3) % 4].map(|k| (c.start + k) as u32);
                    if a == edge_mate { b } else { a }
                };
                let at = |c: u32| self.point(self.corner_point(c));
                let ways: Vec<[u32; 4]> = (0..2)
                    .map(|e| {
                        let (mine, its) = (ends[e][here], ends[e][1 - here]);
                        [mine, away(face, mine, ends[1 - e][here]), its, away(other, its, ends[1 - e][1 - here])]
                    })
                    .collect();
                let length = |i: usize, j: usize| ways.iter().map(|w| at(w[i]).distance(at(w[j]))).sum::<f32>();
                let share = length(2, 3) / length(0, 1).max(1e-6);
                for [mine, back, its, on] in ways {
                    let from = places[mine as usize];
                    places[its as usize] = from;
                    places[on as usize] = from + (from - places[back as usize]) * share;
                }
                next.push_back(other);
            }
        }
        done
    }
}

/// A place on one of the six sides of a box around the mesh, with nothing mirrored.
fn on_side(p: Vec3, normal: Vec3) -> Vec2 {
    let a = normal.abs();
    let turned = |x: f32, is_front: bool| if is_front { x } else { 1.0 - x };
    match () {
        _ if a.y >= a.x && a.y >= a.z => Vec2::new(p.x, turned(p.z, normal.y < 0.0)),
        _ if a.x >= a.z => Vec2::new(turned(p.z, normal.x < 0.0), p.y),
        _ => Vec2::new(turned(p.x, normal.z > 0.0), p.y),
    }
}
