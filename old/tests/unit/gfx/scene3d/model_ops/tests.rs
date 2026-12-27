use super::*;
fn open_edges(m: &emesh::EMesh) -> usize {
    meshtools::open_edges(m).len()
}
#[test]
fn vertex_bevel_cuts_the_corner_and_stays_closed() {
    let mut m = emesh::make_box(2.0, 2.0, 2.0);
    assert_eq!(bevel_verts(&mut m, &[0].into(), 0.4), 1);
    assert_eq!((m.faces.len(), m.verts.len()), (7, 10));
    assert_eq!(open_edges(&m), 0);
    let cap = m.faces.last().unwrap();
    let middle = m.face_center(cap);
    assert!(m.face_normal(cap).dot(middle) > 0.0, "the new face points outward");
}
#[test]
fn ripping_an_edge_loop_opens_the_mesh() {
    let mut m = emesh::make_plane(4.0, 4.0, 4, 4);
    let before = open_edges(&m);
    let middle: HashSet<u32> = (0..m.verts.len() as u32).filter(|v| m.verts[*v as usize][0].abs() < 1e-4).collect();
    assert_eq!(middle.len(), 5);
    let cut: HashSet<emesh::Edge> =
        emesh::EdgeTable::build(&m).edges.into_iter().filter(|e| middle.contains(&e.0) && middle.contains(&e.1)).collect();
    let made = rip(&mut m, &middle, &cut, |p| -p.x);
    assert_eq!(made.len(), 5);
    assert_eq!(open_edges(&m), before + 8, "both sides of the cut are open");
    for (_, to) in made {
        assert!(
            m.faces.iter().filter(|f| f.v.contains(&to)).all(|f| m.face_center(f).x > 0.0),
            "the copies belong to the side nearest the pointer"
        );
    }
}
#[test]
fn edge_slide_moves_every_vertex_to_the_same_side() {
    let mut m = emesh::make_box(2.0, 2.0, 2.0);
    let e = emesh::EdgeTable::build(&m).edges[0];
    let ring = emesh::loop_cut(&mut m, e, 1);
    let edges: HashSet<emesh::Edge> =
        emesh::EdgeTable::build(&m).edges.into_iter().filter(|e| ring.contains(&e.0) && ring.contains(&e.1)).collect();
    let slide = slide_targets(&m, &ring, &edges);
    assert_eq!(slide.len(), 4);
    let first = slide[0].1.normalize();
    for (_, a, b) in &slide {
        assert!(a.normalize().dot(first) > 0.99, "{a} against {first}");
        assert!(b.normalize().dot(first) < -0.99);
    }
}
#[test]
fn adjusting_a_cylinder_changes_its_vertex_count() {
    let mesh = primitive_mesh("cylinder", 8, 2, 2.0).unwrap();
    let more = primitive_mesh("cylinder", 24, 2, 2.0).unwrap();
    assert!(more.verts.len() > mesh.verts.len());
}
#[test]
fn hidden_faces_are_left_out_of_drawing_and_selection_only() {
    let mut m = emesh::make_box(2.0, 2.0, 2.0);
    m.faces[0].hidden = true;
    assert_eq!((m.triangles().len(), m.visible_triangles().len()), (12, 10));
    assert!(hidden_only(&m).is_empty(), "its corners are still used by neighbours");
    let mut sel = Sel { mode: Mode::Face, ..Sel::default() };
    sel.faces = (0..6).collect();
    drop_hidden(&m, &mut sel);
    assert_eq!(sel.faces.len(), 5);
    let saved = serde_json::to_vec(&m).unwrap();
    let back: emesh::EMesh = serde_json::from_slice(&saved).unwrap();
    assert!(back.faces.iter().all(|f| !f.hidden), "hiding is never saved");
}
