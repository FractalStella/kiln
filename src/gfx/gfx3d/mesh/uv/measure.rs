//! How good a UV map is: its stretch, how much of the sheet it uses, and what lies on top of something else.
use super::Mesh;
use glam::Vec2;
use rayon::prelude::*;
use std::collections::BTreeSet;

/// The rows and columns that the sheet is looked at in: halved until all faces together look at no more than so many
/// cells, since pictures that repeat can have each face on the whole sheet.
const CELLS: usize = 512;
const LEAST_CELLS: usize = 16;
const MOST_LOOKS: f32 = 2e7;

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Report {
    pub islands: usize,
    /// The share of the sheet that is covered.
    pub used: f32,
    /// Faces that lie on others.
    pub overlapping: BTreeSet<u32>,
    /// Faces that are not wholly on the sheet.
    pub outside: BTreeSet<u32>,
}

impl Mesh {
    /// The area of a face on the sheet, below zero for one that is mirrored.
    pub fn uv_area(&self, places: &[Vec2], face: u32) -> f32 {
        let at: Vec<Vec2> = self.corners(face).map(|c| places[c]).collect();
        // From the first corner, so that a small face far from the origin keeps its digits.
        (1..at.len() - 1).map(|k| (at[k] - at[0]).perp_dot(at[k + 1] - at[0])).sum::<f32>() / 2.0
    }
    /// For each face how far a circle on it is from a circle on the sheet: 0 for one, 1 for a line.
    pub fn uv_stretch(&self, places: &[Vec2]) -> Vec<f32> {
        let of_triangle = |[a, b, c]: [u32; 3]| {
            let p = |c: u32| self.point(self.corner_point(c));
            let (one, two) = (p(b) - p(a), p(c) - p(a));
            let x = one.normalize_or_zero();
            let across = one.cross(two).length();
            if across <= 0.0 {
                return (0.0, 0.0);
            }
            // The triangle by itself is (length, 0) and (along, height), so the map to the sheet is these two.
            let (along, height) = (two.dot(x), across / one.length());
            let (u, v) = (places[b as usize] - places[a as usize], places[c as usize] - places[a as usize]);
            let right = u / one.length();
            let up = (v - right * along) / height;
            let (sum, area) = (right.length_squared() + up.length_squared(), right.perp_dot(up).abs());
            let spread = (sum * sum - 4.0 * area * area).max(0.0).sqrt();
            let (most, least) = (((sum + spread) / 2.0).sqrt(), ((sum - spread) / 2.0).max(0.0).sqrt());
            (across, if most > 0.0 { across * (1.0 - least / most) } else { across })
        };
        let of_face = |face: u32| {
            let (area, sum) = self.cut_face(face).into_iter().map(of_triangle).fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
            if area > 0.0 { sum / area } else { 0.0 }
        };
        (0..self.face_count() as u32).into_par_iter().map(of_face).collect()
    }
    pub fn uv_report(&self, places: &[Vec2]) -> Report {
        const NOTHING: u32 = u32::MAX;
        let triangles: Vec<([Vec2; 3], u32)> = (0..self.face_count() as u32)
            .into_par_iter()
            .flat_map_iter(|f| self.cut_face(f).into_iter().map(move |t| (t.map(|c| places[c as usize]), f)))
            .collect();
        let share = |t: &[Vec2; 3]| {
            let on_sheet = t.map(|p| p.clamp(Vec2::ZERO, Vec2::ONE));
            let size = on_sheet[0].max(on_sheet[1]).max(on_sheet[2]) - on_sheet[0].min(on_sheet[1]).min(on_sheet[2]);
            size.x * size.y
        };
        let looks: f32 = triangles.iter().map(|(t, _)| share(t)).sum();
        let mut side = CELLS;
        while side > LEAST_CELLS && looks * (side * side) as f32 > MOST_LOOKS {
            side /= 2;
        }
        let mut cells = vec![NOTHING; side * side];
        let mut overlaps = vec![false; self.face_count()];
        let mut report = Report { islands: self.uv_islands(places).len(), ..Default::default() };
        let mut used = 0;
        for face in 0..self.face_count() as u32 {
            if self.corners(face).any(|c| places[c].cmplt(Vec2::splat(-1e-4)).any() || places[c].cmpgt(Vec2::splat(1.0001)).any()) {
                report.outside.insert(face);
            }
        }
        for (t, face) in triangles {
            over_cells(side, t.map(|p| p * side as f32), |cell| match cells[cell] {
                NOTHING => {
                    cells[cell] = face;
                    used += 1;
                }
                other if other != face => (overlaps[other as usize], overlaps[face as usize]) = (true, true),
                _ => {}
            });
        }
        report.overlapping = (0..overlaps.len() as u32).filter(|f| overlaps[*f as usize]).collect();
        report.used = used as f32 / cells.len() as f32;
        report
    }
}

/// Every cell of the sheet whose middle is inside a triangle.
fn over_cells(cells: usize, mut t: [Vec2; 3], mut visit: impl FnMut(usize)) {
    if (t[1] - t[0]).perp_dot(t[2] - t[0]) < 0.0 {
        t.swap(1, 2);
    }
    let low = t[0].min(t[1]).min(t[2]).max(Vec2::ZERO);
    let high = t[0].max(t[1]).max(t[2]).min(Vec2::splat(cells as f32));
    for row in low.y as usize..(high.y.ceil().max(0.0) as usize).min(cells) {
        for column in low.x as usize..(high.x.ceil().max(0.0) as usize).min(cells) {
            let p = Vec2::new(column as f32 + 0.5, row as f32 + 0.5);
            // Neighbours share an edge, so a middle on it is in neither.
            if (0..3).all(|k| (t[(k + 1) % 3] - t[k]).perp_dot(p - t[k]) > 1e-3) {
                visit(row * cells + column);
            }
        }
    }
}
