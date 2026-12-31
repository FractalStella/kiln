use super::*;
use crate::gfx::gfx3d::mesh::{
    Mesh,
    choice::Element,
    tests::{closed, cube, grid, sizes, uvs_fit, volume, with_flat_uvs},
};

/// A point of the view for each millimetre, seen from straight above.
const SCALE: f32 = 1000.0;
fn from_above(m: &Mesh, line: &[[f32; 2]], through: bool) -> Option<Made> {
    let line: Vec<Vec2> = line.iter().map(|p| Vec2::from(*p) * SCALE).collect();
    let up = |f: u32| m.face_normal(f).y > 0.0;
    m.knife(
        &line,
        &Look {
            seen: &|p| Vec3::new(p.x * SCALE, p.z * SCALE, 1.0),
            ray: &|at| (Vec3::new(at.x / SCALE, 100.0, at.y / SCALE), Vec3::NEG_Y),
            open: &|f, _| through || up(f),
        },
    )
}

#[test]
fn a_line_over_two_faces_cuts_both() {
    let m = with_flat_uvs(grid(2, 1));
    let made = from_above(&m, &[[-0.5, 0.25], [2.5, 0.5]], false).unwrap();
    let new = &made.done.mesh;
    assert_eq!(sizes(new), (9, 12, 4));
    uvs_fit(new);
    assert_eq!((made.choice.kind(), made.choice.pieces().len()), (Element::Edge, 2));
}
#[test]
fn a_line_turns_within_a_face() {
    let m = with_flat_uvs(grid(1, 1));
    let made = from_above(&m, &[[-0.5, 0.25], [0.5, 0.25], [0.5, 0.75], [1.5, 0.75]], false).unwrap();
    assert_eq!(sizes(&made.done.mesh), (8, 9, 2));
    uvs_fit(&made.done.mesh);
    assert_eq!(made.choice.pieces().len(), 3);
    // Out again on the side where it came in.
    let made = from_above(&m, &[[-0.5, 0.25], [0.5, 0.25], [0.5, 0.75], [-0.5, 0.75]], false).unwrap();
    assert_eq!(sizes(&made.done.mesh), (8, 9, 2));
    uvs_fit(&made.done.mesh);
}
#[test]
fn a_line_through_corners_makes_no_points_there() {
    let m = grid(2, 1);
    let made = from_above(&m, &[[0.0, 0.0], [1.0, 1.0], [2.0, 0.0]], false).unwrap();
    assert_eq!(sizes(&made.done.mesh), (6, 9, 4));
    // Along an edge there is nothing to cut.
    assert!(from_above(&m, &[[1.0, -1.0], [1.0, 2.0]], false).is_none());
    assert!(from_above(&m, &[[-1.0, 0.0], [3.0, 0.0]], false).is_none());
}
#[test]
fn a_turn_on_an_edge_makes_one_point() {
    let m = grid(2, 1);
    let made = from_above(&m, &[[0.0, 0.5], [1.0, 0.25], [2.0, 0.5]], false).unwrap();
    assert_eq!(sizes(&made.done.mesh), (9, 12, 4));
}
#[test]
fn what_does_not_reach_the_other_side_cuts_nothing() {
    let m = grid(2, 1);
    assert!(from_above(&m, &[[0.5, 0.5], [0.7, 0.5]], false).is_none());
    // The first face is cut, the second only entered.
    let made = from_above(&m, &[[-0.5, 0.5], [1.5, 0.5]], false).unwrap();
    assert_eq!(sizes(&made.done.mesh), (8, 10, 3));
}
#[test]
fn several_cuts_of_one_face() {
    let m = with_flat_uvs(grid(1, 1));
    let zigzag = [[-0.5, 0.2], [1.5, 0.2], [1.5, 0.5], [-0.5, 0.5], [-0.5, 0.8], [1.5, 0.8]];
    let made = from_above(&m, &zigzag, false).unwrap();
    assert_eq!(sizes(&made.done.mesh), (10, 13, 4));
    uvs_fit(&made.done.mesh);
}
#[test]
fn only_what_is_seen_is_cut_unless_it_goes_through() {
    let line = [[-0.5, 0.25], [1.5, 0.75]];
    let top = from_above(&cube(), &line, false).unwrap();
    closed(&top.done.mesh);
    assert_eq!(sizes(&top.done.mesh), (10, 15, 7));
    let both = from_above(&cube(), &line, true).unwrap();
    closed(&both.done.mesh);
    assert_eq!(sizes(&both.done.mesh), (12, 18, 8));
    assert!((volume(&both.done.mesh) - 1.0).abs() < 1e-5);
}
#[test]
fn in_perspective_a_cut_lies_where_it_is_seen() {
    // The eye is one metre above the near side of a square and looks along it: far things are nearer together.
    let m = grid(1, 4);
    let whole = Mesh::new(vec![m.point(0), m.point(8), m.point(9), m.point(1)], &[], [[0, 1, 2, 3]]).0;
    let eye = Vec3::new(0.5, 1.0, -1.0);
    let seen = |p: Vec3| {
        let d = p - eye;
        Vec3::new(d.x / d.z * SCALE, -d.y / d.z * SCALE, d.z)
    };
    let look = Look { seen: &seen, ray: &|at| (eye, Vec3::new(at.x / SCALE, -at.y / SCALE, 1.0).normalize()), open: &|_, _| true };
    let across = |z: f32| [seen(Vec3::new(-1.0, 0.0, z)).truncate(), seen(Vec3::new(2.0, 0.0, z)).truncate()];
    let made = whole.knife(&across(3.0), &look).unwrap();
    let cut: Vec<f32> = made.choice.points(&made.done.mesh).iter().map(|p| made.done.mesh.point(*p).z).collect();
    assert!(cut.len() == 2 && cut.iter().all(|z| (z - 3.0).abs() < 1e-3), "{cut:?}");
    // A turn within the face lies on it as well.
    let line = [seen(Vec3::new(0.0, 0.0, 1.0)), seen(Vec3::new(0.5, 0.0, 2.0)), seen(Vec3::new(1.0, 0.0, 1.0))].map(|p| p.truncate());
    let made = whole.knife(&line, &look).unwrap();
    assert!(made.done.mesh.points().iter().any(|p| p.distance(Vec3::new(0.5, 0.0, 2.0)) < 1e-3));
}
#[test]
fn an_edge_behind_the_eye_is_left_alone() {
    let m = grid(1, 1);
    let look = Look { seen: &|p| Vec3::new(p.x * SCALE, p.z * SCALE, p.x - 0.5), ray: &|_| (Vec3::ZERO, Vec3::X), open: &|_, _| true };
    assert!(m.knife(&[Vec2::new(-500.0, 500.0), Vec2::new(1500.0, 500.0)], &look).is_none());
}
#[test]
fn a_hidden_face_is_not_cut() {
    let mut m = grid(2, 1);
    let line = [[-0.5, 0.25], [2.5, 0.5]];
    m.hide(&crate::gfx::gfx3d::mesh::choice::Choice::new(Element::Face, [0]), false);
    assert_eq!(from_above(&m, &line, true).unwrap().done.mesh.face_count(), 3);
}
