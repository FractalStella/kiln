use super::*;
use std::collections::HashSet;
#[test]
fn auto_curves_pass_through_every_key_and_never_overshoot() {
    let ks =
        vec![k(0.0, 0.0, Ease::Auto), k(1.0, 1.0, Ease::Auto), k(2.0, 4.0, Ease::Auto), k(3.0, 4.0, Ease::Auto), k(4.0, 0.0, Ease::Auto)];
    let x = |t: f32| sample_keys(&ks, t, false).unwrap()[0];
    for key in &ks {
        assert!((x(key.t) - key.v[0]).abs() < 1e-5);
    }
    for step in 0..=400 {
        let t = step as f32 / 100.0;
        assert!((-1e-4..=4.0001).contains(&x(t)), "no overshoot at {t}: {}", x(t));
    }
    assert!((x(2.5) - 4.0).abs() < 1e-5, "a held pose stays held");
    let rise: Vec<f32> = (0..=200).map(|i| x(i as f32 / 100.0)).collect();
    assert!(rise.windows(2).all(|w| w[1] >= w[0] - 1e-5), "a rising run only rises");
    let (before, after) = (x(0.99), x(1.01));
    assert!(((x(1.0) - before) - (after - x(1.0))).abs() < 0.002, "no corner where the motion carries through");
    let turn = vec![k(0.0, 3.0, Ease::Auto), k(1.0, -3.0, Ease::Auto)];
    let mid = sample_keys(&turn, 0.5, true).unwrap()[0];
    assert!(mid.abs() > 3.0, "turns the short way: {mid}");
}
fn k(t: f32, x: f32, e: Ease) -> Key {
    Key { t, v: [x, 0.0, 0.0], e, b: None }
}
#[test]
fn linear_and_clamp() {
    let ks = vec![k(0.0, 0.0, Ease::Linear), k(1.0, 10.0, Ease::Linear)];
    assert_eq!(sample_keys(&ks, -1.0, false).unwrap()[0], 0.0);
    assert_eq!(sample_keys(&ks, 5.0, false).unwrap()[0], 10.0);
    assert!((sample_keys(&ks, 0.25, false).unwrap()[0] - 2.5).abs() < 1e-5);
    assert!(sample_keys(&[], 0.0, false).is_none());
}
#[test]
fn ease_and_step() {
    let ks = vec![k(0.0, 0.0, Ease::In), k(1.0, 10.0, Ease::Step), k(2.0, 20.0, Ease::Linear)];
    assert!((sample_keys(&ks, 0.5, false).unwrap()[0] - 2.5).abs() < 1e-5);
    assert_eq!(sample_keys(&ks, 1.9, false).unwrap()[0], 10.0);
}
#[test]
fn rotation_slerps_through_quaternions() {
    let a = Key { t: 0.0, v: [0.0, 0.0, 0.0], e: Ease::Linear, b: None };
    let b = Key { t: 1.0, v: [0.0, 1.6, 0.0], e: Ease::Linear, b: None };
    let m = sample_keys(&[a, b], 0.5, true).unwrap();
    assert!((m[1] - 0.8).abs() < 1e-4, "{m:?}");
}
#[test]
fn set_key_sorted_overwrite() {
    let mut v = vec![];
    set_key(&mut v, 1.0, [1.0; 3], None);
    set_key(&mut v, 0.5, [2.0; 3], None);
    set_key(&mut v, 1.00001, [3.0; 3], Some(Ease::Out));
    assert_eq!(v.len(), 2);
    assert_eq!(v[0].t, 0.5);
    assert_eq!(v[1].v, [3.0; 3]);
    assert_eq!(v[1].e, Ease::Out);
}
#[test]
fn loop_advance() {
    let mut a = Anim::new(1, "x");
    a.length = 2.0;
    let (t, p) = a.advance(1.9, 0.3);
    assert!(p && (t - 0.2).abs() < 1e-5);
    a.looped = false;
    let (t, p) = a.advance(1.9, 0.3);
    assert!(!p && t == 2.0);
}
#[test]
fn export_name_suffix() {
    let mut a = Anim::new(1, "Walk Cycle");
    assert_eq!(a.export_name(), "Walk_Cycle-loop");
    a.name = "run_loop".into();
    assert_eq!(a.export_name(), "run_loop");
    a.looped = false;
    a.name = "idle".into();
    assert_eq!(a.export_name(), "idle");
}
#[test]
fn copy_paste_move_delete() {
    let mut a = Anim::new(1, "c");
    let tr = a.tracks.entry(7).or_default();
    set_key(&mut tr.pos, 0.5, [1.0; 3], None);
    set_key(&mut tr.pos, 1.0, [2.0; 3], Some(Ease::Smooth));
    let sel: HashSet<KeyId> = [KeyId { obj: 7, chan: Chan::Pos, ms: 500 }, KeyId { obj: 7, chan: Chan::Pos, ms: 1000 }].into();
    let clip = a.copy_keys(&sel);
    assert_eq!(clip.len(), 2);
    assert!(clip.iter().any(|c| c.dt == 0.0));
    a.length = 4.0;
    let ids = a.paste_keys(&clip, 2.0, Some(9));
    assert_eq!(ids.len(), 2);
    let t9 = &a.tracks[&9].pos;
    assert!((t9[0].t - 2.0).abs() < 1e-4 && (t9[1].t - 2.5).abs() < 1e-4 && t9[1].e == Ease::Smooth);
    let moved = a.move_keys(&sel, 0.25);
    assert_eq!(moved.len(), 2);
    assert!((a.tracks[&7].pos[0].t - 0.75).abs() < 1e-5);
    a.delete_keys(&moved);
    assert!(!a.tracks.contains_key(&7));
    let kt = a.key_times();
    assert!(kt.len() == 2 && (kt[0] - 2.0).abs() < 1e-4 && (kt[1] - 2.5).abs() < 1e-4);
}
#[test]
fn serde_roundtrip() {
    let mut a = Anim::new(3, "w");
    set_key(&mut a.tracks.entry(2).or_default().morph.entry("smile".into()).or_default(), 0.0, [0.5, 0.0, 0.0], None);
    let j = serde_json::to_string(&a).unwrap();
    let b: Anim = serde_json::from_str(&j).unwrap();
    assert_eq!(b.tracks[&2].morph["smile"][0].v[0], 0.5);
    assert_eq!(b.id, 3);
}
