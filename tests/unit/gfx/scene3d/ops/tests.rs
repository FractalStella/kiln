use super::*;
#[test]
fn a_moved_room_still_knows_where_its_inside_is() {
    let mut s = BuildScene::default();
    let mut sel = Sel::default();
    let id = add_block(&mut s, &mut sel, Vec3::ZERO, Vec3::new(4.0, 3.0, 4.0), true, None, 0.2, true).unwrap();
    let before = room_boxes(s.obj(id).unwrap(), "room_in")[0];
    {
        let o = s.obj_mut(id).unwrap();
        o.pos[0] += 10.0;
        o.scl = [2.0, 1.0, 1.0];
    }
    let after = room_boxes(s.obj(id).unwrap(), "room_in")[0];
    assert!(
        (after.0.x - (12.0 + (before.0.x - 2.0) * 2.0)).abs() < 1e-4
            && (after.1.x - after.0.x - (before.1.x - before.0.x) * 2.0).abs() < 1e-4,
        "{before:?} {after:?}"
    );
}
#[test]
fn rooms_have_walls_and_join() {
    let mut s = BuildScene::default();
    let mut sel = Sel::default();
    let a = add_block(&mut s, &mut sel, Vec3::new(0.0, 0.0, 0.0), Vec3::new(6.0, 3.0, 6.0), true, None, 0.25, true).unwrap();
    assert!(
        csg::boolean(
            &s.obj(a).unwrap().mesh,
            &make_box(1.0, 1.0, 1.0),
            Mat4::from_translation(Vec3::new(0.0, 0.0, 3.0)),
            csg::BoolOp::Subtract
        )
        .is_ok()
    );
    let b = add_block(&mut s, &mut sel, Vec3::new(4.0, 0.0, 1.0), Vec3::new(10.0, 3.0, 5.0), true, None, 0.25, false).unwrap();
    let r = carve_room(&mut s, b).unwrap();
    assert!(r.is_some());
    assert_eq!(s.objects.iter().filter(|o| o.props.contains_key("room_in")).count(), 1);
}
#[test]
fn extrude_and_undo_share() {
    let mut s = BuildScene::default();
    let mut sel = Sel::default();
    let id = s.add_mesh_object("b", make_box(1.0, 1.0, 1.0));
    sel.set_objs(vec![id], &s);
    set_mode(&s, &mut sel, Mode::Face).unwrap();
    sel.faces.insert(4);
    let snap = s.clone();
    extrude(&mut s, &mut sel, 1.0).unwrap();
    assert_eq!(s.obj(id).unwrap().mesh.faces.len(), 10);
    assert_eq!(snap.obj(id).unwrap().mesh.faces.len(), 6);
}
#[test]
fn join_and_separate() {
    let mut s = BuildScene::default();
    let mut sel = Sel::default();
    let a = s.add_mesh_object("a", make_box(1.0, 1.0, 1.0));
    let b = s.add_mesh_object("b", make_box(1.0, 1.0, 1.0));
    s.obj_mut(b).unwrap().pos = [3.0, 0.0, 0.0];
    sel.set_objs(vec![b, a], &s);
    join(&mut s, &mut sel).unwrap();
    assert_eq!(s.objects.len(), 1);
    assert_eq!(s.obj(a).unwrap().mesh.faces.len(), 12);
    set_mode(&s, &mut sel, Mode::Face).unwrap();
    sel.faces = (6..12).collect();
    separate(&mut s, &mut sel).unwrap();
    assert_eq!(s.objects.len(), 2);
}
#[test]
fn paint_changes_colors() {
    let mut s = BuildScene::default();
    let id = s.add_mesh_object("a", make_box(2.0, 2.0, 2.0));
    paint_at(&mut s, id, Vec3::new(1.0, 1.0, 1.0), 1.5, [1.0, 0.0, 0.0], 1.0);
    assert!(s.obj(id).unwrap().mesh.faces.iter().any(|f| f.c.is_some()));
}
#[test]
fn humanoid_is_parented() {
    let mut s = BuildScene::default();
    let mut sel = Sel::default();
    let mut sh = Shared::default();
    let id = add_primitive(&mut s, &mut sel, &mut sh, "humanoid", &Place { x: 0.0, y: 0.0, z: 0.0, rot_y: 0.0, snap: true }, None).unwrap();
    assert_eq!(s.objects.len(), 17);
    assert!(s.objects.iter().filter(|o| o.parent.is_none()).count() == 1 && s.obj(id).is_some());
}
#[test]
fn inverting_picked_objects_picks_the_others_that_can_be_picked() {
    let mut s = BuildScene::default();
    s.objects.clear();
    s.reindex();
    let ids: Vec<ObjId> = (0..4).map(|k| s.add_mesh_object(&format!("Box{k}"), make_box(1.0, 1.0, 1.0))).collect();
    s.obj_mut(ids[2]).unwrap().locked = true;
    let mut sel = Sel::default();
    sel.set_objs(vec![ids[0]], &s);
    invert(&s, &s.effective_visible(), &mut sel);
    assert_eq!(sel.objs, [ids[1], ids[3]]);
}
#[test]
fn a_height_gradient_follows_the_object_wherever_it_stands() {
    let mut s = BuildScene::default();
    let id = s.add_mesh_object("Box", make_box(1.0, 2.0, 1.0));
    // Its top is exactly at height 0, and it hangs under a parent.
    let parent = s.add_mesh_object("Parent", make_box(1.0, 1.0, 1.0));
    s.obj_mut(parent).unwrap().pos = [0.0, -3.0, 0.0];
    let o = s.obj_mut(id).unwrap();
    o.pos = [0.0, 2.0, 0.0];
    o.parent = Some(parent);
    let sel = Sel { objs: vec![id], ..Default::default() };
    bake_light(&mut s, &sel, true).unwrap();
    let shades: Vec<f32> = s.obj(id).unwrap().mesh.faces.iter().flat_map(|f| f.c.clone().unwrap()).map(|c| c[0]).collect();
    let (low, high) = shades.iter().fold((f32::MAX, f32::MIN), |(a, b), c| (a.min(*c), b.max(*c)));
    assert!((low - 0.35).abs() < 1e-4 && (high - 1.0).abs() < 1e-4, "{low} to {high}");
}
#[test]
fn a_see_through_reference_stays_see_through_when_its_opacity_changes() {
    let mut s = BuildScene::default();
    let mut shared = Shared::default();
    let px = vec![9, 9, 9, 0, 9, 9, 9, 255];
    add_reference(&mut s, &mut Sel::default(), &mut shared, "r", 2, 1, px, 0, 0.5);
    set_reference_opacity(&s, &mut shared, 1.0);
    let t = shared.textures.last().unwrap();
    assert_eq!((t.rgba[3], t.rgba[7]), (0, 255));
}
#[test]
fn a_copy_hangs_on_the_copy_of_its_parent_or_on_the_parent_itself() {
    let mut s = BuildScene::default();
    let ids: Vec<ObjId> = (0..2).map(|k| s.add_mesh_object(&format!("Box{k}"), make_box(1.0, 1.0, 1.0))).collect();
    s.obj_mut(ids[1]).unwrap().parent = Some(ids[0]);
    let step = s.grid;
    let mut sel = Sel::default();
    let both: Vec<Object> = ids.iter().map(|id| s.obj(*id).unwrap().clone()).collect();
    add_copies(&mut s, &mut sel, &both);
    let [parent, child] = sel.objs[..] else { panic!("two copies are picked") };
    assert_eq!(s.obj(child).unwrap().parent, Some(parent));
    assert_eq!((s.obj(parent).unwrap().pos, s.obj(child).unwrap().pos), ([step, 0.0, step], [0.0; 3]));
    add_copies(&mut s, &mut sel, &both[1..]);
    let alone = s.obj(sel.objs[0]).unwrap();
    assert_eq!((alone.parent, alone.pos), (Some(ids[0]), [step, 0.0, step]));
    // Pasted into another scene, where the parent is not there.
    let mut other = BuildScene::default();
    other.objects.clear();
    other.reindex();
    add_copies(&mut other, &mut sel, &both[1..]);
    assert_eq!(other.objects[0].parent, None);
}
#[test]
fn a_copy_for_another_scene_lets_go_of_this_one() {
    let mut arm = Object::new(2, "Arm", ObjKind::Mesh);
    (arm.parent, arm.cutter_target) = (Some(1), Some(1));
    arm.skin = Some(Skin { joints: vec![1, 3], ..Default::default() });
    let mut whole = arm.clone();
    whole.leave_scene(&HashSet::from([1, 2, 3]));
    assert_eq!((whole.parent, whole.cutter_target, whole.skin.is_some()), (Some(1), None, true), "its parent and bones come along");
    arm.leave_scene(&HashSet::from([2, 3]));
    assert_eq!((arm.parent, arm.skin.is_none()), (None, true), "half a skeleton is none");
}
