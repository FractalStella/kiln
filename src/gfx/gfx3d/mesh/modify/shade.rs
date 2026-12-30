//! What changes only how light falls on the mesh: smooth by angle and weighted normals.
use super::Mesh;
use crate::gfx::gfx3d::mesh::layers::{SHARP, SMOOTH, WEIGHTED};

/// Smooth everywhere but over edges that fold by more than `least`, in radians, or were marked sharp.
pub fn by_angle(mesh: &Mesh, least: f32) -> Mesh {
    let mut out = mesh.clone();
    out.layer_mut(SMOOTH, "").fill(true);
    let folds: Vec<usize> = (0..mesh.edges().len()).filter(|e| mesh.fold(*e as u32).is_some_and(|fold| fold > least)).collect();
    let sharp = out.layer_mut(SHARP, "");
    folds.into_iter().for_each(|e| sharp[e] = true);
    out
}
/// Large faces decide where the light falls, so that they look flat beside a bevel.
pub fn weighted(mesh: &Mesh) -> Mesh {
    let mut out = mesh.clone();
    out.layer_mut(WEIGHTED, "").fill(true);
    out
}
