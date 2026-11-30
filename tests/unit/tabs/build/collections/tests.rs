use super::*;
#[test]
fn hiding_a_collection_hides_its_members_and_new_ones_follow() {
    let mut s = BuildScene::default();
    let a = s.add_mesh_object("a", emesh::make_box(1.0, 1.0, 1.0));
    let b = s.add_mesh_object("b", emesh::make_box(1.0, 1.0, 1.0));
    let c = s.new_collection("Props");
    assert_ne!(s.new_collection("Props"), c);
    assert_eq!(s.collections[1].name, "Props.001");
    s.move_to_collection(&[a], Some(c));
    s.set_collection_state(c, false, true);
    assert!(!s.obj(a).unwrap().visible && s.obj(a).unwrap().locked && s.obj(b).unwrap().visible);
    assert_eq!(s.move_to_collection(&[b], Some(c)), 1);
    assert!(!s.obj(b).unwrap().visible);
    s.delete_collection(c);
    assert_eq!(s.obj(a).unwrap().collection, None);
}
#[test]
fn an_instance_follows_its_collection_and_goes_when_its_host_goes() {
    let mut s = BuildScene::default();
    let a = s.add_mesh_object("a", emesh::make_box(1.0, 1.0, 1.0));
    s.obj_mut(a).unwrap().pos = [1.0, 0.0, 0.0];
    let c = s.new_collection("Set");
    s.move_to_collection(&[a], Some(c));
    let host = s.add_object("copy", ObjKind::Empty);
    s.obj_mut(host).unwrap().instance = Some(c);
    s.obj_mut(host).unwrap().pos = [0.0, 5.0, 0.0];
    assert!(s.sync_instances());
    assert!(!s.sync_instances(), "nothing changed");
    let child = s.objects.iter().find(|o| o.instanced_from == Some(host)).unwrap().id;
    assert!(s.world_of(child).transform_point3(Vec3::ZERO).distance(Vec3::new(1.0, 5.0, 0.0)) < 1e-4);
    s.obj_mut(a).unwrap().pos = [2.0, 0.0, 0.0];
    assert!(s.sync_instances());
    let child = s.objects.iter().find(|o| o.instanced_from == Some(host)).unwrap().id;
    assert!(s.world_of(child).transform_point3(Vec3::ZERO).distance(Vec3::new(2.0, 5.0, 0.0)) < 1e-4);
    assert_eq!(s.members(c), vec![a]);
    s.delete_objects(&[host].into());
    s.sync_instances();
    assert_eq!(s.objects.len(), 1);
}
