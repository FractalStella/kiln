use super::*;
use crate::gfx::gfx3d::mesh::{
    edit::{Delete, lift::Together},
    layers::*,
    tests::*,
};

#[test]
fn points_merge_in_the_middle_or_at_one_of_them() {
    let m = grid(2, 1);
    let made = m.merge(&set([1, 4]), MergeAt::Middle).unwrap();
    assert_eq!(sizes(&made.done.mesh), (5, 6, 2), "two triangles that touch");
    assert_eq!(made.done.mesh.point(*made.choice.pieces().first().unwrap()), Vec3::new(1.0, 0.0, 0.5));
    let made = m.merge(&set([1, 4]), MergeAt::Point(4)).unwrap();
    assert_eq!(made.done.mesh.point(*made.choice.pieces().first().unwrap()), Vec3::new(1.0, 0.0, 1.0));
    assert!(m.merge(&set([1]), MergeAt::Middle).is_none());
}
#[test]
fn a_whole_face_merged_goes() {
    let mut m = cube();
    let upright = m.edge_between(0, 2).unwrap();
    m.layer_mut(SHARP, "")[upright as usize] = true;
    let out = m.merge(&set([2, 3, 6, 7]), MergeAt::Middle).unwrap().done.mesh;
    closed(&out);
    assert_eq!(sizes(&out), (5, 8, 5));
    assert_eq!(out.layer(SHARP, "").unwrap().iter().filter(|s| **s).count(), 1);
    let flat = m.merge(&set([0, 2, 1, 3]), MergeAt::Pieces).unwrap().done.mesh;
    assert_eq!(flat.points().len(), 5);
    let all = m.merge(&(0..8).collect(), MergeAt::Place(Vec3::ZERO)).unwrap().done.mesh;
    assert_eq!(sizes(&all), (1, 0, 0));
}
#[test]
fn pieces_merge_each_on_its_own() {
    let m = grid(4, 1);
    let made = m.merge(&set([0, 5, 4, 9]), MergeAt::Pieces).unwrap();
    assert_eq!(made.choice.pieces().len(), 2);
    assert_eq!(sizes(&made.done.mesh), (8, 11, 4));
}
#[test]
fn a_flattened_box_loses_its_double_faces() {
    let mut m = cube();
    for p in m.points_mut() {
        p.y *= 1e-5;
    }
    let made = m.merge_near(&(0..8).collect(), 1e-3).unwrap();
    assert_eq!(sizes(&made.done.mesh), (4, 4, 1));
}
#[test]
fn split_faces_merge_back() {
    let m = cube();
    let apart = m.split_faces(&set([0])).done.mesh;
    let back = apart.merge_near(&(0..12).collect(), 1e-4).unwrap().done.mesh;
    closed(&back);
    assert_eq!(sizes(&back), (8, 12, 6));
    assert!(m.merge_near(&(0..8).collect(), 0.5).is_none());
}
#[test]
fn rows_are_found_in_order() {
    let m = grid(3, 1);
    let edges = [(2, 1), (3, 2), (0, 1), (4, 5)].map(|(a, b)| m.edge_between(a, b).unwrap());
    let chains = m.chains(&edges.into()).unwrap();
    assert_eq!(chains.iter().map(|c| (c.points.clone(), c.closed)).collect::<Vec<_>>(), [(vec![0, 1, 2, 3], false), (vec![4, 5], false)]);
    let around = m.chains(&m.face_edges(0).iter().copied().collect()).unwrap();
    assert!(around[0].closed && around[0].points.len() == 4);
    assert!(m.chains(&(0..m.edges().len() as u32).collect()).is_none(), "three edges meet");
}
#[test]
fn a_bridge_through_a_cube_makes_a_ring() {
    let m = cube().inset_faces(&set([0, 1]), Together::Region, 0.2, 0.0);
    let (m, top_and_bottom) = (m.done.mesh, m.choice.pieces().clone());
    for cuts in [0, 2] {
        let made = m.bridge(&set([]), &top_and_bottom, cuts).unwrap();
        closed(&made.done.mesh);
        assert_eq!(made.done.mesh.face_count(), 12 + 4 * (cuts as usize + 1));
        assert_eq!(made.choice.pieces().len(), 4 * (cuts as usize + 1));
        assert!((volume(&made.done.mesh) - (1.0 - 0.36)).abs() < 1e-5);
    }
}
#[test]
fn a_bridge_closes_an_open_tube() {
    let mut m = cube().loop_cut(cube().edge_between(0, 2).unwrap(), 2, 0.0).done.mesh;
    let walls: Vec<u32> =
        (0..m.face_count() as u32).filter(|f| m.face_normal(*f).y.abs() < 0.5 && (m.face_centre(*f).y - 0.5).abs() < 0.1).collect();
    assert_eq!(walls.len(), 4);
    m = m.delete(Delete::Faces, &walls).mesh;
    let open: BTreeSet<u32> = (0..m.edges().len() as u32).filter(|e| m.is_border(*e)).collect();
    let made = m.bridge(&open, &set([]), 0).unwrap();
    closed(&made.done.mesh);
    assert!((volume(&made.done.mesh) - 1.0).abs() < 1e-5, "the bridge is twisted");
}
#[test]
fn rows_of_different_length_are_bridged_with_triangles() {
    use crate::gfx::gfx3d::mesh::shapes::Shape;
    let ring = |sides| Shape::Circle { radius: 1.0, sides, filled: false }.mesh();
    let (few, many) = (ring(4), ring(10));
    let points = few.points().iter().copied().chain(many.points().iter().map(|p| *p + Vec3::Y));
    let edges: Vec<_> = few.edges().iter().copied().chain(many.edges().iter().map(|e| (e.0 + 4, e.1 + 4))).collect();
    let (m, _) = Mesh::new(points.collect(), &edges, Vec::<Vec<u32>>::new());
    let made = m.bridge(&(0..14).collect(), &set([]), 0).unwrap();
    sound(&made.done.mesh);
    assert_eq!(made.done.mesh.face_count(), 10);
    assert!((0..14).all(|e| made.done.mesh.is_border(e)));
    let line = grid(2, 1);
    let rows = [(0, 1), (1, 2), (3, 4)].map(|(a, b)| line.edge_between(a, b).unwrap());
    let bare = line.delete(Delete::OnlyFaces, &[0, 1]).mesh;
    let made =
        bare.bridge(&rows.map(|e| bare.edge_between(line.edges()[e as usize].0, line.edges()[e as usize].1).unwrap()).into(), &set([]), 0);
    assert_eq!(made.unwrap().done.mesh.face_count(), 2);
    assert!(line.bridge(&set([0]), &set([]), 0).is_none());
}
#[test]
fn a_hole_is_filled_to_look_out() {
    let m = with_flat_uvs(cube());
    let open = m.delete(Delete::Faces, &[0]).mesh;
    let rim: BTreeSet<u32> = (0..open.edges().len() as u32).filter(|e| open.is_border(*e)).collect();
    let points: BTreeSet<u32> = rim.iter().map(|e| open.edges()[*e as usize]).flat_map(|e| [e.0, e.1]).collect();
    for edges in [rim, set([])] {
        let made = open.fill(&points, &edges).unwrap();
        closed(&made.done.mesh);
        assert_eq!(made.choice.pieces().len(), 1);
        assert!(made.done.mesh.fill(&points, &set([])).is_none(), "it is there already");
    }
}
#[test]
fn two_points_get_an_edge_and_a_line_gets_nothing() {
    let (m, _) = Mesh::new(vec![Vec3::ZERO, Vec3::X, Vec3::X * 2.0], &[], Vec::<Vec<u32>>::new());
    let made = m.fill(&set([0, 2]), &set([])).unwrap();
    assert_eq!(sizes(&made.done.mesh), (3, 1, 0));
    assert!(made.done.mesh.fill(&set([0, 2]), &set([])).is_none());
    assert!(m.fill(&set([0, 1, 2]), &set([])).is_none());
    assert!(m.fill(&set([0]), &set([])).is_none());
}
#[test]
fn a_bridge_goes_on_from_whichever_side_has_faces() {
    use crate::gfx::gfx3d::mesh::shapes::Shape;
    use glam::Mat4;
    let ring = Shape::Circle { radius: 0.5, sides: 8, filled: false }.mesh();
    let tube = Shape::Cylinder { radius: 0.5, height: 1.0, sides: 8, filled: false }.mesh();
    let up = Mat4::from_translation(Vec3::Y * 2.0);
    for parts in [[(&ring, up), (&tube, Mat4::IDENTITY)], [(&tube, Mat4::IDENTITY), (&ring, up)]] {
        let m = Mesh::joined(&parts, |_, slot| slot);
        let is_high = |e: &u32| [m.edges()[*e as usize].0, m.edges()[*e as usize].1].iter().all(|p| m.point(*p).y > 0.4);
        let made = m.bridge(&(0..m.edges().len() as u32).filter(is_high).collect(), &set([]), 1).unwrap();
        let out = &made.done.mesh;
        assert_eq!(out.face_count(), 24);
        assert!((0..24).all(|f| out.face_normal(f).dot(out.face_centre(f) * Vec3::new(1.0, 0.0, 1.0)) > 0.0));
    }
}
#[test]
fn a_face_that_touches_itself_is_cut_there() {
    let out = grid(2, 2).merge(&set([0, 4]), MergeAt::Middle).unwrap().done.mesh;
    assert_eq!(sizes(&out), (8, 10, 3), "the edges of the face stay");
    let points = (0..6u8).map(|k| (f32::from(k) * 1.047).sin_cos()).map(|(x, z)| Vec3::new(x, 0.0, z)).collect();
    let (six, _) = Mesh::new(points, &[], [[0, 1, 2, 3, 4, 5]]);
    assert_eq!(sizes(&six.merge(&set([0, 3]), MergeAt::Middle).unwrap().done.mesh), (5, 6, 2));
}
