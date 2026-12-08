use super::*;
fn arm() -> (BuildScene, ObjId, ObjId) {
    let mut s = BuildScene::default();
    let upper = s.add_object("upper", ObjKind::Bone);
    s.obj_mut(upper).unwrap().length = 1.0;
    let lower = s.add_object("lower", ObjKind::Bone);
    {
        let o = s.obj_mut(lower).unwrap();
        o.length = 1.0;
        o.parent = Some(upper);
        o.pos = [0.0, 1.0, 0.0];
    }
    s.touch();
    (s, upper, lower)
}
#[test]
fn dragging_a_hand_bends_the_arm_to_reach_it() {
    for target in [Vec3::new(1.0, 1.0, 0.0), Vec3::new(0.3, 1.2, 0.4), Vec3::new(0.0, 1.4, 0.0), Vec3::new(-0.8, -0.6, 0.2)] {
        let (mut s, upper, lower) = arm();
        assert_eq!(reach(&mut s, lower, target, 2), vec![lower, upper]);
        assert!(tail(&s, lower).distance(target) < 0.01, "reaches {target}: ends at {}", tail(&s, lower));
        assert!(s.world_of(upper).transform_point3(Vec3::ZERO).length() < 1e-4, "the shoulder stays");
        let elbow = s.world_of(lower).transform_point3(Vec3::ZERO);
        assert!((elbow.length() - 1.0).abs() < 1e-3 && (elbow.distance(tail(&s, lower)) - 1.0).abs() < 1e-3, "bones keep their length");
    }
}
#[test]
fn out_of_reach_points_straight_at_it_and_a_chain_of_one_only_turns_itself() {
    let (mut s, upper, lower) = arm();
    reach(&mut s, lower, Vec3::new(5.0, 0.0, 0.0), 2);
    assert!(tail(&s, lower).distance(Vec3::new(2.0, 0.0, 0.0)) < 0.02, "{}", tail(&s, lower));
    let (mut s, _, lower2) = arm();
    assert_eq!(reach(&mut s, lower2, Vec3::new(1.0, 1.0, 0.0), 1), vec![lower2]);
    assert!(tail(&s, lower2).distance(Vec3::new(1.0, 1.0, 0.0)) < 1e-3);
    assert_eq!(chain(&s, lower, 8).len(), 2);
    let _ = upper;
}
#[test]
fn a_three_bone_tail_reaches_and_the_elbow_keeps_bending_the_same_way() {
    let (mut s, _, lower) = arm();
    let tip = s.add_object("tip", ObjKind::Bone);
    {
        let o = s.obj_mut(tip).unwrap();
        o.length = 1.0;
        o.parent = Some(lower);
        o.pos = [0.0, 1.0, 0.0];
    }
    s.touch();
    for target in [Vec3::new(1.2, 1.5, 0.0), Vec3::new(0.0, 2.2, 0.0)] {
        assert_eq!(reach(&mut s, tip, target, 3).len(), 3);
        assert!(tail(&s, tip).distance(target) < 0.05, "{target}: {}", tail(&s, tip));
    }
    let (mut s, upper, lower) = arm();
    reach(&mut s, lower, Vec3::new(0.0, 1.4, 0.0), 2);
    let side = |s: &BuildScene| head(s, lower).z.signum();
    let first = side(&s);
    for d in [1.6, 1.2, 1.8, 0.9] {
        reach(&mut s, lower, Vec3::new(0.0, d, 0.0), 2);
        assert_eq!(side(&s), first, "the elbow does not flip at {d}");
    }
    let _ = upper;
}
