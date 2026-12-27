use super::*;
fn anim() -> Anim {
    let mut a = Anim::new(1, "a");
    a.length = 3.0;
    let tr = a.bones.entry(5).or_default();
    tr.rot = vec![Key::new(0.0, 0.0, Ease::In), Key::new(1.0, 10.0, Ease::Smooth), Key::new(2.0, 30.0, Ease::Linear)];
    tr.x = vec![Key::new(0.5, 1.0, Ease::Linear)];
    a
}
#[test]
fn select_all_and_move_together() {
    let mut a = anim();
    let mut sel = select_all(&a, &[Target::Bone(5)]);
    assert_eq!(sel.len(), 4);
    let d = move_keys(&mut a, &mut sel, 0.5);
    assert!((d - 0.5).abs() < 1e-6);
    assert!(sel.iter().all(|s| has_key(&a, s)));
    let tr = &a.bones[&5];
    assert_eq!(tr.rot.iter().map(|k| tq(k.t)).collect::<Vec<_>>(), vec![5000, 15000, 25000]);
    let d2 = move_keys(&mut a, &mut sel, -5.0);
    assert!((d2 + 0.5).abs() < 1e-3, "clamped at the clip start, got {d2}");
    assert!(a.bones[&5].rot[0].t.abs() < 1e-6);
    assert_eq!(delete_keys(&mut a, &sel), 4);
    assert_eq!(count_keys(&a), 0);
}
#[test]
fn pingpong_mirrors_without_duplicating_last() {
    let mut a = anim();
    let n = loop_pingpong(&mut a, &[Target::Bone(5)]);
    assert_eq!(n, 2 + 0);
    let r = &a.bones[&5].rot;
    assert_eq!(r.len(), 5);
    assert_eq!(r.iter().map(|k| k.v).collect::<Vec<_>>(), vec![0.0, 10.0, 30.0, 10.0, 0.0]);
    assert_eq!(r.iter().map(|k| tq(k.t)).collect::<Vec<_>>(), vec![0, 10000, 20000, 30000, 40000]);
    assert!((a.length - 4.0).abs() < 1e-6, "clip grows");
    assert_eq!(r[2].e, Ease::Smooth, "reversed Smooth stays Smooth");
    assert_eq!(r[3].e, Ease::Out, "mirrored In segment becomes Out");
}
#[test]
fn loop_first_appends_copy_at_end_or_playhead() {
    let mut a = anim();
    loop_first(&mut a, &[Target::Bone(5)], 3.0);
    let r = &a.bones[&5].rot;
    assert_eq!(r.last().unwrap().t, 3.0);
    assert_eq!(r.last().unwrap().v, 0.0);
    let mut b = anim();
    loop_first(&mut b, &[Target::Bone(5)], 2.5);
    assert_eq!(b.bones[&5].rot.len(), 4);
    assert_eq!(b.bones[&5].x.len(), 2);
}
#[test]
fn copy_paste_and_scale() {
    let mut a = anim();
    let sel = select_all(&a, &[Target::Bone(5)]);
    let clip = copy_keys(&a, &sel);
    assert!(clip.iter().map(|c| c.dt).fold(f32::MAX, f32::min).abs() < 1e-6);
    let new = paste_keys(&mut a, &clip, Some(Target::Bone(9)), 1.0);
    assert_eq!(new.len(), 4);
    assert_eq!(a.bones[&9].rot.len(), 3);
    assert!((a.bones[&9].rot[2].t - 3.0).abs() < 1e-5);
    let mut s2 = select_all(&a, &[Target::Bone(5)]);
    scale_keys(&mut a, &mut s2, 2.0, 0.0);
    assert!((a.bones[&5].rot[2].t - 4.0).abs() < 1e-5 && a.length >= 4.0);
}
#[test]
fn whole_frames_scale_with_all_that_is_on_them() {
    let mut a = anim();
    a.nodes.entry(4).or_default().vis = vec![Key::new(0.0, 1.0, Ease::Step), Key::new(1.0, 0.0, Ease::Step)];
    a.params.insert("p".into(), vec![Key::new(2.0, 5.0, Ease::Linear)]);
    let mut frames = vec![10000, 20000];
    scale_extras(&mut a, &mut frames, 2.0, 1.0);
    assert_eq!(frames, [10000, 30000]);
    assert_eq!(a.nodes[&4].vis.iter().map(|k| tq(k.t)).collect::<Vec<_>>(), [0, 10000]);
    assert_eq!(tq(a.params["p"][0].t), 30000);
}
