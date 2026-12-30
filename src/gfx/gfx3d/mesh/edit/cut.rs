//! Tools that cut faces up and keep the surface as it is.
use crate::gfx::gfx3d::mesh::{
    Edge, Mesh,
    draft::{Corner, Draft, Made, Origin},
    edit::MOST_CUTS,
};
use glam::Vec3;
use std::collections::{BTreeSet, HashMap};

/// How near the slid cuts of a loop may come to the edges beside them, as a part of the space between two cuts.
const CLOSEST: f32 = 0.98;

/// Where a point can slide to: along the edges at both sides of the edges that slide.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Slide {
    pub point: u32,
    pub left: Vec3,
    pub right: Vec3,
}

/// Cuts whichever of these faces has both points.
fn split_one(draft: &mut Draft, pieces: &mut Vec<u32>, a: u32, b: u32) -> bool {
    let made = pieces.iter().find_map(|f| draft.split_face(*f, a, b));
    pieces.extend(made);
    made.is_some()
}

impl Mesh {
    /// The edges that a loop cut through this edge crosses, each from its point on one side of the loop.
    pub fn loop_cut_edges(&self, edge: u32) -> Vec<(u32, u32)> {
        let ring = self.edge_ring(edge);
        let mut start: HashMap<u32, u32> = HashMap::from([(edge, self.edges()[edge as usize].0)]);
        let mut open = vec![edge];
        while let Some(e) = open.pop() {
            for f in self.edge_faces(e).filter(|f| self.face(*f).len() == 4) {
                let edges = self.face_edges(f);
                let Some(k) = edges.iter().position(|o| *o == e) else { continue };
                let across = edges[(k + 2) % 4];
                // In a four-sided face the first point of an edge is on the side of the last point of the one across.
                let points = self.face(f);
                let side = if start[&e] == points[k] { points[(k + 3) % 4] } else { points[(k + 2) % 4] };
                if !start.contains_key(&across) && ring.contains(&across) {
                    start.insert(across, side);
                    open.push(across);
                }
            }
        }
        ring.into_iter().filter_map(|e| Some((e, *start.get(&e)?))).collect()
    }
    /// Cuts a ring of faces along the middle, or into more parts. `slide` moves the cuts, from -1 to 1. The new edges are
    /// chosen, or on an edge without faces the new points.
    pub fn loop_cut(&self, edge: u32, cuts: u32, slide: f32) -> Made {
        let cuts = cuts.clamp(1, MOST_CUTS);
        let ring = self.loop_cut_edges(edge);
        let mut draft = Draft::new(self);
        let part = |k: u32| (k as f32 + slide.clamp(-CLOSEST, CLOSEST)) / (cuts + 1) as f32;
        let mut new: HashMap<u32, Vec<u32>> = HashMap::new();
        for &(e, start) in &ring {
            let forward = self.edges()[e as usize].0 == start;
            let at: Vec<f32> = if forward { (1..=cuts).map(part).collect() } else { (1..=cuts).rev().map(|k| 1.0 - part(k)).collect() };
            let mut points = draft.split_edge(e, &at);
            if !forward {
                points.reverse();
            }
            new.insert(e, points);
        }
        let mut made: Vec<Edge> = vec![];
        for f in self.face_loop(edge) {
            let edges = self.face_edges(f);
            let mut pieces = vec![f];
            for (a, b) in [(edges[0], edges[2]), (edges[1], edges[3])] {
                let (Some(a), Some(b)) = (new.get(&a), new.get(&b)) else { continue };
                for (a, b) in a.iter().zip(b) {
                    if split_one(&mut draft, &mut pieces, *a, *b) {
                        made.push((*a, *b));
                    }
                }
            }
        }
        let done = draft.finish();
        if made.is_empty() { done.choose_points(new.into_values().flatten()) } else { done.choose_edges(made) }
    }

    /// The point that each of these edges starts from, so that edges in line run the same way.
    pub(super) fn in_line(&self, edges: &BTreeSet<u32>) -> HashMap<u32, u32> {
        let mut way: HashMap<u32, u32> = HashMap::new();
        for &first in edges {
            if way.contains_key(&first) {
                continue;
            }
            way.insert(first, self.edges()[first as usize].0);
            let mut open = vec![first];
            while let Some(e) = open.pop() {
                let from = way[&e];
                let to = self.other_end(e, from);
                for (point, starts) in [(from, false), (to, true)] {
                    let next: Vec<u32> =
                        self.topology().point_edges.row(point).iter().copied().filter(|n| *n != e && edges.contains(n)).collect();
                    for n in next.into_iter().filter(|n| !way.contains_key(n)).collect::<Vec<u32>>() {
                        way.insert(n, if starts { point } else { self.other_end(n, point) });
                        open.push(n);
                    }
                }
            }
        }
        way
    }
    /// Where the points of these edges can slide. A point with nothing beside it stays where it is on that side.
    pub fn slides(&self, edges: &BTreeSet<u32>) -> Vec<Slide> {
        // Left stays left along a line.
        let way = self.in_line(edges);
        let mut found: HashMap<u32, [Option<Vec3>; 2]> = HashMap::new();
        for &e in edges {
            let from = way[&e];
            for &c in self.topology().edge_corners.row(e) {
                let around = self.corners(self.topology().corner_face[c as usize]);
                let step = |c: usize, by: usize| around.start + (c - around.start + by) % around.len();
                let (here, next) = (c as usize, step(c as usize, 1));
                // The edges of the face before this one and after it lead away from its two points.
                let ways = [(here, step(here, around.len() - 1), step(here, around.len() - 1)), (next, step(next, 1), next)];
                let side = usize::from(self.corner_point(c) != from);
                for (corner, to, along) in ways {
                    if !edges.contains(&self.corner_edge(along as u32)) {
                        let place = &mut found.entry(self.corner_point(corner as u32)).or_default()[side];
                        place.get_or_insert(self.point(self.corner_point(to as u32)));
                    }
                }
            }
        }
        let mut points: Vec<u32> = edges.iter().map(|e| self.edges()[*e as usize]).flat_map(|e| [e.0, e.1]).collect();
        points.sort_unstable();
        points.dedup();
        let slide = |point: u32| {
            let [left, right] = found.get(&point).copied().unwrap_or_default().map(|p| p.unwrap_or(self.point(point)));
            Slide { point, left, right }
        };
        points.into_iter().map(slide).collect()
    }

    /// Cuts each of these edges `cuts` times, and the faces between them. A face with all edges cut becomes a grid; one
    /// with only some is joined up where that is clear, and else just gets more corners. Everything between the old
    /// points is chosen.
    pub fn subdivide(&self, chosen: &BTreeSet<u32>, cuts: u32) -> Made {
        let cuts = cuts.clamp(1, MOST_CUTS);
        let steps = cuts + 1;
        let mut draft = Draft::new(self);
        let at: Vec<f32> = (1..steps).map(|k| k as f32 / steps as f32).collect();
        let new: HashMap<u32, Vec<u32>> = chosen.iter().map(|e| (*e, draft.split_edge(*e, &at))).collect();
        let faces: BTreeSet<u32> = chosen.iter().flat_map(|e| self.edge_faces(*e)).collect();
        let mut edges: Vec<Edge> = vec![];
        for (e, points) in &new {
            let (a, b) = self.edges()[*e as usize];
            let line: Vec<u32> = [&[a], points.as_slice(), &[b]].concat();
            edges.extend(line.windows(2).map(|w| (w[0], w[1])));
        }
        for f in faces {
            // The new points along each side, in the order of the face.
            let side = |k: usize| {
                let e = self.face_edges(f)[k];
                let mut points = new.get(&e)?.clone();
                if self.edges()[e as usize].0 != self.face(f)[k] {
                    points.reverse();
                }
                Some(points)
            };
            let sides: Vec<Option<Vec<u32>>> = (0..self.face(f).len()).map(side).collect();
            match sides.as_slice() {
                [Some(a), Some(b), Some(c)] => self.triangle_grid(&mut draft, f, [a, b, c], steps, &mut edges),
                [Some(a), Some(b), Some(c), Some(d)] => self.square_grid(&mut draft, f, [a, b, c, d], steps, &mut edges),
                [_, _, _, _] => {
                    let mut pieces = vec![f];
                    for k in 0..4 {
                        let (Some(here), next, None) = (&sides[k], &sides[(k + 1) % 4], &sides[(k + 3) % 4]) else { continue };
                        let across = &sides[(k + 2) % 4];
                        // Two sides that meet are joined around their corner, two across from each other straight.
                        let pairs: Vec<(u32, u32)> = match (next, across) {
                            (Some(next), None) => here.iter().rev().copied().zip(next.iter().copied()).collect(),
                            (None, Some(across)) if k < 2 => here.iter().copied().zip(across.iter().rev().copied()).collect(),
                            _ => continue,
                        };
                        for (a, b) in pairs {
                            if split_one(&mut draft, &mut pieces, a, b) {
                                edges.push((a, b));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        draft.finish().choose_edges(edges)
    }
    /// A place in a face as shares of its corners.
    fn mixed(&self, f: u32, parts: &[f32]) -> (Vec3, Origin, Origin) {
        let used = |piece: fn(&Mesh, u32, usize) -> u32| {
            let parts = parts.iter().enumerate().filter(|(_, p)| **p > 0.0).map(|(k, p)| (piece(self, f, k), *p)).collect();
            Origin::Mix(parts)
        };
        let at = self.face(f).iter().zip(parts).map(|(p, part)| self.point(*p) * *part).sum();
        (at, used(|m, f, k| m.face(f)[k]), used(|m, f, k| (m.corners(f).start + k) as u32))
    }
    fn square_grid(&self, draft: &mut Draft, f: u32, sides: [&[u32]; 4], steps: u32, edges: &mut Vec<Edge>) {
        let face = self.face(f).to_vec();
        let mut grid: HashMap<(u32, u32), Corner> = HashMap::new();
        for y in 0..=steps {
            for x in 0..=steps {
                let (s, t) = (x as f32 / steps as f32, y as f32 / steps as f32);
                let (at, from_point, from) = self.mixed(f, &[(1.0 - s) * (1.0 - t), s * (1.0 - t), s * t, (1.0 - s) * t]);
                let point = match (x, y) {
                    (0, 0) => face[0],
                    (x, 0) if x == steps => face[1],
                    (x, y) if x == steps && y == steps => face[2],
                    (0, y) if y == steps => face[3],
                    (x, 0) => sides[0][x as usize - 1],
                    (x, y) if x == steps => sides[1][y as usize - 1],
                    (x, y) if y == steps => sides[2][(steps - x) as usize - 1],
                    (0, y) => sides[3][(steps - y) as usize - 1],
                    _ => draft.add_point(at, from_point),
                };
                grid.insert((x, y), Corner { point, from });
            }
        }
        draft.remove_face(f);
        for y in 0..steps {
            for x in 0..steps {
                let square = [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)].map(|p| grid[&p].clone());
                edges.push((square[1].point, square[2].point));
                edges.push((square[2].point, square[3].point));
                draft.add_face(square.to_vec(), Origin::Same(f));
            }
        }
    }
    fn triangle_grid(&self, draft: &mut Draft, f: u32, sides: [&[u32]; 3], steps: u32, edges: &mut Vec<Edge>) {
        let face = self.face(f).to_vec();
        let mut grid: HashMap<(u32, u32), Corner> = HashMap::new();
        for y in 0..=steps {
            for x in 0..=steps - y {
                let (s, t) = (x as f32 / steps as f32, y as f32 / steps as f32);
                let (at, from_point, from) = self.mixed(f, &[1.0 - s - t, s, t]);
                let point = match (x, y) {
                    (0, 0) => face[0],
                    (x, 0) if x == steps => face[1],
                    (0, y) if y == steps => face[2],
                    (x, 0) => sides[0][x as usize - 1],
                    (x, y) if x + y == steps => sides[1][y as usize - 1],
                    (0, y) => sides[2][(steps - y) as usize - 1],
                    _ => draft.add_point(at, from_point),
                };
                grid.insert((x, y), Corner { point, from });
            }
        }
        draft.remove_face(f);
        let mut add = |corners: [(u32, u32); 3]| {
            let corners = corners.map(|p| grid[&p].clone());
            edges.extend((0..3).map(|k| (corners[k].point, corners[(k + 1) % 3].point)));
            draft.add_face(corners.to_vec(), Origin::Same(f));
        };
        for y in 0..steps {
            for x in 0..steps - y {
                add([(x, y), (x + 1, y), (x, y + 1)]);
                if x + y + 1 < steps {
                    add([(x + 1, y), (x + 1, y + 1), (x, y + 1)]);
                }
            }
        }
    }

    /// Joins chosen points by edges through the faces they share. None when no two of them have one between them.
    pub fn connect(&self, chosen: &BTreeSet<u32>) -> Option<Made> {
        let mut draft = Draft::new(self);
        let mut made: Vec<Edge> = vec![];
        let faces: BTreeSet<u32> = chosen.iter().flat_map(|p| self.point_faces(*p)).collect();
        for f in faces {
            let here: Vec<u32> = self.face(f).iter().copied().filter(|p| chosen.contains(p)).collect();
            let mut pieces = vec![f];
            let pairs = if here.len() == 2 { 1 } else { here.len() };
            for k in 0..pairs {
                let (a, b) = (here[k], here[(k + 1) % here.len()]);
                if a != b && split_one(&mut draft, &mut pieces, a, b) {
                    made.push((a, b));
                }
            }
        }
        (!made.is_empty()).then(|| draft.finish().choose_edges(made))
    }

    /// Cuts faces into triangles.
    pub fn triangulate(&self, chosen: &BTreeSet<u32>) -> Made {
        let mut draft = Draft::new(self);
        let mut made = vec![];
        for &f in chosen {
            if self.face(f).len() == 3 {
                made.push(f);
                continue;
            }
            draft.remove_face(f);
            for t in self.cut_face(f) {
                let corners = t.map(|c| Corner { point: self.corner_point(c), from: Origin::Same(c) });
                made.push(draft.add_face(corners.to_vec(), Origin::Same(f)));
            }
        }
        draft.finish().choose_faces(made)
    }
    /// Puts a point in the middle of each face, with an edge to every corner. The points are chosen.
    pub fn poke(&self, chosen: &BTreeSet<u32>) -> Made {
        let mut draft = Draft::new(self);
        let mut middles = vec![];
        for &f in chosen {
            let corners = draft.face(f);
            let count = corners.len();
            let (at, from_point, from) = self.mixed(f, &vec![1.0 / count as f32; count]);
            let middle = Corner { point: draft.add_point(at, from_point), from };
            middles.push(middle.point);
            draft.remove_face(f);
            for k in 0..count {
                draft.add_face(vec![corners[k].clone(), corners[(k + 1) % count].clone(), middle.clone()], Origin::Same(f));
            }
        }
        draft.finish().choose_points(middles)
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/gfx/gfx3d/mesh/edit/cut/tests.rs"]
mod tests;
