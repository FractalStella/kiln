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
