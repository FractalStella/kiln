//! The surface of a mesh as it is drawn: normals and triangles.
use super::{
    Mesh,
    layers::{SHARP, SMOOTH, WEIGHTED},
};
use crate::gfx::gfx3d::pick::MeshBvh;
use glam::{Vec2, Vec3};
use rayon::prelude::*;

/// Triangles as corners of the mesh, and the face that each is part of.
pub struct Triangles {
    pub corners: Vec<[u32; 3]>,
    pub face: Vec<u32>,
}

impl Mesh {
    /// Twice the face's area, in the direction it looks. Right for bent and hollow faces too.
    pub(super) fn face_area(&self, face: u32) -> Vec3 {
        let f = self.face(face);
        // From the first corner, so that a small face far from the middle keeps its digits.
        let base = self.point(f[0]);
        (1..f.len() - 1).map(|k| (self.point(f[k]) - base).cross(self.point(f[k + 1]) - base)).sum()
    }
    /// The way a face looks; up for one without any area.
    pub fn face_normal(&self, face: u32) -> Vec3 {
        self.face_area(face).try_normalize().unwrap_or(Vec3::Y)
    }
    pub fn face_centre(&self, face: u32) -> Vec3 {
        let f = self.face(face);
        f.iter().map(|p| self.point(*p)).sum::<Vec3>() / f.len() as f32
    }
    /// The angle of a face at one of its corners.
    fn corner_angle(&self, corner: u32, face: u32) -> f32 {
        let f = self.face(face);
        let k = corner as usize - self.corners(face).start;
        let at = self.point(f[k]);
        let side = |p: u32| (self.point(p) - at).normalize_or_zero();
        side(f[(k + 1) % f.len()]).dot(side(f[(k + f.len() - 1) % f.len()])).clamp(-1.0, 1.0).acos()
    }
    /// The normal at every point, from the faces around it; the way out from the middle for a point without a face.
    pub fn point_normals(&self) -> Vec<Vec3> {
        let faces = self.face_normals();
        let middle = self.points.iter().sum::<Vec3>() / self.points.len().max(1) as f32;
        let normal = |p: u32| self.point_normal(p, |f| faces[f as usize]).or_else(|| (self.point(p) - middle).try_normalize());
        (0..self.points.len() as u32).into_par_iter().map(|p| normal(p).unwrap_or(Vec3::Y)).collect()
    }
    /// The normal at one point, from those of the faces around it. None where they give none.
    pub(super) fn point_normal(&self, p: u32, of_face: impl Fn(u32) -> Vec3) -> Option<Vec3> {
        let t = self.topology();
        let corners = t.point_corners.row(p).iter().map(|c| (*c, t.corner_face[*c as usize]));
        corners.map(|(c, f)| of_face(f) * self.corner_angle(c, f)).sum::<Vec3>().try_normalize()
    }
    /// Zero for a face without any area, so that it does not bend the normals around it.
    fn face_normals(&self) -> Vec<Vec3> {
        (0..self.face_count() as u32).into_par_iter().map(|f| self.face_area(f).normalize_or_zero()).collect()
    }
    /// The normal at every corner, as the game gets it: smooth faces run into each other except over a sharp edge, a
    /// border, and an edge where more than two faces meet.
    pub fn corner_normals(&self) -> Vec<Vec3> {
        let faces = self.face_normals();
        let t = self.topology();
        let shown = |f: Vec3| if f == Vec3::ZERO { Vec3::Y } else { f };
        let mut out: Vec<Vec3> = t.corner_face.iter().map(|f| shown(faces[*f as usize])).collect();
        let Some(smooth) = self.layer(SMOOTH, "") else { return out };
        let sharp = self.layer(SHARP, "").unwrap_or_default();
        let weighted = self.layer(WEIGHTED, "");
        let size = |f: u32| if weighted.is_some_and(|w| w[f as usize]) { self.face_area(f).length() } else { 1.0 };
        let is_smooth = |c: u32| smooth[t.corner_face[c as usize] as usize];
        let groups: Vec<(u32, Vec3)> = (0..self.points.len() as u32)
            .into_par_iter()
            .flat_map_iter(|p| {
                let corners: Vec<u32> = t.point_corners.row(p).iter().copied().filter(|c| is_smooth(*c)).collect();
                // Which corners share a normal: each starts alone, and an edge that is not sharp joins its two.
                let mut group: Vec<usize> = (0..corners.len()).collect();
                for &e in t.point_edges.row(p) {
                    if sharp.get(e as usize).copied().unwrap_or(false) || t.edge_corners.row(e).len() != 2 {
                        continue;
                    }
                    let mut joined = self.edge_faces(e).filter_map(|f| corners.iter().position(|c| t.corner_face[*c as usize] == f));
                    if let (Some(a), Some(b)) = (joined.next(), joined.next()) {
                        let (from, to) = (group[a], group[b]);
                        group.iter_mut().filter(|g| **g == from).for_each(|g| *g = to);
                    }
                }
                let mut sums = vec![Vec3::ZERO; corners.len()];
                for (k, &c) in corners.iter().enumerate() {
                    let f = t.corner_face[c as usize];
                    sums[group[k]] += faces[f as usize] * self.corner_angle(c, f) * size(f);
                }
                let normal = |k: usize| sums[group[k]].try_normalize();
                let found: Vec<(u32, Vec3)> = corners.iter().enumerate().filter_map(|(k, c)| Some((*c, normal(k)?))).collect();
                found
            })
            .collect();
        for (c, n) in groups {
            out[c as usize] = n;
        }
        out
    }

    /// Every face cut into triangles, hollow ones too.
    pub fn triangles(&self) -> Triangles {
        let cut: Vec<(u32, Vec<[u32; 3]>)> = (0..self.face_count() as u32).into_par_iter().map(|f| (f, self.cut_face(f))).collect();
        let face = cut.iter().flat_map(|(f, t)| t.iter().map(move |_| *f)).collect();
        Triangles { corners: cut.into_iter().flat_map(|(_, t)| t).collect(), face }
    }
    /// A face as triangles of its corners.
    pub fn cut_face(&self, face: u32) -> Vec<[u32; 3]> {
        let points = self.face(face);
        let first = self.corners(face).start as u32;
        let corners = |t: [usize; 3]| t.map(|k| first + k as u32);
        if points.len() == 3 {
            return vec![corners([0, 1, 2])];
        }
        let normal = self.face_normal(face);
        let at = |k: usize| self.point(points[k]);
        if points.len() == 4 {
            let looks_out = |t: [usize; 3]| (at(t[1]) - at(t[0])).cross(at(t[2]) - at(t[0])).dot(normal) > 0.0;
            let (one, other) = ([[0, 1, 2], [0, 2, 3]], [[1, 2, 3], [1, 3, 0]]);
            let hollow = !one.into_iter().all(looks_out) && other.into_iter().all(looks_out);
            return (if hollow { other } else { one }).map(corners).to_vec();
        }
        let across = normal.any_orthonormal_vector();
        let up = normal.cross(across);
        let flat: Vec<Vec2> = (0..points.len()).map(|k| at(k) - at(0)).map(|p| Vec2::new(p.dot(across), p.dot(up))).collect();
        // Cutting ignores ears below a fixed size, so a tiny face is made about one metre large first.
        let size = flat.iter().map(|p| p.length()).fold(f32::MIN_POSITIVE, f32::max);
        let flat: Vec<Vec2> = flat.into_iter().map(|p| p / size).collect();
        crate::geom::triangulate(&flat).into_iter().map(corners).collect()
    }
    /// Three points for each triangle of the faces that are not hidden, and its face.
    pub fn open_triangles(&self) -> Vec<[u32; 4]> {
        let cut = self.triangles();
        let hidden = self.hidden_faces();
        let open = |face: u32| hidden.is_none_or(|h| !h[face as usize]);
        let points = |[a, b, c]: [u32; 3], face: u32| [self.corner_point(a), self.corner_point(b), self.corner_point(c), face];
        cut.corners.into_iter().zip(cut.face).filter(|(_, face)| open(*face)).map(|(t, face)| points(t, face)).collect()
    }
    /// The surface for the picker, without hidden faces.
    pub fn pick_surface(&self) -> MeshBvh {
        let open = self.open_triangles();
        MeshBvh::new(open.par_iter().map(|t| [t[0], t[1], t[2]].map(|p| self.point(p))).collect(), open.iter().map(|t| t[3]).collect())
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/gfx3d/mesh/surface/tests.rs"]
mod tests;
