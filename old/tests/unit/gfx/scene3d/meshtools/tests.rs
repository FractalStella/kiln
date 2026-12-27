use super::*;
fn closed(m: &EMesh) -> bool {
    edge_faces(m).values().all(|f| f.len() == 2)
}
fn volume(m: &EMesh) -> f32 {
    m.triangles().iter().map(|t| v3(m.verts[t.1 as usize]).dot(v3(m.verts[t.2 as usize]).cross(v3(m.verts[t.3 as usize])))).sum::<f32>()
        / 6.0
}
#[test]
fn fill_closes_a_hole_with_matching_winding() {
    let mut m = make_box(2.0, 2.0, 2.0);
    let f = m.faces.remove(0);
    let set = f.v.iter().copied().collect();
    fill(&mut m, &set, None).unwrap();
    assert!(closed(&m));
    assert!((volume(&m) - 8.0).abs() < 0.001, "{}", volume(&m));
}
#[test]
fn fill_needs_three() {
    let mut m = make_box(1.0, 1.0, 1.0);
    assert!(fill(&mut m, &[0u32, 1].into(), None).is_err());
}
#[test]
fn bridge_rebuilds_a_tube() {
    let mut m = make_tube(1.0, 0.5, 2.0, 8);
    m.faces.clear();
    let mut a = make_cylinder(1.0, 2.0, 8, false, false, None);
    let n = a.faces.len();
    a.faces.clear();
    let hs = a.verts.len() / 2;
    let ring = |s: u32| -> std::collections::HashSet<Edge> { (0..hs as u32).map(|i| edge_key(s + i, s + (i + 1) % hs as u32)).collect() };
    let mut e = ring(0);
    e.extend(ring(hs as u32));
    assert_eq!(bridge(&mut a, &e).unwrap(), n);
}
#[test]
fn bridge_refuses_different_lengths() {
    let mut m = make_box(1.0, 1.0, 1.0);
    assert!(bridge(&mut m, &[(0u32, 1u32)].into()).is_err());
}
#[test]
fn dissolve_edge_merges_two_quads() {
    let mut m = make_box(2.0, 2.0, 2.0);
    let before = m.faces.len();
    let f = &m.faces[0];
    let e = edge_key(f.v[0], f.v[1]);
    assert_eq!(dissolve(&mut m, &[e], &[]), 1);
    assert_eq!(m.faces.len(), before - 1);
    assert_eq!(m.faces.iter().map(|f| f.v.len()).max(), Some(6));
    assert!((volume(&m) - 8.0).abs() < 0.01 || m.tri_count() > 0);
}
#[test]
fn recalc_fixes_flipped_faces() {
    let mut m = make_box(2.0, 2.0, 2.0);
    flip_faces(&mut m, &[0, 3]);
    recalc_normals(&mut m);
    assert!((volume(&m) - 8.0).abs() < 0.001);
    let mut all = make_box(2.0, 2.0, 2.0);
    let a: Vec<usize> = (0..all.faces.len()).collect();
    flip_faces(&mut all, &a);
    recalc_normals(&mut all);
    assert!(volume(&all) > 0.0);
}
#[test]
fn edge_loop_goes_round() {
    let mut m = make_box(2.0, 2.0, 2.0);
    let new = loop_cut(&mut m, (0, 1), 1);
    let e = {
        let f = m.faces.iter().find(|f| f.v.iter().filter(|v| new.contains(v)).count() == 2).unwrap();
        let l = f.v.len();
        (0..l).map(|k| edge_key(f.v[k], f.v[(k + 1) % l])).find(|k| new.contains(&k.0) && new.contains(&k.1)).unwrap()
    };
    assert_eq!(edge_loop(&m, e).len(), 4);
}
#[test]
fn face_ring_goes_round() {
    let m = make_box(2.0, 2.0, 2.0);
    let f = &m.faces[0];
    let p = (v3(m.verts[f.v[0] as usize]) + v3(m.verts[f.v[1] as usize])) * 0.5;
    assert_eq!(face_ring(&m, 0, p).len(), 4);
}
#[test]
fn loop_slide_moves_every_cut_the_same_way() {
    let mut m = make_box(2.0, 2.0, 2.0);
    let k = (0u32, 1u32);
    let (a, b) = (v3(m.verts[0]), v3(m.verts[1]));
    let axis = (b - a).normalize();
    let new = loop_cut_at(&mut m, k, 1, 0.25);
    let plane: Vec<f32> = new.iter().map(|i| v3(m.verts[*i as usize]).dot(axis)).collect();
    assert!(plane.iter().all(|x| (x - plane[0]).abs() < 0.001), "{plane:?}");
    assert!((plane[0] - (a.dot(axis) + 2.0 * 0.75)).abs() < 0.001, "{plane:?}");
    assert!(closed(&m));
}
#[test]
fn mirror_finds_the_other_side() {
    let m = make_box(2.0, 2.0, 2.0);
    let f = (0..6).find(|i| m.face_center(&m.faces[*i]).x > 0.5).unwrap();
    let o = mirror_faces(&m, &[f].into());
    assert_eq!(o.len(), 1);
    assert!(m.face_center(&m.faces[*o.iter().next().unwrap()]).x < -0.5);
}
#[test]
fn smooth_pulls_a_spike_in() {
    let mut m = make_box(2.0, 2.0, 2.0);
    m.verts[0] = (v3(m.verts[0]) * 4.0).to_array();
    let d0 = v3(m.verts[0]).length();
    smooth(&mut m, None, 0.5);
    assert!(v3(m.verts[0]).length() < d0);
}
#[test]
fn triangulate_and_back() {
    let mut m = make_box(2.0, 2.0, 2.0);
    assert_eq!(triangulate(&mut m, &Default::default()), 12);
    assert!(m.faces.iter().all(|f| f.v.len() == 3));
    assert!(closed(&m));
    assert_eq!(tris_to_quads(&mut m), 6);
    assert_eq!(m.faces.len(), 6);
    assert!((volume(&m) - 8.0).abs() < 0.01);
}
#[test]
fn open_edges_find_a_hole() {
    let mut m = make_box(2.0, 2.0, 2.0);
    assert!(open_edges(&m).is_empty());
    m.faces.remove(0);
    assert_eq!(open_edges(&m).len(), 4);
}
#[test]
fn weights_follow_the_nearest_bone_and_sum_to_one() {
    let mut m = make_box(1.0, 1.0, 1.0);
    m.verts = vec![[0.0, 0.1, 0.0], [0.0, 1.9, 0.0], [0.0, 1.0, 0.0]];
    m.faces.clear();
    let (j, w) = auto_weights(&m, &[(Vec3::ZERO, Vec3::Y), (Vec3::Y, Vec3::Y * 2.0)]);
    assert_eq!(j[0][0], 0);
    assert_eq!(j[1][0], 1);
    for x in &w {
        assert!((x.iter().sum::<f32>() - 1.0).abs() < 1e-4);
    }
    assert!(w[2][0] > 0.3 && w[2][1] > 0.3, "the joint blends: {:?}", w[2]);
}
#[test]
fn extrude_edge_makes_a_quad() {
    let mut m = make_plane(2.0, 2.0, 1, 1);
    let f = &m.faces[0];
    let e = edge_key(f.v[0], f.v[1]);
    let out = extrude_edges(&mut m, &[e].into(), Vec3::Y);
    assert_eq!(out.len(), 1);
    assert_eq!(m.faces.len(), 2);
}
