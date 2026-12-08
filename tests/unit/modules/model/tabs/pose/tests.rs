use super::*;
#[test]
fn stage_renders_poses_and_reaches() {
    let sc = Scene::new(0);
    let (px, ids) = render(&sc, &[], 320, 200, None, 0);
    assert_eq!(px.len(), 320 * 200 * 4);
    assert!(ids.iter().any(|i| *i >> 5 == 1), "mannequin not visible");
    let wood = mannequin(0.0, 0.0);
    let m = &wood;
    assert!(lowest(m).abs() < 1e-3);
    let w = fk(m);
    let top = w[4].transform_point3(Vec3::new(0.0, 0.21, 0.012)).y;
    assert!((1.65..1.85).contains(&top), "{top}");
    let mut p = m.clone();
    let target = Vec3::new(0.15, 1.3, 0.35);
    reach(&mut p, 7, target);
    let w = fk(&p);
    assert!((joint_pos(&w, 7) - target).length() < 0.02, "{:?}", joint_pos(&w, 7));
    let mut s = m.clone();
    apply_preset(&mut s, 6);
    let w = fk(&s);
    let hip = joint_pos(&w, 0).y;
    assert!((0.4..0.65).contains(&hip), "{hip}");
    assert!(lowest(&s).abs() < 0.01);
    let mut a = m.clone();
    apply_preset(&mut a, 4);
    let b = a.pose.clone();
    mirror(&mut a);
    assert_ne!(a.pose, b);
    mirror(&mut a);
    assert_eq!(a.pose, b);
    let mut f = m.clone();
    let w = fk(&f);
    let o = joint_pos(&w, 6);
    let tip = w[6].transform_point3(Vec3::new(0.0, -0.26, 0.0));
    aim(&mut f, 6, tip - o, Vec3::new(0.0, 0.0, 1.0));
    let w = fk(&f);
    let t2 = w[6].transform_point3(Vec3::new(0.0, -0.26, 0.0));
    assert!((t2 - o).normalize().z > 0.99);
    for set in 0..4 {
        let mut s = Scene::new(set);
        s.style = 1;
        for k in 1..12 {
            s.props.push(Prop { kind: k, pos: [k as f32 * 0.3 - 1.5, 0.0, -1.0], ..Prop::default() });
        }
        let (px, _) = render(&s, &[], 160, 100, Some(0), 33);
        assert!(px.chunks(4).all(|c| c[0] == c[1] && c[1] == c[2] || c[0] == 255 && c[1] == 166));
    }
}
#[test]
fn human_bodies_load_pose_and_reach() {
    for f in 1..5u8 {
        let h = human(f).expect("body loads");
        assert!(h.v.len() > 5000 && (1.5..1.9).contains(&h.h), "{f}: {} {}", h.v.len(), h.h);
        assert!(h.w.iter().all(|w| (w.iter().map(|q| q.1).sum::<f32>() - 1.0).abs() < 1e-3));
        let p = figure_prop(f, 0.0, 0.0);
        assert!(lowest(&p).abs() < 0.01);
        let (v, _) = skin(&p, h);
        let top = v.iter().fold(f32::MIN, |m, q| m.max(q.y));
        assert!((top - h.h).abs() < 0.08, "{f}: top {top}");
        let w = fk(&p);
        assert!(joint_pos(&w, 7).x.abs() < 0.3 * h.h, "{f}: wrist {:?}", joint_pos(&w, 7));
        let mut r = p.clone();
        let target = joint_pos(&w, 2) + Vec3::new(0.1, 0.1, 0.35);
        reach(&mut r, 7, target);
        assert!((joint_pos(&fk(&r), 7) - target).length() < 0.03);
        let sc = Scene { props: vec![p], ..Scene::new(0) };
        let (_, ids) = render(&sc, &[], 200, 260, None, 0);
        assert!(ids.iter().any(|i| *i >> 5 == 1));
    }
}

#[test]
fn a_pinned_hand_stays_put_while_the_body_moves() {
    let mut p = Prop { kind: 0, ..Default::default() };
    for (j, e) in preset(1) {
        p.pose.resize(17, [0.0; 3]);
        p.pose[j] = e;
    }
    pin(&mut p, 7);
    let target = Vec3::from_array(p.pins[0].1);
    p.pose[1] = [12.0, 0.0, 0.0];
    let drifted = joint_pos(&fk(&p), 7).distance(target);
    assert!(hold_pins(&mut p));
    let held = joint_pos(&fk(&p), 7).distance(target);
    assert!(drifted > 0.02 && held < drifted * 0.2, "{drifted} {held}");
}

#[test]
fn moving_a_joint_marker_rebuilds_a_skeleton_that_still_loads_and_follows_it() {
    let human = figures::human(1).expect("the built-in figures load in tests");
    let rig = fit_rig(human.v.clone(), human.t.clone(), vec![[200, 160, 140]; human.t.len()], "marked".into())
        .expect("a standing figure can be fitted");
    let mut wanted = rig.clone();
    wanted.p[6][1] += 0.04;
    wanted.p[9] = [-wanted.p[6][0], wanted.p[6][1], wanted.p[6][2]];
    let made = refit(&wanted).expect("rebuilt");
    assert_eq!(made.p[6], wanted.p[6]);
    assert_eq!(made.ends[5], wanted.p[6], "the upper arm ends at the elbow marker");
    assert!(made.w != rig.w, "weights follow the new joints");
    assert!(made.w.iter().all(|w| (w.iter().map(|q| q.1).sum::<f32>() - 1.0).abs() < 0.01));
    assert!(register(&made).is_some());
}
