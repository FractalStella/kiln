use super::{super::tests::*, *};
use glam::Vec3;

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
fn deleting_points_leaves_the_others() {
    let (m, _) = Mesh::new(vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z, Vec3::ONE], &[(3, 4)], [[0, 1, 2]]);
    assert_eq!(sizes(&m.delete(Delete::Points, &[0, 1, 3]).mesh), (2, 0, 0));
}
