use super::*;
fn area(m: &emesh::EMesh) -> f32 {
    m.faces.iter().map(|f| emesh::newell_raw(&m.verts, f).length() * 0.5).sum()
}
#[test]
fn connect_splits_a_face_without_changing_its_surface() {
    let mut m = emesh::make_box(2.0, 2.0, 2.0);
    let before = area(&m);
    let f = m.faces[0].v.clone();
    assert!(!connect(&mut m, f[0], f[1]), "neighbours are already connected");
    assert!(connect(&mut m, f[0], f[2]));
    assert_eq!(m.faces.len(), 7);
    assert!((area(&m) - before).abs() < 1e-3);
    assert!(m.faces.iter().all(|f| f.v.len() == f.uv.len()));
}
#[test]
fn split_gives_the_faces_their_own_corners() {
    let mut m = emesh::make_box(2.0, 2.0, 2.0);
    let own: HashSet<usize> = [0].into();
    assert_eq!(split_faces(&mut m, &own), 4);
    assert_eq!(m.verts.len(), 12);
    assert!(m.faces[1..].iter().all(|f| f.v.iter().all(|v| !m.faces[0].v.contains(v))));
}
#[test]
fn apply_rotation_and_scale_keeps_the_shape_where_it_is() {
    let mut scene = BuildScene::default();
    let id = scene.add_mesh_object("a", emesh::make_box(1.0, 2.0, 3.0));
    let kid = scene.add_mesh_object("kid", emesh::make_box(0.2, 0.2, 0.2));
    scene.set_parent(kid, Some(id));
    {
        let o = scene.obj_mut(id).unwrap();
        o.pos = [1.0, 2.0, 3.0];
        o.rot = [0.3, 0.9, -0.2];
        o.scl = [2.0, 0.5, 1.5];
    }
    scene.reindex();
    let world = |s: &BuildScene, id: ObjId| -> Vec<Vec3> {
        let w = s.world_of(id);
        s.obj(id).unwrap().mesh.verts.iter().map(|v| w.transform_point3(emesh::v3(*v))).collect()
    };
    let (a, k) = (world(&scene, id), scene.world_of(kid));
    apply_transform(&mut scene, &[id], false, true, true).unwrap();
    for (x, y) in a.iter().zip(world(&scene, id)) {
        assert!(x.distance(y) < 1e-3, "{x} {y}");
    }
    let o = scene.obj(id).unwrap();
    assert_eq!((o.rot, o.scl), ([0.0; 3], [1.0; 3]));
    assert!(scene.world_of(kid).abs_diff_eq(k, 1e-2), "the child stays put");
    apply_transform(&mut scene, &[id], true, true, true).unwrap();
    assert!(Vec3::from(scene.obj(id).unwrap().pos).length() < 1e-3);
    for (x, y) in a.iter().zip(world(&scene, id)) {
        assert!(x.distance(y) < 1e-3, "{x} {y}");
    }
}
#[test]
fn select_less_undoes_select_more() {
    let mut scene = BuildScene::default();
    let id = scene.add_mesh_object("p", emesh::make_plane(4.0, 4.0, 4, 4));
    let mut sel = Sel { objs: vec![id], mode: Mode::Face, ..Sel::default() };
    let middle = {
        let m = &scene.obj(id).unwrap().mesh;
        (0..m.faces.len()).min_by(|a, b| m.face_center(&m.faces[*a]).length().total_cmp(&m.face_center(&m.faces[*b]).length())).unwrap()
    };
    sel.faces.insert(middle);
    ops::grow(&scene, &mut sel);
    let grown = sel.faces.len();
    assert!(grown >= 9);
    select_less(&scene, &mut sel);
    assert!(sel.faces.len() < grown && sel.faces.contains(&middle));
}
#[test]
fn every_menu_entry_and_command_has_a_name() {
    use MenuKind::*;
    for kind in [
        Delete,
        DeleteObjects,
        Merge,
        Separate,
        Apply,
        Snap,
        Normals,
        Uv,
        Mirror,
        Shading,
        Views,
        Extrude,
        VertexMenu,
        EdgeMenu,
        FaceMenu,
        MeshTools,
        SelectTools,
        PieMode,
        PiePivot,
        PieOrient,
        PieFalloff,
        File,
    ] {
        let list = entries(kind).1;
        assert!(!list.is_empty());
        for (_, _, cmd) in &list {
            assert!(matches!(cmd, Cmd::Menu(_)) || info(*cmd).is_some(), "{cmd:?} is missing from the command list");
        }
        let keys: Vec<egui::Key> = list.iter().filter_map(|e| e.1).collect();
        let mut unique = keys.clone();
        unique.sort_by_key(|k| k.name());
        unique.dedup();
        assert_eq!(keys.len(), unique.len(), "{kind:?} repeats a key");
    }
}
#[test]
fn a_picked_child_of_a_picked_parent_moves_once() {
    let mut s = BuildScene::default();
    let ids: Vec<ObjId> = (0..3).map(|k| s.add_mesh_object(&format!("Box{k}"), emesh::make_box(1.0, 1.0, 1.0))).collect();
    // The first holds an unpicked one, and that one holds the last.
    for k in 0..2 {
        s.obj_mut(ids[k + 1]).unwrap().parent = Some(ids[k]);
        s.obj_mut(ids[k + 1]).unwrap().pos = [1.0, 0.0, 0.0];
    }
    let mut sel = Sel { objs: vec![ids[0], ids[2]], ..Default::default() };
    selection_to(&mut s, &mut sel, Vec3::new(1.0, 5.0, 0.0)).unwrap();
    for (k, id) in ids.iter().enumerate() {
        assert!(s.world_of(*id).transform_point3(Vec3::ZERO).distance(Vec3::new(k as f32, 5.0, 0.0)) < 1e-4, "{k}");
    }
}
