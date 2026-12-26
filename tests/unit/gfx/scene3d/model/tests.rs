use super::*;
#[test]
fn hierarchy_and_delete_keep_world() {
    let mut s = BuildScene::default();
    let a = s.add_object("A", ObjKind::Empty);
    let b = s.add_object("B", ObjKind::Empty);
    let c = s.add_object("C", ObjKind::Empty);
    s.obj_mut(a).unwrap().pos = [1.0, 0.0, 0.0];
    s.obj_mut(b).unwrap().pos = [0.0, 2.0, 0.0];
    s.obj_mut(c).unwrap().pos = [0.0, 0.0, 3.0];
    assert!(s.set_parent(b, Some(a)));
    assert!(s.set_parent(c, Some(b)));
    assert!(!s.set_parent(a, Some(c)));
    let w = s.world_of(c).transform_point3(Vec3::ZERO);
    assert!((w - Vec3::new(0.0, 0.0, 3.0)).length() < 1e-5);
    s.delete_objects(&[b].into());
    let w2 = s.world_of(c).transform_point3(Vec3::ZERO);
    assert!((w2 - w).length() < 1e-5);
    assert_eq!(s.obj(c).unwrap().parent, Some(a));
    assert_eq!(s.world_matrices()[s.idx(c).unwrap()].transform_point3(Vec3::ZERO), w);
}
#[test]
fn unique_names() {
    let mut s = BuildScene::default();
    s.add_object("Box", ObjKind::Mesh);
    s.add_object("Box", ObjKind::Mesh);
    s.add_object("Box", ObjKind::Mesh);
    let n: Vec<_> = s.objects.iter().map(|o| o.name.clone()).collect();
    assert_eq!(n, ["Box", "Box 2", "Box 3"]);
    s.add_object("Pillar.001", ObjKind::Mesh);
    assert_eq!(s.unique_name("Pillar.001", None), "Pillar 2");
}
#[test]
fn entries_roundtrip() {
    let mut s = BuildScene::default();
    let m = s.new_material("m", Some(3));
    let id = s.add_mesh_object("Floor", make_box(2.0, 1.0, 2.0));
    s.obj_mut(id).unwrap().mesh_mut().faces[0].m = Some(m);
    s.obj_mut(id).unwrap().mesh_mut().faces[1].c = Some(vec![[0.5, 0.25, 1.0]; 4]);
    let e: HashMap<String, Vec<u8>> = s.to_entries().into_iter().collect();
    let r = BuildScene::from_entries(&e).unwrap();
    let o = r.obj(id).unwrap();
    assert_eq!(o.mesh.faces.len(), 6);
    assert_eq!(o.mesh.faces[0].m, Some(m));
    assert_eq!(o.mesh.faces[1].c.as_ref().unwrap()[2], [0.5, 0.25, 1.0]);
    assert_eq!(r.materials[0].tex, Some(3));
}
#[test]
fn clone_shares_meshes() {
    let mut s = BuildScene::default();
    let id = s.add_mesh_object("a", make_box(1.0, 1.0, 1.0));
    let c = s.clone();
    assert!(Arc::ptr_eq(&s.obj(id).unwrap().mesh, &c.obj(id).unwrap().mesh));
    s.obj_mut(id).unwrap().mesh_mut();
    assert!(!Arc::ptr_eq(&s.obj(id).unwrap().mesh, &c.obj(id).unwrap().mesh));
}
#[test]
fn files_take_the_typed_name_or_that_of_the_scenes_file() {
    let mut s = BuildScene::default();
    assert_eq!(s.file_name(), UNNAMED);
    s.file = "house".into();
    assert_eq!(s.file_name(), "house");
    // Save as: the file has no name in it that the copy would keep.
    let e: HashMap<String, Vec<u8>> = s.to_entries().into_iter().collect();
    let mut copy = BuildScene::from_entries(&e).unwrap();
    copy.file = "tower".into();
    assert_eq!(copy.file_name(), "tower");
    copy.name = "Old Keep".into();
    assert_eq!(copy.file_name(), "Old_Keep");
}
#[test]
fn only_levels_bring_their_sky_and_sun() {
    assert!(!BuildScene::new_for(Kind::Model).export_env);
    assert!(BuildScene::new_for(Kind::Level).export_env);
    // A file from before the switch existed keeps bringing them.
    let old = BuildScene::new_model().to_entries().into_iter().map(|(name, bytes)| {
        let text = String::from_utf8(bytes).unwrap_or_default().replace("\"export_env\":false,", "").replace("\"export_env\": false,", "");
        (name, text.into_bytes())
    });
    assert!(BuildScene::from_entries(&old.collect()).unwrap().export_env);
}
