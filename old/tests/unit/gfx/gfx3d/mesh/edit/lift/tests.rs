use super::*;
use crate::gfx::gfx3d::mesh::{layers::*, tests::*};

#[test]
fn an_extruded_top_stands_on_walls() {
    let mut m = cube();
    m.layer_mut(MATERIAL, "")[0] = 4;
    let seam = m.face_edges(0)[0];
    m.layer_mut(SEAM, "")[seam as usize] = true;
    let made = m.extrude_faces(&set([0]), Together::Region);
    let mut out = made.done.mesh.clone();
    assert_eq!(sizes(&out), (12, 20, 10));
    assert_eq!(made.choice.pieces(), &set([made.done.faces[0].unwrap()]));
    for p in made.choice.points(&out) {
        out.points_mut()[p as usize] += Vec3::Y;
    }
    closed(&out);
    assert!((volume(&out) - 2.0).abs() < 1e-5);
    assert_eq!(out.layer(MATERIAL, "").unwrap().iter().filter(|m| **m == 4).count(), 5, "the walls take the face's material");
    assert_eq!(out.layer(SEAM, "").unwrap().iter().filter(|s| **s).count(), 2, "below and above the wall");
}
#[test]
fn faces_side_by_side_extrude_as_one_or_each_alone() {
    let m = grid(3, 1);
    // Six points double. A wall on each of six outer edges, none between the two faces.
    assert_eq!(sizes(&m.extrude_faces(&set([0, 1]), Together::Region).done.mesh), (14, 22, 9));
    let each = m.extrude_faces(&set([0, 1]), Together::Each);
    let out = &each.done.mesh;
    assert_eq!((out.points().len(), out.face_count()), (16, 11));
    assert_eq!(each.choice.points(out).len(), 8);
    sound(out);
}
#[test]
fn a_point_inside_goes_along_without_a_copy() {
    let made = grid(2, 2).extrude_faces(&set([0, 1, 2, 3]), Together::Region);
    assert_eq!((made.done.mesh.points().len(), made.done.mesh.face_count()), (17, 12));
    assert_eq!(made.done.points[4], Some(4));
    sound(&made.done.mesh);
}
#[test]
fn an_extrusion_leaves_everything_else_where_it_is() {
    // Three faces on the edge from 0 to 1, of which two go up.
    let fan = vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z, Vec3::NEG_Z];
    let (m, _) = Mesh::new(fan, &[], [[0, 1, 2], [1, 0, 3], [0, 1, 4]]);
    let done = m.extrude_faces(&set([0, 1]), Together::Region).done;
    sound(&done.mesh);
    let points = |f: usize| done.mesh.face(done.faces[f].unwrap()).to_vec();
    assert!(points(0).iter().chain(&points(1)).all(|p| !points(2).contains(p)));
    // A loose edge from the middle of the grid.
    let g = grid(2, 2);
    let mut points = g.points().to_vec();
    points.push(Vec3::NEG_Y);
    let (m, _) = Mesh::new(points, &[(4, 9)], (0..4).map(|f| g.face(f).to_vec()));
    let done = m.extrude_faces(&set([0, 1, 2, 3]), Together::Region).done;
    sound(&done.mesh);
    let (old, end) = (done.points[4].unwrap(), done.points[9].unwrap());
    assert_eq!(done.mesh.neighbours(old).collect::<Vec<_>>(), [end]);
    assert_eq!(done.mesh.point_faces(old).count(), 0);
}
#[test]
fn an_inset_is_as_wide_everywhere() {
    let m = with_flat_uvs(grid(3, 3));
    let made = m.inset_faces(&set([0, 1, 3, 4]), Together::Region, 0.25, 0.0);
    let out = &made.done.mesh;
    sound(out);
    uvs_fit(out);
    let (lo, hi) = made.choice.points(out).iter().map(|p| out.point(*p)).fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
    assert_eq!((lo, hi), (Vec3::new(0.25, 0.0, 0.25), Vec3::new(1.75, 0.0, 1.75)));
    assert_eq!(out.face_count(), 9 + 8);
    let each = m.inset_faces(&set([0, 1]), Together::Each, 0.25, 0.5);
    assert_eq!(each.done.mesh.face_count(), 9 + 8);
    assert!(each.choice.points(&each.done.mesh).iter().all(|p| each.done.mesh.point(*p).y == 0.5));
}
#[test]
fn an_inset_and_an_outset_keep_a_cube_closed() {
    for width in [0.2, -0.2] {
        let made = cube().inset_faces(&set([0]), Together::Region, width, 0.1);
        closed(&made.done.mesh);
        let side = 1.0 - 2.0 * width;
        let top = made.done.mesh.face_area(made.done.faces[0].unwrap()).length() / 2.0;
        assert!((top - side * side).abs() < 1e-4, "{top}");
    }
}
#[test]
fn split_faces_come_off() {
    let made = cube().split_faces(&set([0]));
    assert_eq!(sizes(&made.done.mesh), (12, 16, 6));
    let whole = grid(1, 1).split_faces(&set([0]));
    assert_eq!(sizes(&whole.done.mesh), (4, 4, 1), "nothing to come off from");
}
#[test]
fn edges_extrude_into_faces_that_look_the_same_way() {
    let m = grid(2, 1);
    let border: BTreeSet<u32> = [m.edge_between(0, 1).unwrap(), m.edge_between(1, 2).unwrap()].into();
    let made = m.extrude_edges(&border);
    let mut out = made.done.mesh.clone();
    assert_eq!(sizes(&out), (9, 12, 4));
    assert_eq!(made.choice.pieces().len(), 2);
    for p in made.choice.points(&out) {
        out.points_mut()[p as usize] -= Vec3::Z;
    }
    assert!((0..4).all(|f| out.face_normal(f) == Vec3::Y));
}
#[test]
fn points_extrude_into_edges() {
    let made = grid(1, 1).extrude_points(&set([0, 3]));
    assert_eq!(sizes(&made.done.mesh), (6, 6, 1));
    assert_eq!(made.choice.pieces(), &set([4, 5]));
}
#[test]
fn a_ring_extrudes_into_a_tube_that_looks_one_way() {
    let ring = crate::gfx::gfx3d::mesh::shapes::Shape::Circle { radius: 1.0, sides: 8, filled: false }.mesh();
    let made = ring.extrude_edges(&(0..8).collect());
    let mut out = made.done.mesh.clone();
    for p in made.choice.points(&out) {
        out.points_mut()[p as usize] += Vec3::Y;
    }
    let looks_out: BTreeSet<bool> = (0..8).map(|f| out.face_normal(f).dot(out.face_centre(f) - Vec3::Y * 0.5) > 0.0).collect();
    assert_eq!(looks_out.len(), 1);
}
