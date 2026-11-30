use super::*;
fn world(seconds: f32) -> World {
    World { seconds, ..Default::default() }
}
fn role(s: &mut BuildScene, id: ObjId, role: Role) {
    s.obj_mut(id).unwrap().phys = Some(Box::new(Phys { role, ..Default::default() }));
}
#[test]
fn a_baked_fall_ends_on_the_ground_with_few_keys() {
    let mut s = BuildScene::default();
    let id = s.add_mesh_object("crate", emesh::make_box(1.0, 1.0, 1.0));
    s.obj_mut(id).unwrap().pos = [0.0, 4.0, 0.0];
    role(&mut s, id, Role::Falls);
    let (anim, _) = bake(&mut s, None, &world(2.0), &|_| true).unwrap();
    let end = posed(&s, anim, 2.0);
    assert!((end.obj(id).unwrap().pos[1] - 0.5).abs() < 0.06, "{:?}", end.obj(id).unwrap().pos);
    assert!(s.anims[0].tracks[&id].pos.len() < 45);
    assert_eq!(clear_bake(&mut s, Some(anim)), 1);
    assert!(s.anims[0].tracks.is_empty());
}
#[test]
fn cloth_bakes_into_shape_keys_that_play_back() {
    let mut s = BuildScene::default();
    let mut sheet = emesh::make_plane(2.0, 2.0, 8, 8);
    for p in sheet.verts.iter_mut() {
        p[1] = 2.0;
    }
    sheet.groups.push(VGroup {
        name: "pin".into(),
        w: sheet.verts.iter().enumerate().filter(|(_, p)| p[2] < -0.99).map(|(i, _)| (i as u32, 1.0)).collect(),
    });
    let id = s.add_mesh_object("flag", sheet);
    role(&mut s, id, Role::Cloth);
    s.obj_mut(id).unwrap().phys.as_mut().unwrap().pin = "pin".into();
    s.obj_mut(id).unwrap().pos = [3.0, 0.0, 0.0];
    let (anim, _) = bake(&mut s, None, &world(1.0), &|_| true).unwrap();
    let o = s.obj(id).unwrap();
    assert_eq!(o.morphs.len(), 15);
    let end = posed(&s, anim, 1.0);
    let shape = model::deformed_verts(end.obj(id).unwrap(), None).unwrap();
    assert!(shape.iter().map(|p| p[1]).fold(f32::MAX, f32::min) < 1.0);
    assert!(shape.iter().all(|p| p[0].abs() < 1.6), "shape keys stay in the object's own space");
    assert!(keep_pose(&mut s, anim, 1.0) == 1);
    assert!(s.obj(id).unwrap().morphs.is_empty() && s.obj(id).unwrap().mesh.verts.iter().any(|p| p[1] < 1.0));
}
#[test]
fn hair_and_scatter_make_real_objects() {
    let mut s = BuildScene::default();
    let ground = s.add_mesh_object("head", emesh::make_sphere(0.5, 12, 8));
    let leaf = s.add_mesh_object("leaf", emesh::make_box(0.2, 0.02, 0.1));
    let hair = grow(
        &mut s,
        &HairFrom { source: ground, hair: sim::Hair { count: 20, segments: 3, ..Default::default() }, tubes: true, ..Default::default() },
        None,
    )
    .unwrap();
    assert_eq!(s.obj(hair).unwrap().mesh.faces.len(), 20 * 3 * 3);
    assert_eq!(s.obj(hair).unwrap().parent, Some(ground));
    let (holder, anim, n) = scatter(
        &mut s,
        ground,
        &Scatter { burst: sim::Burst { count: 8, ..Default::default() }, instance: Some(leaf), moving: true, ..Default::default() },
        &world(1.0),
        None,
    )
    .unwrap();
    assert_eq!(n, 8);
    assert_eq!(s.objects.iter().filter(|o| o.parent == Some(holder)).count(), 8);
    assert_eq!(s.anims.iter().find(|a| Some(a.id) == anim).unwrap().tracks.len(), 8);
    let (one, _, _) = scatter(
        &mut s,
        ground,
        &Scatter { burst: sim::Burst { count: 5, ..Default::default() }, instance: Some(leaf), join: true, ..Default::default() },
        &world(1.0),
        None,
    )
    .unwrap();
    assert_eq!(s.obj(one).unwrap().mesh.faces.len(), 30);
}
#[test]
fn straight_motion_thins_to_two_keys() {
    let keys: Vec<Key> = (0..20).map(|i| Key { t: i as f32, v: [i as f32 * 2.0, 0.0, 0.0], e: Ease::Linear, b: None }).collect();
    assert_eq!(thin_keys(&keys, false, 0.001).len(), 2);
}
