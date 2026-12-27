use super::*;
#[test]
fn make_paintable_assigns_unique_uvs_and_a_material() {
    let mut s = BuildScene::default();
    let mut sh = Shared::default();
    let a = s.add_mesh_object("a", make_box(1.0, 1.0, 1.0));
    let b = s.add_mesh_object("b", make_cylinder(0.5, 1.0, 8, true, true, None));
    let (m, t) = make_paintable(&mut s, &mut sh, &[a, b], 128, "skin").unwrap();
    assert_eq!(sh.texture(t).unwrap().w, 128);
    assert_eq!(s.mat(m).unwrap().tex, Some(t));
    for id in [a, b] {
        assert!(s.obj(id).unwrap().mesh.faces.iter().all(|f| f.m == Some(m) && !f.tx.auto));
    }
}
#[test]
fn uv_lookup_on_a_box_face() {
    let mut s = BuildScene::default();
    let mut sh = Shared::default();
    let a = s.add_mesh_object("a", make_box(2.0, 2.0, 2.0));
    let (_, _) = make_paintable(&mut s, &mut sh, &[a], 64, "skin").unwrap();
    let hit = PickHit {
        id: a,
        face: Some(0),
        point: s.obj(a).unwrap().mesh.face_center(&s.obj(a).unwrap().mesh.faces[0]).to_array().into(),
        normal: Vec3::Y,
        t: 1.0,
    };
    let th = uv_at(&s, &sh, &hit).unwrap();
    assert!(th.x > 0.0 && th.x < 64.0 && th.y > 0.0 && th.y < 64.0, "{th:?}");
}
