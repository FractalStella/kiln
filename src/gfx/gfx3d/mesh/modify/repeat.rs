//! Copies of the mesh: its other half, and many in a row or around an axis.
use super::{Axis, Mesh, Row};
use glam::{Mat4, Vec3};
use std::collections::BTreeSet;
use std::f32::consts::TAU;

/// The mesh and its reflection in the plane across `axis` through the middle of `about`.
pub fn mirror(mesh: &Mesh, axis: Axis, about: Mat4, merge: Option<f32>) -> Mesh {
    let at = about.w_axis.truncate();
    let across = about.transform_vector3(axis.unit()).normalize_or(axis.unit());
    let reach = |p: Vec3| (p - at).dot(across);
    // p - 2 (p·n) n, with the plane through `at`.
    let turned = Mat4::from_cols(
        (Vec3::X - 2.0 * across.x * across).extend(0.0),
        (Vec3::Y - 2.0 * across.y * across).extend(0.0),
        (Vec3::Z - 2.0 * across.z * across).extend(0.0),
        (2.0 * at.dot(across) * across).extend(1.0),
    );
    let both = Mesh::joined(&[(mesh, Mat4::IDENTITY), (mesh, turned)], |_, slot| slot);
    let Some(near) = merge else { return both };
    // Only a point and its own reflection join: detail near the mirror stays.
    let count = mesh.points().len() as u32;
    let pairs: Vec<(Vec<u32>, Vec3)> = (0..count)
        .map(|p| (p, mesh.point(p)))
        .filter(|(_, at)| reach(*at).abs() <= near)
        .map(|(p, at)| (vec![p, p + count], at - reach(at) * across))
        .collect();
    if pairs.is_empty() { both } else { both.weld(&pairs).mesh }
}

pub fn array(mesh: &Mesh, count: u32, row: Row, about: Mat4, merge: Option<f32>) -> Mesh {
    let count = count.max(1);
    let step = |i: u32| match row {
        Row::Line { sizes, distance } => {
            let size = mesh.bounds().map_or(Vec3::ZERO, |(low, high)| high - low);
            Mat4::from_translation((Vec3::from(sizes) * size + Vec3::from(distance)) * i as f32)
        }
        Row::Around { axis, turn } => {
            // On a full turn the last copy must not land on the first.
            let gaps = if turn.abs() > TAU - 1e-3 { count } else { count.max(2) - 1 };
            let at = Mat4::from_translation(about.w_axis.truncate());
            let axis = about.transform_vector3(axis.unit()).normalize_or(axis.unit());
            at * Mat4::from_axis_angle(axis, turn * i as f32 / gaps as f32) * at.inverse()
        }
    };
    let copies: Vec<(&Mesh, Mat4)> = (0..count).map(|i| (mesh, step(i))).collect();
    let all = Mesh::joined(&copies, |_, slot| slot);
    let near = merge.and_then(|near| all.merge_near(&(0..all.points().len() as u32).collect::<BTreeSet<u32>>(), near));
    near.map_or(all, |made| made.done.mesh)
}
