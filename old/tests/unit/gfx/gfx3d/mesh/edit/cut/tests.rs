use super::*;
use crate::gfx::gfx3d::mesh::{layers::*, tests::*};

#[test]
fn a_loop_cut_goes_all_the_way_around() {
    let m = cube();
    let made = m.loop_cut(m.edge_between(0, 2).unwrap(), 2, 0.0);
    closed(&made.done.mesh);
    assert_eq!(sizes(&made.done.mesh), (16, 28, 14));
    assert_eq!(made.choice.pieces().len(), 8);
    let heights: BTreeSet<i32> =
        made.choice.points(&made.done.mesh).iter().map(|p| (made.done.mesh.point(*p).y * 300.0).round() as i32).collect();
    assert_eq!(heights, BTreeSet::from([100, 200]));
}
#[test]
fn a_slid_cut_stays_level() {
    let m = with_flat_uvs(grid(3, 2));
    for edge in 0..m.edges().len() as u32 {
        let made = m.loop_cut(edge, 1, 0.5);
        sound(&made.done.mesh);
        uvs_fit(&made.done.mesh);
        let new = made.choice.points(&made.done.mesh);
        let spread = |axis: usize| {
            let at: Vec<f32> = new.iter().map(|p| made.done.mesh.point(*p)[axis]).collect();
            at.iter().copied().fold(f32::MIN, f32::max) - at.iter().copied().fold(f32::MAX, f32::min)
        };
        assert!(spread(0).min(spread(2)) < 1e-6, "the cut through edge {edge} is crooked");
    }
}
#[test]
fn a_cut_ends_in_a_triangle_and_on_a_lone_edge() {
    let points = vec![Vec3::ZERO, Vec3::X, Vec3::new(1.0, 0.0, 1.0), Vec3::Z, Vec3::new(2.0, 0.0, 0.5), Vec3::Y * 5.0, Vec3::Y * 6.0];
    let (m, _) = Mesh::new(points, &[(5, 6)], [vec![0, 3, 2, 1], vec![1, 2, 4]]);
    let made = m.loop_cut(m.edge_between(0, 3).unwrap(), 1, 0.0);
    sound(&made.done.mesh);
    assert_eq!(made.done.mesh.face_count(), 3);
    assert_eq!((0..3).map(|f| made.done.mesh.face(f).len()).collect::<Vec<_>>(), [4, 4, 4], "the triangle got a corner");
    let made = m.loop_cut(m.edge_between(5, 6).unwrap(), 3, 0.0);
    assert_eq!((made.choice.pieces().len(), made.done.mesh.edges().len()), (3, m.edges().len() + 3));
}
#[test]
fn points_slide_along_the_edges_beside_them() {
    let m = grid(4, 4);
    let line: BTreeSet<u32> = (0..4).map(|z| m.edge_between(z * 5 + 2, z * 5 + 7).unwrap()).collect();
    let slides = m.slides(&line);
    assert_eq!(slides.len(), 5);
    let first = slides[0].left.x;
    for s in &slides {
        assert_eq!((s.left.x, s.left.x + s.right.x, s.left.z), (first, 4.0, m.point(s.point).z), "{s:?}");
    }
    let border = m.slides(&set([m.edge_between(0, 1).unwrap()]));
    assert!(border.iter().all(|s| (s.left == m.point(s.point)) != (s.right == m.point(s.point))), "only one side");
}
#[test]
fn subdividing_everything_makes_a_finer_grid() {
    let m = with_flat_uvs(grid(2, 2));
    let made = m.subdivide(&(0..12).collect(), 2);
    let out = &made.done.mesh;
    assert_eq!(sizes(out), (49, 84, 36));
    uvs_fit(out);
    assert_eq!(made.choice.pieces().len(), 84);
    closed(&cube().subdivide(&(0..12).collect(), 1).done.mesh);
    let ball = crate::gfx::gfx3d::mesh::shapes::Shape::Icosphere { radius: 1.0, divisions: 0 }.mesh();
    let out = ball.subdivide(&(0..30).collect(), 2).done.mesh;
    closed(&out);
    assert_eq!(out.face_count(), 180);
}
#[test]
fn subdividing_some_edges_joins_what_is_clear() {
    let m = grid(1, 1);
    let edge = |a, b| m.edge_between(a, b).unwrap();
    let faces = |chosen: BTreeSet<u32>, cuts| {
        let out = m.subdivide(&chosen, cuts).done.mesh;
        sound(&out);
        let area: f32 = (0..out.face_count() as u32).map(|f| out.face_area(f).y / 2.0).sum();
        assert!((area - 1.0).abs() < 1e-5);
        out.face_count()
    };
    assert_eq!(faces(set([edge(0, 1), edge(2, 3)]), 3), 4, "strips");
    assert_eq!(faces(set([edge(0, 2), edge(1, 3)]), 1), 2);
    assert_eq!(faces(set([edge(0, 1), edge(1, 3)]), 2), 3, "around the corner");
    assert_eq!(faces(set([edge(0, 1)]), 2), 1);
    assert_eq!(faces(set([edge(0, 1), edge(1, 3), edge(2, 3)]), 1), 1);
}
#[test]
fn chosen_points_are_connected_through_their_faces() {
    let m = with_flat_uvs(grid(2, 1));
    let made = m.connect(&set([0, 4])).unwrap();
    assert_eq!(sizes(&made.done.mesh), (6, 8, 3));
    uvs_fit(&made.done.mesh);
    assert_eq!(made.choice.pieces().len(), 1);
    assert_eq!(m.connect(&set([0, 4, 2])).unwrap().done.mesh.face_count(), 4);
    assert!(m.connect(&set([0, 1])).is_none() && m.connect(&set([0, 5])).is_none());
}
#[test]
fn triangles_and_middles() {
    let mut m = cube();
    m.layer_mut(MATERIAL, "")[3] = 2;
    let made = m.triangulate(&set([0, 3]));
    closed(&made.done.mesh);
    assert_eq!((made.done.mesh.face_count(), made.choice.pieces().len()), (8, 4));
    assert_eq!(made.done.mesh.layer(MATERIAL, "").unwrap().iter().filter(|m| **m == 2).count(), 2);
    let made = with_flat_uvs(grid(2, 1)).poke(&set([1]));
    uvs_fit(&made.done.mesh);
    assert_eq!(sizes(&made.done.mesh), (7, 11, 5));
    assert_eq!(made.done.mesh.point(*made.choice.pieces().first().unwrap()), Vec3::new(1.5, 0.0, 0.5));
}
