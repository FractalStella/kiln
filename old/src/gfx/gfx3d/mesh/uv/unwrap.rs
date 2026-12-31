//! Cuts faces apart at the seams, lays each part flat and packs them onto the sheet.
use super::{
    Mesh, SAME, numbered,
    pack::{Pack, Shape, pack},
};
use crate::gfx::gfx3d::{
    flatten::{Sets, Surface},
    mesh::layers::{PINNED, SEAM},
};
use glam::{DVec2, Vec2};
use rayon::prelude::*;
use std::collections::{BTreeSet, HashMap};

/// Rounds that even out lengths.
const ROUNDS: usize = 12;
/// How far apart faces may lean within a part, when it is cut because it cannot be laid flat.
const LEAN: f32 = 1.15;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Way {
    /// Squares stay squares, though some get larger than others.
    #[default]
    Angles,
    /// Everything keeps its size as well as it can.
    Sizes,
}

/// Faces that hang together on the sheet, with the points that they get there.
struct Part {
    faces: Vec<u32>,
    surface: Surface,
}

impl Mesh {
    /// The groups of faces within which no seam is, and with `lean` none that leans further from the first one.
    fn uncut(&self, faces: &[u32], lean: Option<f32>) -> Vec<Vec<u32>> {
        let seams = self.layer(SEAM, "");
        let is_open = |e: u32| seams.is_none_or(|s| !s[e as usize]) && self.topology().edge_corners.row(e).len() == 2;
        // Faces that are not among these count as done.
        let mut left: BTreeSet<u32> = faces.iter().copied().collect();
        let mut groups = vec![];
        for first in faces.iter().copied() {
            if !left.remove(&first) {
                continue;
            }
            let up = self.face_normal(first);
            let fits = |f: u32| lean.is_none_or(|lean| up.angle_between(self.face_normal(f)) <= lean);
            let mut group = vec![first];
            let mut next = 0;
            while let Some(face) = group.get(next).copied() {
                next += 1;
                for e in self.face_edges(face).iter().filter(|e| is_open(**e)) {
                    group.extend(self.edge_faces(*e).filter(|f| fits(*f) && left.remove(f)));
                }
            }
            group.sort_unstable();
            groups.push(group);
        }
        groups
    }
    fn part(&self, faces: Vec<u32>) -> Part {
        let seams = self.layer(SEAM, "");
        let mut start = HashMap::new();
        let corners: Vec<u32> = faces.iter().flat_map(|f| self.corners(*f)).map(|c| c as u32).collect();
        corners.iter().enumerate().for_each(|(i, c)| _ = start.insert(*c, i));
        let mut welded = Sets::new(corners.len());
        for e in faces.iter().flat_map(|f| self.face_edges(*f)).filter(|e| seams.is_none_or(|s| !s[**e as usize])) {
            for [a, b] in self.facing_corners(*e).into_iter().flatten() {
                if let (Some(a), Some(b)) = (start.get(&a), start.get(&b)) {
                    welded.join(*a, *b);
                }
            }
        }
        let mut of = vec![0; corners.len()];
        let mut points = vec![];
        for (point, group) in numbered(&mut welded, 0..corners.len() as u32).into_iter().enumerate() {
            points.push(self.point(self.corner_point(corners[group[0] as usize])).as_dvec3());
            group.into_iter().for_each(|i| of[i as usize] = point);
        }
        let loops = faces.iter().map(|f| self.corners(*f).map(|c| of[start[&(c as u32)]]).collect()).collect();
        Part { faces, surface: Surface { loops, points } }
    }
    /// The parts that these faces are laid flat in: cut at the seams, and further where that is not enough.
    fn parts(&self, faces: &BTreeSet<u32>, lean: Option<f32>) -> Vec<Part> {
        let mut flat = vec![];
        let faces: Vec<u32> = faces.iter().copied().collect();
        for group in self.uncut(&faces, lean) {
            let part = self.part(group);
            if part.surface.is_sheet() {
                flat.push(part);
                continue;
            }
            for group in self.uncut(&part.faces, Some(LEAN)) {
                let part = self.part(group);
                if part.surface.is_sheet() {
                    flat.push(part);
                } else {
                    flat.extend(part.faces.into_iter().map(|f| self.part(vec![f])));
                }
            }
        }
        flat
    }
    /// Lays faces flat. `lean`: also cuts where faces lean further than this from the first one of their part. Parts with
    /// two pinned corners or more fit themselves to those, and the others are packed. Answers how many parts there are.
    pub fn unwrap(&self, places: &mut [Vec2], faces: &BTreeSet<u32>, lean: Option<f32>, way: Way, how: &Pack) -> usize {
        let pinned = self.layer(PINNED, "");
        let now = &*places;
        let laid: Vec<(Part, Vec<DVec2>, bool)> = self
            .parts(faces, lean)
            .into_par_iter()
            .map(|part| {
                let corners = part.faces.iter().zip(&part.surface.loops).flat_map(|(f, l)| self.corners(*f).zip(l));
                let mut held: HashMap<usize, DVec2> =
                    corners.filter(|(c, _)| pinned.is_some_and(|p| p[*c])).map(|(c, p)| (*p, now[c].as_dvec2())).collect();
                let first = held.values().next().copied();
                if !first.is_some_and(|a| held.values().any(|b| !a.abs_diff_eq(*b, f64::from(SAME)))) {
                    held.clear();
                }
                let mut at = part.surface.flatten(&held);
                if way == Way::Sizes {
                    if held.is_empty() {
                        // Lengths are only right at the right size.
                        part.surface.stand_up(&mut at);
                    }
                    at = part.surface.even_out(at, &held, ROUNDS);
                }
                if held.is_empty() {
                    part.surface.stand_up(&mut at);
                }
                (part, at, !held.is_empty())
            })
            .collect();
        let shapes: Vec<Shape> = laid.iter().filter(|l| !l.2).map(|(part, at, _)| Shape::new(&part.surface.loops, at)).collect();
        let mut spots = pack(&shapes, how).into_iter();
        for (part, at, is_held) in &laid {
            let spot = if *is_held { None } else { spots.next() };
            for (face, l) in part.faces.iter().zip(&part.surface.loops) {
                for (corner, point) in self.corners(*face).zip(l) {
                    let p = at[*point];
                    places[corner] = spot.as_ref().map_or(p, |s| s.place(p)).as_vec2();
                }
            }
        }
        laid.len()
    }
}
