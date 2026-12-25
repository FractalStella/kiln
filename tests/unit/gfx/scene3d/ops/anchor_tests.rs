use super::*;
#[test]
fn moving_the_anchor_leaves_the_shape_and_its_children_where_they_are() {
    let mut scene = BuildScene::default();
    let mut sel = Sel::default();
    let id = scene.add_mesh_object(
        "Box",
        super::super::shapes::build("ramp", &super::super::shapes::params("ramp").iter().map(|p| p.2).collect::<Vec<_>>()).unwrap(),
    );
    {
        let o = scene.obj_mut(id).unwrap();
        o.pos = [3.0, 1.0, 0.0];
        o.rot = [0.0, 90.0, 0.0];
        o.scl = [1.0, 2.0, 1.0];
    }
    let kid = scene.add_object("Mark", ObjKind::Empty);
    {
        let k = scene.obj_mut(kid).unwrap();
        k.parent = Some(id);
        k.pos = [1.0, 0.0, 0.0];
    }
    let points = |s: &BuildScene| -> Vec<glam::Vec3> {
        let w = s.world_of(id);
        let mut v: Vec<_> = s.obj(id).unwrap().mesh.verts.iter().map(|p| w.transform_point3(glam::Vec3::from(*p))).collect();
        v.push(s.world_of(kid).transform_point3(glam::Vec3::ZERO));
        v
    };
    sel.set_objs(vec![id], &scene);
    let before = points(&scene);
    for at in [Anchor::Bottom, Anchor::Corner, Anchor::World, Anchor::Top, Anchor::Centre] {
        set_anchor(&mut scene, &sel, at).unwrap();
        for (a, b) in before.iter().zip(points(&scene)) {
            assert!(a.distance(b) < 1e-3, "{at:?} moved {a} to {b}");
        }
    }
    set_anchor(&mut scene, &sel, Anchor::Bottom).unwrap();
    assert!(scene.obj(id).unwrap().mesh.bounds().min.y.abs() < 1e-4);
    assert!(set_anchor(&mut scene, &sel, Anchor::Selection).is_err());
}
/// Where the points of a mesh stand in the scene, moved by its bones as the view draws them, for the mesh and for its first
/// shape key.
fn posed(s: &BuildScene, id: ObjId) -> Vec<Vec3> {
    let (i, world) = (s.idx(id).unwrap(), s.world_matrices());
    let o = &s.objects[i];
    let bones = s.skin_matrices(i, &world).unwrap();
    let skin = o.valid_skin().unwrap();
    let at = |(v, p): (usize, &P3)| (world[i] * bones[usize::from(skin.j[v][0])]).transform_point3(Vec3::from(*p));
    o.mesh.verts.iter().enumerate().map(at).chain(o.morphs[0].verts.iter().enumerate().map(at)).collect()
}
/// A box on two bones, turned and stretched, with a shape key.
fn rigged() -> (BuildScene, ObjId) {
    let mut s = BuildScene::default();
    let id = s.add_mesh_object("Body", make_box(1.0, 2.0, 1.0));
    let bones: Vec<ObjId> = (0..2).map(|k| s.add_object(&format!("Bone{k}"), ObjKind::Bone)).collect();
    s.obj_mut(bones[1]).unwrap().pos = [0.5, 1.0, 0.0];
    let o = s.obj_mut(id).unwrap();
    o.pos = [3.0, 1.0, -2.0];
    o.rot = [10.0, 40.0, 0.0];
    o.scl = [1.0, 2.0, 0.5];
    let verts = o.mesh.verts.clone();
    o.morphs = vec![Morph { name: "Wide".into(), weight: 0.0, verts: verts.iter().map(|p| [p[0] * 2.0, p[1], p[2]]).collect() }];
    let w = s.world_of(id);
    let ibm = bones.iter().map(|b| (s.world_of(*b).inverse() * w).to_cols_array()).collect();
    let j = verts.iter().map(|p| [u16::from(p[1] > 0.0), 0, 0, 0]).collect();
    s.obj_mut(id).unwrap().skin = Some(Skin { joints: bones.clone(), ibm, j, w: vec![[1.0, 0.0, 0.0, 0.0]; verts.len()] });
    // Posed: what is measured has to hold away from the rest pose too.
    s.obj_mut(bones[1]).unwrap().rot = [0.0, 0.0, 30.0];
    (s, id)
}
#[test]
fn a_rigged_mesh_and_its_shape_keys_stay_put_when_the_origin_moves() {
    let (mut s, id) = rigged();
    let sel = Sel { objs: vec![id], ..Default::default() };
    let before = posed(&s, id);
    for at in [Anchor::Bottom, Anchor::World, Anchor::Point(Vec3::new(4.0, -1.0, 2.0)), Anchor::Centre] {
        set_anchor(&mut s, &sel, at).unwrap();
        for (a, b) in before.iter().zip(posed(&s, id)) {
            assert!(a.distance(b) < 1e-3, "{at:?} moved {a} to {b}");
        }
    }
    let place = Vec3::new(4.0, -1.0, 2.0);
    set_anchor(&mut s, &sel, Anchor::Point(place)).unwrap();
    assert!(s.world_of(id).transform_point3(Vec3::ZERO).distance(place) < 1e-4);
}
#[test]
fn a_rigged_mesh_and_its_shape_keys_stay_put_when_a_transform_is_applied() {
    let (mut s, id) = rigged();
    let before = posed(&s, id);
    crate::gfx::scene3d::model_keys::apply_transform(&mut s, &[id], true, true, true).unwrap();
    for (a, b) in before.iter().zip(posed(&s, id)) {
        assert!(a.distance(b) < 1e-3, "moved {a} to {b}");
    }
    assert_eq!(s.obj(id).unwrap().scl, [1.0; 3]);
}
#[test]
fn mirroring_takes_the_shape_keys_along_and_refuses_levels_of_detail() {
    let mut s = BuildScene::default();
    let id = s.add_mesh_object("Box", make_box(1.0, 1.0, 1.0));
    let sel = Sel { objs: vec![id], ..Default::default() };
    let o = s.obj_mut(id).unwrap();
    let mut verts = o.mesh.verts.clone();
    verts[0] = [5.0, 1.0, 0.0];
    o.morphs = vec![Morph { name: "Out".into(), weight: 1.0, verts }];
    mirror(&mut s, &sel, 0).unwrap();
    let o = s.obj_mut(id).unwrap();
    assert_eq!(o.morphs[0].verts[0], [-5.0, 1.0, 0.0]);
    let outward = o.mesh.faces.iter().all(|f| o.mesh.face_normal(f).dot(o.mesh.face_center(f)) > 0.0);
    assert!(outward, "the faces still look outward");
    o.multires = Some(Box::new(crate::gfx::scene3d::multires::Multires::new(&o.mesh)));
    let before = o.mesh.verts.clone();
    assert!(mirror(&mut s, &sel, 0).is_err());
    assert_eq!(s.obj(id).unwrap().mesh.verts, before);
}
