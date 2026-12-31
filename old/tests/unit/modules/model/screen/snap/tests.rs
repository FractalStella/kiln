use super::*;
use crate::gfx::gfx3d::{camera::Cam, mesh::shapes::Shape};

const SIZE: Vec2 = Vec2::new(800.0, 600.0);

/// What a move catches on where a place of the scene is seen, `off` points beside it. A cube of 2 metres, looked at along
/// -Z from 10 metres away.
fn caught(snap: Snap, at: Vec3, off: Vec2, moving: &[u32], through: bool) -> Option<Vec3> {
    let cam = Cam::orbit_about(Vec3::ZERO, 0.0, 0.0, 10.0, 1.0, 0.05, 1000.0);
    let eye = Eye { cam: &cam, size: SIZE };
    let cube = Shape::Cube { size: 2.0 }.mesh();
    let targets =
        Targets::new(snap, &[Target { mesh: &cube, world: Mat4::IDENTITY, moving: Some(&moving.iter().copied().collect()) }], through);
    targets.under(eye, eye.place_of(at).unwrap() + off)
}
fn is_at(found: Option<Vec3>, p: Vec3) -> bool {
    found.is_some_and(|f| f.distance(p) < 0.02)
}

#[test]
fn a_move_catches_on_what_is_under_the_mouse() {
    let (corner, on_edge, on_face) = (Vec3::ONE, Vec3::new(0.3, 1.0, 1.0), Vec3::new(0.3, 0.2, 1.0));
    let beside = Vec2::new(0.0, 6.0);
    assert!(is_at(caught(Snap::Points, corner, beside, &[], false), corner));
    assert_eq!(caught(Snap::Points, on_edge, beside, &[], false), None, "too far from any vertex");
    assert!(is_at(caught(Snap::Edges, on_edge, beside, &[], false), on_edge));
    assert_eq!(caught(Snap::Edges, on_face, Vec2::ZERO, &[], false), None);
    assert!(is_at(caught(Snap::Faces, on_face, Vec2::ZERO, &[], false), on_face));
    assert_eq!(caught(Snap::Steps, corner, Vec2::ZERO, &[], false), None);
}
#[test]
fn nothing_catches_on_itself() {
    for snap in [Snap::Points, Snap::Edges, Snap::Faces] {
        assert_eq!(caught(snap, Vec3::ONE, Vec2::ZERO, &[0, 1, 2, 3, 4, 5, 6, 7], false), None, "{snap:?}");
    }
}
#[test]
fn what_is_behind_a_surface_catches_only_with_x_ray() {
    let behind = Vec3::new(1.0, 1.0, -1.0);
    assert_eq!(caught(Snap::Points, behind, Vec2::new(-9.0, 9.0), &[], false), None);
    assert!(is_at(caught(Snap::Points, behind, Vec2::ZERO, &[], true), behind));
}
