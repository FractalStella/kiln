//! Where a place lies within a face, so that a point made there gets the UVs and colours of the place.
use super::{Mesh, draft::Origin};
use glam::{Vec2, Vec3};

/// Closer than this to a side or a corner, as a part of the face's size, counts as on it.
const NEAR: f32 = 1e-5;

/// How much each corner of a flat outline counts at a place, by mean value coordinates (Hormann and Floater 2006). The
/// parts add up to 1, and the corners mixed by them give the place itself, outside the outline and in hollow ones too.
pub fn shares(outline: &[Vec2], at: Vec2) -> Vec<f32> {
    let count = outline.len();
    let to: Vec<Vec2> = outline.iter().map(|c| *c - at).collect();
    let far = to.iter().map(|d| d.length()).fold(f32::MIN_POSITIVE, f32::max);
    let nearest = || (0..count).min_by(|a, b| to[*a].length().total_cmp(&to[*b].length())).unwrap_or(0);
    let only = |k: usize| (0..count).map(|i| f32::from(u8::from(i == k))).collect::<Vec<f32>>();
    if to[nearest()].length() <= far * NEAR {
        return only(nearest());
    }
    for k in 0..count {
        let next = (k + 1) % count;
        let (a, b) = (to[k], to[next]);
        let long = (b - a).length();
        if a.perp_dot(b).abs() <= long * far * NEAR && a.dot(b) < 0.0 {
            let mut out = vec![0.0; count];
            out[next] = a.length() / long;
            out[k] = 1.0 - out[next];
            return out;
        }
    }
    // The tangent of half the angle that a side takes up, seen from the place.
    let half = |k: usize| {
        let (a, b) = (to[k], to[(k + 1) % count]);
        let across = a.perp_dot(b);
        if across == 0.0 { 0.0 } else { (a.length() * b.length() - a.dot(b)) / across }
    };
    let parts: Vec<f32> = (0..count).map(|k| (half((k + count - 1) % count) + half(k)) / to[k].length()).collect();
    let whole: f32 = parts.iter().sum();
    let most = parts.iter().fold(0.0f32, |m, p| m.max(p.abs()));
    if !whole.is_finite() || whole.abs() <= most * NEAR { only(nearest()) } else { parts.iter().map(|p| p / whole).collect() }
}

impl Mesh {
    /// The corner that a face would have at this place: its UVs and colours are a mix of those of the face's own corners.
    pub fn corner_at(&self, face: u32, at: Vec3) -> Origin {
        let normal = self.face_normal(face);
        let across = normal.any_orthonormal_vector();
        let up = normal.cross(across);
        let base = self.point(self.face(face)[0]);
        let flat = |p: Vec3| Vec2::new((p - base).dot(across), (p - base).dot(up));
        let outline: Vec<Vec2> = self.face(face).iter().map(|p| flat(self.point(*p))).collect();
        let parts = shares(&outline, flat(at)).into_iter().zip(self.corners(face));
        let parts: Vec<(u32, f32)> = parts.filter(|(share, _)| *share != 0.0).map(|(share, c)| (c as u32, share)).collect();
        if let [(only, _)] = parts.as_slice() { Origin::Same(*only) } else { Origin::Mix(parts) }
    }
    /// The same for the values on points, of which a face's points have their share.
    pub fn point_at(&self, face: u32, at: Vec3) -> Origin {
        match self.corner_at(face, at) {
            Origin::Same(c) => Origin::like(self.corner_point(c)),
            Origin::Mix(parts) => Origin::Mix(parts.into_iter().map(|(c, share)| (self.corner_point(c), share)).collect()),
            Origin::New => Origin::New,
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/gfx3d/mesh/within/tests.rs"]
mod tests;
