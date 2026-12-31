//! Evening a surface out by moving its points.
use super::super::Mesh;
use glam::Vec3;
use std::collections::BTreeSet;

impl Mesh {
    /// Moves points `share` of the way to the middle of their neighbours, `times` over. On a border only the neighbours
    /// along it count, so that a hole does not grow.
    pub fn smooth(&self, chosen: &BTreeSet<u32>, share: f32, times: u32) -> Vec<Vec3> {
        let t = self.topology();
        let beside = |p: u32| {
            let border = |e: &&u32| t.edge_corners.row(**e).len() < 2;
            let edges = t.point_edges.row(p);
            let outer: Vec<u32> = edges.iter().filter(border).map(|e| self.other_end(*e, p)).collect();
            if outer.is_empty() { self.neighbours(p).collect() } else { outer }
        };
        let around: Vec<(u32, Vec<u32>)> = chosen.iter().map(|p| (*p, beside(*p))).filter(|(_, n)| n.len() > 1).collect();
        let mut points = self.points().to_vec();
        for _ in 0..times {
            let to: Vec<Vec3> =
                around.iter().map(|(_, near)| near.iter().map(|n| points[*n as usize]).sum::<Vec3>() / near.len() as f32).collect();
            for ((p, _), to) in around.iter().zip(to) {
                points[*p as usize] = points[*p as usize].lerp(to, share);
            }
        }
        points
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/gfx/gfx3d/mesh/edit/smooth/tests.rs"]
mod tests;
