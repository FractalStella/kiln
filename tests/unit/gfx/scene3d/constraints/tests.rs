use super::*;
use crate::gfx::scene3d::{model::ObjKind, rig::RigData};
fn bone(s: &mut BuildScene, name: &str, parent: Option<ObjId>, pos: [f32; 3]) -> ObjId {
    let id = s.add_object(name, ObjKind::Bone);
    let o = s.obj_mut(id).unwrap();
    o.parent = parent;
    o.pos = pos;
    o.length = 1.0;
    s.touch();
    id
}
fn give(s: &mut BuildScene, id: ObjId, c: Constraint) {
    s.obj_mut(id).unwrap().rig.get_or_insert_with(|| Box::new(RigData::default())).constraints.push(c);
    s.touch();
}
#[test]
fn ik_reaches_the_target_and_lets_go_again() {
    let mut s = BuildScene::default();
    let upper = bone(&mut s, "upper", None, [0.0; 3]);
    let lower = bone(&mut s, "lower", Some(upper), [0.0, 1.0, 0.0]);
    let hand = s.add_object("hand", ObjKind::Empty);
    s.obj_mut(hand).unwrap().pos = [1.0, 1.0, 0.0];
    s.touch();
    give(&mut s, lower, Constraint { kind: Kind::Ik, target: Some(hand), chain: 2, ..Default::default() });
    assert!(solve(&mut s));
    assert!(ik::tail(&s, lower).distance(Vec3::new(1.0, 1.0, 0.0)) < 0.02);
    assert!(!solve(&mut s), "solving again changes nothing");
    s.obj_mut(lower).unwrap().rig.as_mut().unwrap().constraints.clear();
    s.touch();
    solve(&mut s);
    assert!(ik::tail(&s, lower).distance(Vec3::new(0.0, 2.0, 0.0)) < 1e-3, "the free pose comes back");
}
#[test]
fn copy_limit_and_aim_work_without_piling_up() {
    let mut s = BuildScene::default();
    let a = bone(&mut s, "a", None, [0.0; 3]);
    let b = bone(&mut s, "b", None, [3.0, 0.0, 0.0]);
    give(&mut s, b, Constraint { kind: Kind::CopyRotation, target: Some(a), influence: 0.5, ..Default::default() });
    s.obj_mut(a).unwrap().rot = [0.0, 0.0, 1.0];
    s.touch();
    for _ in 0..5 {
        solve(&mut s);
    }
    assert!((s.obj(b).unwrap().rot[2] - 0.5).abs() < 1e-3, "{:?}", s.obj(b).unwrap().rot);
    s.obj_mut(b).unwrap().rig.as_mut().unwrap().constraints = vec![Constraint { kind: Kind::LimitRotation, ..Default::default() }];
    s.obj_mut(b).unwrap().rot = [0.0, 0.0, 2.0];
    s.touch();
    solve(&mut s);
    assert!((s.obj(b).unwrap().rot[2] - 45f32.to_radians()).abs() < 1e-3);
    s.obj_mut(b).unwrap().rig.as_mut().unwrap().constraints =
        vec![Constraint { kind: Kind::DampedTrack, target: Some(a), ..Default::default() }];
    s.touch();
    solve(&mut s);
    assert!((s.world_of(b).transform_vector3(Vec3::Y) - Vec3::NEG_X).length() < 1e-3);
}
