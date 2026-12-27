use super::*;
#[test]
fn extrude_individual_pulls_each_face_on_its_own() {
    let mut s = BuildScene::default();
    let id = s.add_mesh_object("Box", super::super::emesh::make_box(1.0, 1.0, 1.0));
    let mut sel = Sel::default();
    sel.set_objs(vec![id], &s);
    set_mode(&s, &mut sel, Mode::Face).unwrap();
    sel.faces = [0usize, 1].into_iter().collect();
    let (v0, f0) = {
        let m = &s.obj(id).unwrap().mesh;
        (m.verts.len(), m.faces.len())
    };
    extrude_individual(&mut s, &mut sel, 0.3).unwrap();
    let m = &s.obj(id).unwrap().mesh;
    assert_eq!(m.verts.len(), v0 + 8, "each face gets its own four new points");
    assert_eq!(m.faces.len(), f0 + 8, "and four wall faces each");
}
