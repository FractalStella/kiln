//! Subdivision after Catmull and Clark: four faces of one, and a rounder shape.
use super::Mesh;
use crate::gfx::gfx3d::mesh::{
    draft::{Corner, Draft, Origin},
    layers::CREASE,
};
use glam::Vec3;

pub fn subdivision(mesh: &Mesh) -> Mesh {
    let faces = 0..mesh.face_count() as u32;
    let centres: Vec<Vec3> = faces.clone().map(|f| mesh.face_centre(f)).collect();
    let layer = mesh.layer(CREASE, "");
    let hardness = |e: u32| layer.map_or(0.0, |c| c[e as usize].clamp(0.0, 1.0));
    let ends = |e: u32| {
        let (a, b) = mesh.edges()[e as usize];
        (mesh.point(a), mesh.point(b))
    };
    let middle = |e: u32| (ends(e).0 + ends(e).1) / 2.0;

    let mut draft = Draft::new(mesh);
    // Numbered by the points alone: the same mesh mirrored has its faces turned round, and sculpted detail must still find
    // its points there.
    let mut order: Vec<u32> = (0..mesh.edges().len() as u32).collect();
    order.sort_unstable_by_key(|e| mesh.edges()[*e as usize]);
    let halves: Vec<u32> = order.iter().map(|e| draft.split_edge(*e, &[0.5])[0]).collect();
    for (e, half) in order.into_iter().zip(halves) {
        if let [a, b] = mesh.edge_faces(e).collect::<Vec<u32>>()[..] {
            let (p, q) = ends(e);
            let soft = (p + q + centres[a as usize] + centres[b as usize]) / 4.0;
            draft.move_point(half, soft.lerp(middle(e), hardness(e)));
        }
    }
    for p in 0..mesh.points().len() as u32 {
        draft.move_point(p, corner(mesh, p, &centres, middle, hardness));
    }
    for f in faces {
        // Every other corner is now the middle of an edge.
        let corners = draft.face(f);
        let points: Vec<Origin> = mesh.face(f).iter().map(|p| Origin::Same(*p)).collect();
        let centre = Corner {
            point: draft.add_point(centres[f as usize], Origin::middle(&points)),
            from: Origin::middle(corners.iter().step_by(2).map(|c| &c.from)),
        };
        draft.remove_face(f);
        let mut order: Vec<usize> = (0..corners.len()).step_by(2).collect();
        order.sort_unstable_by_key(|k| corners[*k].point);
        for k in order {
            let before = &corners[(k + corners.len() - 1) % corners.len()];
            draft.add_face(vec![corners[k].clone(), corners[k + 1].clone(), centre.clone(), before.clone()], Origin::Same(f));
        }
    }
    draft.finish().mesh
}

/// Where a point of the old mesh goes.
fn corner(mesh: &Mesh, p: u32, centres: &[Vec3], middle: impl Fn(u32) -> Vec3, hardness: impl Fn(u32) -> f32) -> Vec3 {
    let at = mesh.point(p);
    let edges = mesh.topology().point_edges.row(p);
    let along = |edges: &[u32]| {
        let far: Vec<Vec3> = edges.iter().map(|e| mesh.point(mesh.other_end(*e, p))).collect();
        // On a line the point only slides toward its two neighbours; where more lines meet it is a corner.
        if let [a, b] = far[..] { (at * 6.0 + a + b) / 8.0 } else { at }
    };
    let borders: Vec<u32> = edges.iter().copied().filter(|e| mesh.edge_faces(*e).count() != 2).collect();
    if !borders.is_empty() {
        return along(&borders);
    }
    let around: Vec<Vec3> = mesh.point_faces(p).map(|f| centres[f as usize]).collect();
    if around.len() < 3 {
        return at;
    }
    let count = around.len() as f32;
    let halves = edges.iter().map(|e| middle(*e)).sum::<Vec3>() / edges.len() as f32;
    let soft = (around.iter().sum::<Vec3>() / count + halves * 2.0 + at * (count - 3.0)) / count;
    let hard: Vec<u32> = edges.iter().copied().filter(|e| hardness(*e) > 0.0).collect();
    if hard.len() < 2 {
        return soft;
    }
    soft.lerp(along(&hard), hard.iter().map(|e| hardness(*e)).sum::<f32>() / hard.len() as f32)
}
