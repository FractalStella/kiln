use super::*;
use crate::gfx::gfx3d::mesh::{layers::*, tests::*};

#[test]
fn an_edge_between_two_faces_goes() {
    let m = with_flat_uvs(grid(2, 1));
    let made = m.dissolve_edges(&set([m.edge_between(1, 4).unwrap()]));
    assert_eq!(sizes(&made.done.mesh), (4, 4, 1), "the ends of the edge go along");
    uvs_fit(&made.done.mesh);
    let border = m.dissolve_edges(&set([m.edge_between(0, 1).unwrap()]));
    assert_eq!(sizes(&border.done.mesh), (6, 7, 2), "a border edge stays");
}
#[test]
fn a_loop_cut_dissolves_again() {
    let m = cube();
    let cut = m.loop_cut(m.edge_between(0, 2).unwrap(), 1, 0.3);
    let back = cut.done.mesh.dissolve_edges(cut.choice.pieces()).done.mesh;
    closed(&back);
    assert_eq!(sizes(&back), (8, 12, 6));
}
#[test]
fn faces_become_one_unless_they_leave_a_hole() {
    let m = grid(3, 3);
    let made = m.dissolve_faces(&set([0, 1, 3, 4]));
    assert_eq!(made.done.mesh.face_count(), 6);
    assert_eq!(
        made.done.mesh.face(*made.choice.pieces().first().unwrap()).len(),
        6,
        "only the points on a line that nothing else holds go"
    );
    sound(&made.done.mesh);
    let ring: BTreeSet<u32> = (0..9).filter(|f| *f != 4).collect();
    assert_eq!(m.dissolve_faces(&ring).done.mesh.face_count(), 9);
    let cube = cube();
    assert_eq!(cube.dissolve_faces(&(0..6).collect()).done.mesh.face_count(), 6, "a closed shape has no outline");
}
#[test]
fn a_point_goes_and_its_faces_become_one() {
    let m = grid(2, 2);
    let made = m.dissolve_points(&set([4]));
    assert_eq!(sizes(&made.done.mesh), (8, 8, 1));
    let on_border = m.dissolve_points(&set([1]));
    sound(&on_border.done.mesh);
    assert_eq!((on_border.done.mesh.points().len(), on_border.done.mesh.face_count()), (8, 3));
    closed(&cube().dissolve_points(&set([7])).done.mesh);
}
#[test]
fn points_on_a_line_go_all_at_once() {
    let mut m = grid(1, 1);
    let e = m.edge_between(0, 1).unwrap();
    m.layer_mut(SHARP, "")[e as usize] = true;
    let cut = m.subdivide(&set([e]), 5);
    assert_eq!(cut.done.mesh.points().len(), 9);
    let new: BTreeSet<u32> = (4..9).collect();
    let back = cut.done.mesh.dissolve_points(&new).done.mesh;
    assert_eq!(sizes(&back), (4, 4, 1));
    assert!(back.layer(SHARP, "").unwrap()[back.edge_between(0, 1).unwrap() as usize]);
    let (wire, _) = Mesh::new(vec![glam::Vec3::ZERO, glam::Vec3::X, glam::Vec3::Y], &[(0, 1), (1, 2)], Vec::<Vec<u32>>::new());
    assert_eq!(sizes(&wire.dissolve_points(&set([1])).done.mesh), (2, 1, 0));
}
#[test]
fn triangles_pair_up_into_squares() {
    let m = with_flat_uvs(grid(3, 3));
    let cut = m.triangulate(&(0..9).collect());
    let back = cut.done.mesh.triangles_to_quads(cut.choice.pieces(), 0.1);
    assert_eq!(sizes(&back.done.mesh), (16, 24, 9));
    uvs_fit(&back.done.mesh);
    let cube = cube().triangulate(&(0..6).collect());
    let back = cube.done.mesh.triangles_to_quads(cube.choice.pieces(), 0.1).done.mesh;
    closed(&back);
    assert_eq!(back.face_count(), 6);
}
#[test]
fn neighbours_on_a_wire_go_together() {
    let points = (0..4u8).map(|k| glam::Vec3::X * f32::from(k)).collect();
    let (line, _) = Mesh::new(points, &[(0, 1), (1, 2), (2, 3)], Vec::<Vec<u32>>::new());
    assert_eq!(sizes(&line.dissolve_points(&set([1, 2])).done.mesh), (2, 1, 0));
    let ring = crate::gfx::gfx3d::mesh::shapes::Shape::Circle { radius: 1.0, sides: 8, filled: false }.mesh();
    assert_eq!(sizes(&ring.dissolve_points(&set([3, 4])).done.mesh), (6, 6, 0));
    assert_eq!(sizes(&ring.dissolve_points(&(0..8).collect()).done.mesh), (3, 3, 0), "three is the smallest ring");
}
