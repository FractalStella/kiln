use super::*;
fn frame() -> Frame {
    Frame { cursor: Vec3::ZERO, zup: false, active: None }
}
fn go(tool: Plus, m: &mut EMesh, pick: &Pick, set: &[(usize, f32)]) -> Pick {
    let mut v = tool.defaults();
    for (i, x) in set {
        v[*i] = *x;
    }
    run(tool, m, pick, &v, &frame()).unwrap_or_else(|e| panic!("{}: {e}", tool.name()))
}
fn open_count(m: &EMesh) -> usize {
    meshtools::open_edges(m).len()
}
fn volume(m: &EMesh) -> f32 {
    m.triangles().iter().map(|t| v3(m.verts[t.1 as usize]).dot(v3(m.verts[t.2 as usize]).cross(v3(m.verts[t.3 as usize]))) / 6.0).sum()
}

#[test]
fn every_tool_has_a_name_and_the_selection_tools_come_last() {
    let names: HashSet<&str> = Plus::ALL.iter().map(|p| p.name()).collect();
    assert_eq!(names.len(), Plus::ALL.len());
    assert!(!Plus::AlongNormals.only_selects() && Plus::SelectRing.only_selects() && Plus::SelectMaterial.only_selects());
}
#[test]
fn poke_makes_a_fan_and_grid_fill_closes_a_hole() {
    let mut m = make_box(2.0, 2.0, 2.0);
    let made = go(Plus::Poke, &mut m, &Pick::of_faces([4].into()), &[]);
    assert_eq!((made.faces.len(), m.faces.len(), m.verts.len()), (4, 9, 9));
    let mut open = make_box_segs(2.0, 2.0, 2.0, 4, 1, 4);
    let top: HashSet<usize> = (0..open.faces.len()).filter(|&i| open.face_normal(&open.faces[i]).y > 0.9).collect();
    delete_faces(&mut open, &top);
    let rim = meshtools::open_edges(&open);
    assert_eq!(rim.len(), 16);
    let made = go(Plus::GridFill, &mut open, &Pick::of_edges(rim), &[]);
    assert_eq!(made.faces.len(), 16);
    assert_eq!(open_count(&open), 0);
    assert!((volume(&open) - 8.0).abs() < 1e-3, "volume {}", volume(&open));
}
#[test]
fn fill_holes_and_unsubdivide() {
    let mut m = make_box(2.0, 2.0, 2.0);
    delete_faces(&mut m, &[4].into());
    go(Plus::FillHoles, &mut m, &Pick::new(Mode::Vertex), &[]);
    assert_eq!((m.faces.len(), open_count(&m)), (6, 0));
    assert!((volume(&m) - 8.0).abs() < 1e-3);
    let all: HashSet<usize> = (0..6).collect();
    subdivide_faces(&mut m, &all);
    assert_eq!(m.faces.len(), 24);
    assert!(unsubdivide(&mut m));
    assert_eq!((m.faces.len(), m.verts.len(), open_count(&m)), (6, 8, 0));
    assert!((volume(&m) - 8.0).abs() < 1e-3);
}
#[test]
fn a_full_spin_closes_and_a_screw_climbs() {
    let mut m = EMesh::default();
    let a = m.add_vert([1.0, 0.0, 0.0]);
    let b = m.add_vert([1.0, 1.0, 0.0]);
    m.add_wire(a, b);
    tidy_wires(&mut m);
    go(Plus::Spin, &mut m, &Pick::of_edges([edge_key(a, b)].into()), &[(0, 8.0), (2, 1.0)]);
    assert_eq!((m.faces.len(), m.verts.len(), m.wires.len()), (8, 16, 0));
    assert!(
        m.faces.iter().all(|f| {
            let c = m.face_center(f);
            m.face_normal(f).dot(Vec3::new(c.x, 0.0, c.z)) > 0.0
        }),
        "walls face out"
    );
    let mut s = EMesh::default();
    let v = s.add_vert([1.0, 0.0, 0.0]);
    go(Plus::Screw, &mut s, &Pick::of_verts([v].into()), &[(0, 8.0), (1, 2.0), (2, 0.5), (3, 1.0)]);
    assert_eq!(s.wire_edges().count(), 16);
    assert!((s.bounds().max.y - 1.0).abs() < 1e-4);
}
#[test]
fn bisect_cuts_clears_and_fills() {
    let mut m = make_box(2.0, 2.0, 2.0);
    go(Plus::Bisect, &mut m, &Pick::new(Mode::Vertex), &[(0, 1.0)]);
    assert_eq!((m.verts.len(), m.faces.len(), open_count(&m)), (12, 10, 0));
    let mut half = make_box(2.0, 2.0, 2.0);
    go(Plus::Bisect, &mut half, &Pick::new(Mode::Vertex), &[(0, 1.0), (3, 1.0), (5, 1.0)]);
    assert_eq!(open_count(&half), 0);
    assert!((volume(&half) - 4.0).abs() < 1e-3, "volume {}", volume(&half));
    assert!(half.bounds().max.y < 1e-4);
}
#[test]
fn selection_tools_pick_what_they_say() {
    let m = make_box_segs(2.0, 2.0, 2.0, 1, 3, 1);
    let mut copy = m.clone();
    let upright = m.all_edges().into_iter().find(|e| (m.verts[e.0 as usize][1] - m.verts[e.1 as usize][1]).abs() > 0.1).unwrap();
    let ring = go(Plus::SelectRing, &mut copy, &Pick::of_edges([upright].into()), &[]);
    assert_eq!(ring.edges.len(), 4);
    let quads = go(Plus::SelectSides, &mut copy, &Pick::new(Mode::Face), &[(1, 0.0)]);
    assert_eq!(quads.faces.len(), m.faces.len());
    let every: HashSet<usize> = (0..m.faces.len()).collect();
    let half = go(Plus::CheckerDeselect, &mut copy, &Pick::of_faces(every.clone()), &[]);
    assert!(half.faces.len() < every.len() && !half.faces.is_empty());
    let top = (0..m.faces.len()).find(|&i| m.face_normal(&m.faces[i]).y > 0.9).unwrap();
    let like = go(Plus::SelectSimilar, &mut copy, &Pick::of_faces([top].into()), &[]);
    assert!(like.faces.iter().all(|&i| m.face_normal(&m.faces[i]).y > 0.9));
}
#[test]
fn shape_tools_move_only_the_selection() {
    let mut m = make_box_segs(2.0, 2.0, 2.0, 4, 4, 4);
    let all = Pick::of_verts((0..m.verts.len() as u32).collect());
    go(Plus::ToSphere, &mut m, &all, &[]);
    let r = v3(m.verts[0]).length();
    assert!(m.verts.iter().all(|p| (v3(*p).length() - r).abs() < 1e-3));
    let before = m.verts.clone();
    go(Plus::Randomise, &mut m, &Pick::of_verts([0].into()), &[]);
    assert_ne!(m.verts[0], before[0]);
    assert_eq!(&m.verts[1..], &before[1..]);
    let mut bar = make_box_segs(4.0, 0.5, 0.5, 8, 1, 1);
    let all = Pick::of_verts((0..bar.verts.len() as u32).collect());
    go(Plus::Bend, &mut bar, &all, &[(0, 180.0), (1, 2.0), (2, 0.0)]);
    assert!(bar.bounds().max.y > 1.5, "{:?}", bar.bounds().max);
}
#[test]
fn offset_loops_and_along_normals() {
    let mut m = make_box_segs(2.0, 2.0, 2.0, 1, 2, 1);
    let mid: HashSet<Edge> =
        m.all_edges().into_iter().filter(|e| m.verts[e.0 as usize][1].abs() < 1e-4 && m.verts[e.1 as usize][1].abs() < 1e-4).collect();
    let faces = m.faces.len();
    go(Plus::OffsetLoops, &mut m, &Pick::of_edges(mid), &[]);
    assert_eq!(m.faces.len(), faces + 8);
    assert_eq!(open_count(&m), 0);
    let mut c = make_box(2.0, 2.0, 2.0);
    let every: HashSet<usize> = (0..6).collect();
    go(Plus::AlongNormals, &mut c, &Pick::of_faces(every), &[(0, 0.5)]);
    assert!((c.bounds().max.x - 1.5).abs() < 1e-3, "{:?}", c.bounds().max);
}
