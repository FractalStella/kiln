use super::{super::tests::*, *};
use glam::Vec3;

fn sorted(mut v: Vec<u32>) -> Vec<u32> {
    v.sort_unstable();
    v
}
#[test]
fn neighbours_on_a_box() {
    let m = cube();
    for p in 0..8 {
        assert_eq!((m.neighbours(p).count(), m.point_faces(p).count()), (3, 3));
    }
    assert!((0..12).all(|e| m.edge_faces(e).count() == 2 && !m.is_border(e)));
    assert_eq!(m.edge_between(6, 2), m.edge_between(2, 6));
    assert!(m.edge_between(2, 6).is_some());
    assert_eq!(m.edge_between(0, 7), None);
}
#[test]
fn a_loop_goes_straight_on_and_a_ring_across() {
    let m = grid(4, 3);
    // From point 6 to 7: the second row of points, inside the grid.
    let start = m.edge_between(6, 7).unwrap();
    let row: Vec<u32> = (5..9).map(|p| m.edge_between(p, p + 1).unwrap()).collect();
    assert_eq!(sorted(m.edge_loop(start)), sorted(row));
    let ring: Vec<u32> = (0..4).map(|z| m.edge_between(z * 5 + 1, z * 5 + 2).unwrap()).collect();
    assert_eq!(sorted(m.edge_ring(start)), sorted(ring));
    assert_eq!(m.face_loop(start).len(), 3);
}
#[test]
fn a_loop_on_the_border_goes_all_the_way_round() {
    let m = grid(4, 3);
    let start = m.edge_between(0, 1).unwrap();
    let around = m.edge_loop(start);
    assert_eq!(around.len(), 14);
    assert!(around.iter().all(|e| m.is_border(*e)));
}
#[test]
fn a_loop_stops_where_three_edges_meet() {
    let m = cube();
    assert_eq!(m.edge_loop(0), [0]);
    assert_eq!(m.edge_ring(0).len(), 4);
}
#[test]
fn connected_parts() {
    let points = vec![Vec3::ZERO; 8];
    let (m, _) = Mesh::new(points, &[(5, 6)], [[0, 1, 2], [2, 1, 3]]);
    assert_eq!(m.linked([3]), [0, 1, 2, 3]);
    assert_eq!(m.linked([6]), [5, 6]);
    assert_eq!(m.linked([4]), [4]);
}
#[test]
fn a_loop_does_not_turn_onto_a_border_or_a_loose_edge() {
    // Three faces around point 4 of a two by two grid's middle: the way in from 1 has no way on.
    let points = grid(2, 2).points().to_vec();
    let (m, _) = Mesh::new(points.clone(), &[], [[0, 3, 4, 1], [1, 4, 5, 2], [3, 6, 7, 4]]);
    let inside = m.edge_between(1, 4).unwrap();
    assert_eq!(m.edge_loop(inside), [inside]);
    // Three faces that close around point 0, with a loose edge on it.
    let (m, _) = Mesh::new(points, &[(0, 8)], [[0, 1, 2], [0, 2, 3], [0, 3, 1]]);
    let inside = m.edge_between(0, 1).unwrap();
    assert_eq!(m.edge_loop(inside), [inside]);
}
