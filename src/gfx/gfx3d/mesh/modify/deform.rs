//! Twist, taper and bend along an axis. The end where the axis starts stays where it is.
use super::{Axis, Bend, Mesh};
use glam::{Quat, Vec3};
use std::ops::Range;

/// `part`: the piece of the length that is deformed, 0 to 1. What lies behind it goes along with its end.
pub fn deform(mesh: &Mesh, how: Bend, axis: Axis, amount: f32, part: Range<f32>) -> Vec<Vec3> {
    let Some((low, high)) = mesh.bounds() else { return vec![] };
    let up = axis.unit();
    let toward = axis.next().unit();
    let (bottom, length) = (low.dot(up), (high - low).dot(up));
    let (from, to) = (part.start.min(part.end), part.start.max(part.end));
    let (start, stretch) = (bottom + from * length, (to - from) * length);
    if stretch <= f32::EPSILON || amount == 0.0 {
        return mesh.points().to_vec();
    }
    let place = |p: &Vec3| {
        let height = p.dot(up) - start;
        let share = (height / stretch).clamp(0.0, 1.0);
        match how {
            Bend::Twist => Quat::from_axis_angle(up, amount * share) * *p,
            Bend::Taper => {
                let along = p.dot(up) * up;
                along + (*p - along) * (1.0 + amount * share)
            }
            Bend::Bend => {
                let radius = stretch / amount;
                let (sin, cos) = (amount * share).sin_cos();
                let side = p.dot(toward);
                let rest = *p - p.dot(up) * up - side * toward;
                let beyond = height - share * stretch;
                let (rise, lean) = ((radius - side) * sin + beyond * cos, radius - (radius - side) * cos + beyond * sin);
                rest + (start + rise) * up + lean * toward
            }
        }
    };
    mesh.points().iter().map(place).collect()
}
