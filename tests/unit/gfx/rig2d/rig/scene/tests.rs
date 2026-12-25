use super::*;
use crate::gfx::rig2d::doc::{Kind, Node};
fn doc() -> Doc {
    let mut d = Doc {
        pictures: Default::default(),
        width: 100,
        height: 100,
        nodes: vec![],
        roots: vec![],
        notes: vec![],
        bones: vec![],
        anims: vec![],
        next_id: 100,
        ext: Default::default(),
        fx: Default::default(),
    };
    d.bones = vec![Bone {
        id: 1,
        name: "b".into(),
        parent: None,
        x: 100.0,
        y: 0.0,
        rot: 0.0,
        sx: 1.0,
        sy: 1.0,
        len: 50.0,
        phys: Default::default(),
    }];
    d.nodes.push(Node {
        name: "g".into(),
        parent: None,
        hidden: false,
        xf: Xf { x: 130.0, y: 20.0, ..Default::default() },
        kind: Kind::Group { children: vec![] },
    });
    d.roots.push(0);
    let mut a = Anim::new(5, "a");
    a.length = 2.0;
    a.bones.entry(1).or_default().rot = vec![Key::new(0.0, 0.0, Ease::Linear), Key::new(2.0, 90.0, Ease::Linear)];
    d.anims.push(a);
    d
}
#[test]
fn attach_keeps_rest_position_and_follows_the_bone() {
    let mut d = doc();
    let before = d.eval_pose(None, 0.0).nodes[0].world;
    let (n, skipped) = d.set_attach(&[0], Some(Attach { bone: 1, ..Default::default() }));
    assert_eq!((n, skipped.len()), (1, 0));
    let a = d.eval_pose(None, 0.0).nodes[0].world;
    for i in 0..6 {
        assert!((a[i] - before[i]).abs() < 1e-3, "rest pose unchanged: {a:?} vs {before:?}");
    }
    let p = d.eval_pose(Some(&d.anims[0].clone()), 2.0).nodes[0].world;
    assert!((p[4] - 80.0).abs() < 1e-2 && (p[5] - 30.0).abs() < 1e-2, "{p:?}");
    d.set_attach(&[0], None);
    let b = d.eval_pose(None, 0.0).nodes[0].world;
    for i in 0..6 {
        assert!((b[i] - before[i]).abs() < 1e-3);
    }
    assert!(d.ext.scene.attach.is_empty());
}
#[test]
fn rotation_and_scale_toggles() {
    let mut d = doc();
    d.set_attach(&[0], Some(Attach { bone: 1, rot: false, scale: true }));
    let p = d.eval_pose(Some(&d.anims[0].clone()), 2.0).nodes[0].world;
    assert!((p[4] - 130.0).abs() < 1e-2 && (p[5] - 20.0).abs() < 1e-2, "no rotation: node only translates with the bone head: {p:?}");
    assert!((p[0] - 1.0).abs() < 1e-3 && p[1].abs() < 1e-3, "orientation stays upright");
}
#[test]
fn scene_roundtrips_through_json() {
    let mut s = Scene::default();
    s.attach.insert(3, Attach { bone: 7, rot: false, scale: true });
    s.env.strength = 42.0;
    s.cameras.insert(
        5,
        Cam { w: 1080, h: 1920, shake: 3.0, follow: Follow { target: Some(FTarget::Bone(2)), damping: 0.7 }, ..Default::default() },
    );
    s.active_cam = Some(5);
    let j = serde_json::to_string(&s).unwrap();
    let b: Scene = serde_json::from_str(&j).unwrap();
    assert_eq!(s, b);
}
#[test]
fn old_scene_json_loads() {
    let s: Scene = serde_json::from_str("{}").unwrap();
    assert!(s.cam_export && s.env.on && s.attach.is_empty());
    let e: Env = serde_json::from_str(r#"{"strength":5}"#).unwrap();
    assert_eq!(e.strength, 5.0);
    assert_eq!(e.gravity_mul, 1.0);
}
#[test]
fn env_keys_override_and_wind_is_periodic() {
    let mut e = Env::default();
    e.strength = 10.0;
    let mut a = Anim::new(1, "x");
    a.length = 2.0;
    a.params.insert("env:strength".into(), vec![Key::new(0.0, 0.0, Ease::Linear), Key::new(2.0, 100.0, Ease::Linear)]);
    assert!((e.at(Some(&a), 1.0).strength - 50.0).abs() < 1e-3 && (e.at(None, 1.0).strength - 10.0).abs() < 1e-6);
    e.gust = 1.0;
    assert!((e.wind_amp(0.3, Some(2.0)) - e.wind_amp(2.3, Some(2.0))).abs() < 1e-3, "periodic over the loop incl. gust spikes");
    let (w, g) = e.forces(0.0, 0.5, None, 1.0);
    assert!(w.is_finite() && g == 0.0);
    e.on = false;
    assert_eq!(e.forces(0.0, 0.5, None, 1.0), (0.0, 0.0));
}
#[test]
fn camera_maps_frame_to_output_and_shake_is_periodic() {
    let v = CamView { world: trs(10.0, 20.0, 0.0, 1.0, 1.0), w: 200.0, h: 100.0, res: (200, 100) };
    let c = v.to_px([10.0, 20.0], 200.0);
    assert!((c[0] - 100.0).abs() < 1e-3 && (c[1] - 50.0).abs() < 1e-3);
    let tl = v.to_px([-90.0, 70.0], 400.0);
    assert!(tl[0].abs() < 1e-3 && tl[1].abs() < 1e-3, "top-left corner of the frame is pixel (0,0): {tl:?}");
    let r = CamView { world: trs(0.0, 0.0, 90.0, 1.0, 1.0), w: 200.0, h: 100.0, res: (200, 100) };
    let p = r.to_px([0.0, 100.0], 200.0);
    assert!(
        (p[0] - 200.0).abs() < 1e-2 && (p[1] - 50.0).abs() < 1e-2,
        "a camera turned 90 degrees counter-clockwise sees world-up on its right edge: {p:?}"
    );
    let cam = Cam { shake: 5.0, shake_rot: 2.0, ..Default::default() };
    let (a, b) = (cam.shake_at(0.4, Some(3.0)), cam.shake_at(3.4, Some(3.0)));
    for i in 0..3 {
        assert!((a[i] - b[i]).abs() < 1e-3);
    }
    assert_eq!(Cam::default().shake_at(1.0, None), [0.0; 3]);
}
#[test]
fn camera_follow_tracks_and_damping_lags() {
    let mut d = doc();
    d.nodes.push(Node { name: "cam".into(), parent: None, hidden: false, xf: Xf::default(), kind: Kind::Group { children: vec![] } });
    d.roots.push(1);
    d.nodes.push(Node { name: "t".into(), parent: None, hidden: false, xf: Xf::default(), kind: Kind::Group { children: vec![] } });
    d.roots.push(2);
    d.anims[0].nodes.entry(2).or_default().x = vec![Key::new(0.0, 0.0, Ease::Linear), Key::new(2.0, 200.0, Ease::Linear)];
    let a = d.anims[0].clone();
    d.ext.scene.cameras.insert(1, Cam { follow: Follow { target: Some(FTarget::Node(2)), damping: 0.0 }, ..Default::default() });
    let p = d.eval_pose(Some(&a), 1.0).nodes[1].world;
    assert!((p[4] - 100.0).abs() < 1e-2, "rigid follow: {p:?}");
    d.ext.scene.cameras.get_mut(&1).unwrap().follow.damping = 0.5;
    clear_follow();
    let q = d.eval_pose(Some(&a), 1.0).nodes[1].world;
    assert!(q[4] < 99.0 && q[4] > 40.0, "damped follow lags behind: {q:?}");
    let v = d.camera_view(1, Some(&a), 1.0).unwrap();
    assert!((v.w - 1920.0).abs() < 1e-3);
}
