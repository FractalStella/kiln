//! Trim: cuts away what lies under an outline drawn over the mesh, and closes the cut.
use super::{Mesh, Symmetry};
use crate::gfx::gfx3d::mesh::{
    edit::knife::crossing,
    modify::{Trouble, cut_away},
};
use glam::{Vec2, Vec3};

/// Whether two sides of an outline cross, so that it has no clear inside.
pub fn crosses_itself(outline: &[Vec2]) -> bool {
    let n = outline.len();
    let side = |k: usize| (outline[k], outline[(k + 1) % n]);
    (0..n).any(|i| (i + 2..n).any(|k| (i, k) != (0, n - 1) && crossing(side(i), side(k)).is_some()))
}
/// The body between an outline and the same one further away, each flat.
fn block(near: &[Vec3], far: &[Vec3]) -> Mesh {
    let n = near.len() as u32;
    let sides = (0..n).map(|k| (k, (k + 1) % n)).map(|(a, b)| vec![a, a + n, b + n, b]);
    let faces: Vec<Vec<u32>> = [(0..n).collect(), (n..2 * n).rev().collect()].into_iter().chain(sides).collect();
    let points: Vec<Vec3> = near.iter().chain(far).copied().collect();
    let size: f32 = faces.iter().flat_map(|f| (2..f.len()).map(move |k| [f[0], f[k - 1], f[k]])).map(|t| volume(t, &points)).sum();
    // Its faces look out, whichever way round it was drawn.
    let turned = |f: &Vec<u32>| if size < 0.0 { f.iter().rev().copied().collect() } else { f.clone() };
    Mesh::new(points, &[], faces.iter().map(turned)).0
}
fn volume([a, b, c]: [u32; 3], points: &[Vec3]) -> f32 {
    points[a as usize].dot(points[b as usize].cross(points[c as usize]))
}

impl Mesh {
    /// Without what lies between an outline before the mesh and the same one behind it, on every side of a symmetry.
    pub fn trimmed(&self, near: &[Vec3], far: &[Vec3], symmetry: &Symmetry) -> Result<Mesh, Trouble> {
        let mut mesh = self.clone();
        for side in symmetry.sides() {
            let [near, far] = [near, far].map(|line| line.iter().map(|p| side.of(*p)).collect::<Vec<Vec3>>());
            mesh = cut_away(&mesh, &block(&near, &far))?;
        }
        Ok(mesh)
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/gfx/gfx3d/mesh/sculpt/trim/tests.rs"]
mod tests;
