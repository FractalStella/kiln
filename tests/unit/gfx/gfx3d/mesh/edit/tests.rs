use super::{
    super::{layers::*, tests::*},
    *,
};
use glam::Vec3;

fn sizes(m: &Mesh) -> (usize, usize, usize) {
    sound(m);
    (m.points().len(), m.edges().len(), m.face_count())
}
#[test]
fn each_delete_leaves_what_its_name_says() {
    let m = grid(2, 1);
    assert_eq!(sizes(&m), (6, 7, 2));
    let shared = m.edge_between(1, 4).unwrap();
    assert_eq!(sizes(&m.delete(Delete::Points, &[0]).mesh), (5, 5, 1), "the face goes, its other edges stay");
    assert_eq!(sizes(&m.delete(Delete::Edges, &[shared]).mesh), (6, 6, 0), "the outline stays");
    assert_eq!(sizes(&m.delete(Delete::Faces, &[0]).mesh), (4, 4, 1));
    assert_eq!(sizes(&m.delete(Delete::OnlyFaces, &[0]).mesh), (6, 7, 1));
}
#[test]
fn an_extruded_top_stands_on_walls() {
    let mut m = cube();
    m.layer_mut(MATERIAL, "")[0] = 4;
    let seam = m.face_edges(0)[0];
    m.layer_mut(SEAM, "")[seam as usize] = true;
    let done = m.extrude_faces(&[0]);
    let mut out = done.mesh;
    assert_eq!(sizes(&out), (12, 20, 10));
    let top = done.faces[0].unwrap();
    for p in out.face(top).to_vec() {
        out.points_mut()[p as usize] += Vec3::Y;
    }
    assert!((0..out.edges().len() as u32).all(|e| out.edge_faces(e).count() == 2), "still closed");
    for f in 0..10 {
        let away = out.face_centre(f) - Vec3::new(0.5, 1.0, 0.5);
        assert!(out.face_normal(f).dot(away) > 0.0, "face {f} looks in");
    }
    assert_eq!(out.layer(MATERIAL, "").unwrap().iter().filter(|m| **m == 4).count(), 5, "the walls take the face's material");
    assert_eq!(out.layer(SEAM, "").unwrap().iter().filter(|s| **s).count(), 2, "below and above the wall");
}
#[test]
fn faces_side_by_side_extrude_as_one() {
    let m = grid(3, 1);
    let done = m.extrude_faces(&[0, 1]);
    // Six points double. A wall on each of six outer edges, none between the two faces.
    assert_eq!((done.mesh.points().len(), done.mesh.face_count()), (14, 9));
    sound(&done.mesh);
}
#[test]
fn a_point_inside_goes_along_without_a_copy() {
    let m = grid(2, 2);
    let done = m.extrude_faces(&[0, 1, 2, 3]);
    assert_eq!((done.mesh.points().len(), done.mesh.face_count()), (17, 12));
    assert_eq!(done.points[4], Some(4));
    sound(&done.mesh);
}
#[test]
fn deleting_points_leaves_the_others() {
    let (m, _) = Mesh::new(vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z, Vec3::ONE], &[(3, 4)], [[0, 1, 2]]);
    assert_eq!(sizes(&m.delete(Delete::Points, &[0, 1, 3]).mesh), (2, 0, 0));
}
#[test]
fn an_extrusion_leaves_everything_else_where_it_is() {
    // Three faces on the edge from 0 to 1, of which two go up.
    let fan = vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z, Vec3::NEG_Z];
    let (m, _) = Mesh::new(fan, &[], [[0, 1, 2], [1, 0, 3], [0, 1, 4]]);
    let done = m.extrude_faces(&[0, 1]);
    sound(&done.mesh);
    let points = |f: usize| done.mesh.face(done.faces[f].unwrap()).to_vec();
    assert!(points(2).iter().all(|p| !points(0).contains(p) && !points(1).contains(p)));
    // A loose edge from the middle of the grid.
    let g = grid(2, 2);
    let mut points = g.points().to_vec();
    points.push(Vec3::NEG_Y);
    let (m, _) = Mesh::new(points, &[(4, 9)], (0..4).map(|f| g.face(f).to_vec()));
    let done = m.extrude_faces(&[0, 1, 2, 3]);
    sound(&done.mesh);
    let (old, end) = (done.points[4].unwrap(), done.points[9].unwrap());
    assert_eq!(done.mesh.neighbours(old).collect::<Vec<_>>(), [end]);
    assert_eq!(done.mesh.point_faces(old).count(), 0);
}
