//! Spin: draws the outline of the mesh around an axis, as on a lathe, or up along it as a screw.
use super::{Axis, Mesh};
use glam::{Mat4, Vec3};
use std::{
    collections::{BTreeSet, HashMap},
    f32::consts::TAU,
};

/// A point this near the axis stays there: the copies of it are one point.
const ON_AXIS: f32 = 1e-5;

/// How it is drawn around.
#[derive(Clone, Copy)]
pub struct Spin {
    pub axis: Axis,
    pub turn: f32,
    pub steps: u32,
    /// How far it goes along the axis on the way.
    pub rise: f32,
}

/// `about`: where the axis stands.
pub fn spin(mesh: &Mesh, how: Spin, about: Mat4) -> Mesh {
    let axis = about.transform_vector3(how.axis.unit()).normalize_or(how.axis.unit());
    let at = about.w_axis.truncate();
    let steps = how.steps.max(1);
    let is_ring = how.rise == 0.0 && how.turn.abs() > TAU - 1e-3 && steps > 2;
    let place = |i: u32| {
        let share = i as f32 / steps as f32;
        Mat4::from_translation(at + axis * how.rise * share) * Mat4::from_axis_angle(axis, how.turn * share) * Mat4::from_translation(-at)
    };
    // Inside a surface nothing is drawn out, only along its border.
    let outline: Vec<(u32, u32)> =
        (0u32..).zip(mesh.edges()).filter(|(e, _)| mesh.edge_faces(*e).count() < 2).map(|(_, (a, b))| (*a, *b)).collect();
    let is_still = |p: Vec3| how.rise == 0.0 && (p - at).cross(axis).length() < ON_AXIS;
    let rows = if is_ring { steps } else { steps + 1 };
    let mut points: Vec<Vec3> = vec![];
    let mut number: HashMap<(u32, u32), u32> = HashMap::new();
    for p in outline.iter().flat_map(|e| [e.0, e.1]).collect::<BTreeSet<u32>>() {
        let from = mesh.point(p);
        for row in 0..rows {
            if row == 0 || !is_still(from) {
                points.push(place(row).transform_point3(from));
            }
            number.insert((p, row), points.len() as u32 - 1);
        }
    }
    let mut faces: Vec<Vec<u32>> = vec![];
    for (a, b) in outline {
        for row in 0..steps {
            let next = if is_ring { (row + 1) % steps } else { row + 1 };
            let mut face = vec![number[&(a, row)], number[&(b, row)], number[&(b, next)], number[&(a, next)]];
            face.dedup();
            if face.first() == face.last() {
                face.pop();
            }
            if face.len() > 2 {
                faces.push(face);
            }
        }
    }
    let drawn = Mesh::new(points, &[], faces).0;
    let all = if is_ring || mesh.face_count() == 0 {
        drawn
    } else {
        // The surface itself closes both ends.
        let ends = Mesh::joined(&[(mesh, Mat4::IDENTITY), (mesh, place(steps)), (&drawn, Mat4::IDENTITY)], |_, slot| slot);
        let near = ends.merge_near(&(0..ends.points().len() as u32).collect(), ON_AXIS);
        near.map_or(ends, |made| made.done.mesh)
    };
    all.face_out(&(0..all.face_count() as u32).collect()).mesh
}
