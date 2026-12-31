//! Solidify: a sheet becomes a shell.
use super::Mesh;
use crate::gfx::gfx3d::mesh::draft::{Corner, Draft, Origin};
use std::collections::HashMap;

/// The most that `even` moves a point beyond the thickness: at a very sharp edge it would shoot far away.
const LONGEST: f32 = 1.0 / 0.3;

pub fn solidify(mesh: &Mesh, thickness: f32, side: f32, even: bool, rim: bool) -> Mesh {
    if thickness == 0.0 {
        return mesh.clone();
    }
    let (one, other) = (thickness * (side + 1.0) / 2.0, thickness * (side - 1.0) / 2.0);
    let (outer, inner) = (one.max(other), one.min(other));
    let normals = mesh.point_normals();
    let mut draft = Draft::new(mesh);
    let mut twin: HashMap<u32, u32> = HashMap::new();
    for p in 0..mesh.points().len() as u32 {
        let faces: Vec<f32> = mesh.point_faces(p).map(|f| mesh.face_normal(f).dot(normals[p as usize])).collect();
        if faces.is_empty() {
            continue;
        }
        let longer = if even { (faces.len() as f32 / faces.iter().sum::<f32>()).clamp(1.0, LONGEST) } else { 1.0 };
        let out = normals[p as usize] * longer;
        let copy = draft.copy_point(p);
        draft.move_point(copy, mesh.point(p) + out * inner);
        draft.move_point(p, mesh.point(p) + out * outer);
        twin.insert(p, copy);
    }
    for f in 0..mesh.face_count() as u32 {
        let corners = draft.face(f);
        let under = |c: &Corner| Corner { point: twin[&c.point], from: c.from.clone() };
        draft.add_face(corners.iter().rev().map(under).collect(), Origin::Same(f));
        if !rim {
            continue;
        }
        for (k, &e) in mesh.face_edges(f).iter().enumerate() {
            if mesh.is_border(e) {
                let (a, b) = (&corners[k], &corners[(k + 1) % corners.len()]);
                draft.add_face(vec![b.clone(), a.clone(), under(a), under(b)], Origin::Same(f));
            }
        }
    }
    draft.finish().mesh
}
