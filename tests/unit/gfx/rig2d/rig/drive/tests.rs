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
    let g = |name: &str, parent: Option<usize>, kids: Vec<usize>| Node {
        name: name.into(),
        parent,
        hidden: false,
        xf: Xf::default(),
        kind: Kind::Group { children: kids },
    };
    d.nodes = vec![
        g("sw", None, vec![1, 2, 3]),
        g("a", Some(0), vec![]),
        g("b", Some(0), vec![]),
        g("c", Some(0), vec![]),
        g("plain", None, vec![]),
    ];
    d.roots = vec![0, 4];
    d.bones.push(Bone {
        id: 1,
        name: "root".into(),
        parent: None,
        x: 0.0,
        y: 0.0,
        rot: 0.0,
        sx: 1.0,
        sy: 1.0,
        len: 10.0,
        phys: Default::default(),
    });
    d
}
#[test]
fn step_sampling_holds_and_defaults_before_first_key() {
    let k = vec![Key::new(1.0, 0.0, Ease::Step), Key::new(2.0, 1.0, Ease::Step)];
    assert_eq!(step_value(&k, 0.5), None);
    assert_eq!(step_value(&k, 1.0), Some(0.0));
    assert_eq!(step_value(&k, 1.99), Some(0.0));
    assert_eq!(step_value(&k, 2.0), Some(1.0));
    assert_eq!(step_value(&k, 9.0), Some(1.0));
    assert_eq!(step_value(&[], 1.0), None);
}
#[test]
fn visibility_key_hides_in_pose_and_old_tracks_load() {
    let mut d = doc();
    let mut a = Anim::new(1, "a");
    set_step_key(&mut a.nodes.entry(4).or_default().vis, 1.0, 0.0);
    d.anims.push(a);
    let a = d.anims[0].clone();
    assert!(!d.eval_pose(Some(&a), 0.5).nodes[4].hidden, "before the key: base visibility");
    assert!(d.eval_pose(Some(&a), 1.0).nodes[4].hidden && d.eval_pose(Some(&a), 1.5).nodes[4].hidden);
    d.nodes[4].hidden = true;
    assert!(d.eval_pose(Some(&a), 0.5).nodes[4].hidden, "base hidden shows before the key");
    let tr: Track = serde_json::from_str(r#"{"x":[],"y":[],"rot":[],"sx":[],"sy":[],"alpha":[],"ffd":[]}"#).unwrap();
    assert!(tr.vis.is_empty() && tr.sw.is_empty() && tr.is_empty());
}
#[test]
fn switch_shows_exactly_one_option_and_keys_follow() {
    let mut d = doc();
    assert!(d.make_switch(0));
    let shown = |d: &Doc, a: Option<&Anim>, t: f32| {
        let p = d.eval_pose(a, t);
        (1..=3).filter(|i| !p.nodes[*i].hidden).collect::<Vec<_>>()
    };
    assert_eq!(shown(&d, None, 0.0), vec![1]);
    d.ext.rigx.switches.get_mut(&0).unwrap().active = 2;
    assert_eq!(shown(&d, None, 0.0), vec![3]);
    let mut a = Anim::new(1, "a");
    {
        let t = a.nodes.entry(0).or_default();
        set_step_key(&mut t.sw, 0.0, 0.0);
        set_step_key(&mut t.sw, 1.0, 1.0);
    }
    d.anims.push(a);
    let a = d.anims[0].clone();
    assert_eq!(shown(&d, Some(&a), 0.5), vec![1]);
    assert_eq!(shown(&d, Some(&a), 1.2), vec![2]);
    d.move_state(0, 1, 0);
    assert_eq!(d.ext.rigx.switches[&0].states, vec![2, 1, 3]);
    let a = d.anims[0].clone();
    assert_eq!(shown(&d, Some(&a), 1.2), vec![2]);
    assert_eq!(shown(&d, Some(&a), 0.5), vec![1]);
    d.nodes[0].hidden = true;
    assert!(shown(&d, None, 0.0).is_empty());
    d.nodes[0].hidden = false;
    d.nodes.push(Node { name: "d".into(), parent: Some(0), hidden: false, xf: Xf::default(), kind: Kind::Group { children: vec![] } });
    if let Kind::Group { children } = &mut d.nodes[0].kind {
        children.push(5);
    }
    assert!(d.sync_switches());
    assert_eq!(d.ext.rigx.switches[&0].states, vec![2, 1, 3, 5]);
    assert!(!d.sync_switches());
}
#[test]
fn bracket_and_1d_blend_with_missing_neutral() {
    assert_eq!(bracket(&[0.0, 0.5, 1.0], -1.0), (0, 0, 0.0));
    assert_eq!(bracket(&[0.0, 0.5, 1.0], 2.0), (2, 2, 0.0));
    let (a, b, u) = bracket(&[0.0, 0.5, 1.0], 0.75);
    assert_eq!((a, b), (1, 2));
    assert!((u - 0.5).abs() < 1e-6);
    let mut dr = Drive::new(1, "m", false, 0.0, 0.0, 1.0);
    dr.bind_mut(&Prop::Node { id: 4, ch: Chan::X }).set_pt(1, 0, vec![10.0]);
    assert_eq!(dr.kx, vec![0.0, 1.0]);
    let b = &dr.binds[0];
    assert_eq!(b.eval(&dr, 0.0, 0.0), None);
    assert!((b.eval(&dr, 0.25, 0.0).unwrap()[0] - 2.5).abs() < 1e-5);
    assert!((b.eval(&dr, 1.0, 0.0).unwrap()[0] - 10.0).abs() < 1e-5);
    let mut bz = b.clone();
    bz.interp = Interp::Bezier;
    assert!((bz.eval(&dr, 0.5, 0.0).unwrap()[0] - 5.0).abs() < 1e-5);
    assert!(bz.eval(&dr, 0.25, 0.0).unwrap()[0] < 2.5);
}
#[test]
fn bilinear_keyforms_on_a_3x3_grid() {
    let mut dr = Drive::new(1, "head", true, -1.0, 0.0, 1.0);
    assert_eq!((dr.kx.len(), dr.ky.len()), (3, 3));
    let p = Prop::Node { id: 4, ch: Chan::Rot };
    let b = dr.bind_mut(&p);
    b.set_pt(2, 2, vec![8.0]);
    b.set_pt(0, 0, vec![-8.0]);
    b.set_pt(2, 0, vec![4.0]);
    let b = dr.binds[0].clone();
    let at = |x: f32, y: f32| b.eval(&dr, x, y).map_or(0.0, |v| v[0]);
    assert!(
        (at(1.0, 1.0) - 8.0).abs() < 1e-5
            && (at(-1.0, -1.0) + 8.0).abs() < 1e-5
            && (at(1.0, -1.0) - 4.0).abs() < 1e-5
            && at(0.0, 0.0).abs() < 1e-5
    );
    assert!((at(0.5, 0.5) - 2.0).abs() < 1e-5, "bilinear: only the (1,1) corner of cell [0..1]^2 is 8 -> 8 * 0.25");
    assert!((at(1.0, 0.0) - 0.0).abs() < 1e-5);
    assert!((at(1.0, -0.5) - 2.0).abs() < 1e-5, "edge between (2,0)=4 and (2,1)=0 at 50%");
}
#[test]
fn key_positions_keep_binding_cells_valid() {
    let mut dr = Drive::new(1, "m", false, 0.0, 0.0, 1.0);
    dr.bind_mut(&Prop::Node { id: 4, ch: Chan::X }).set_pt(1, 0, vec![10.0]);
    assert_eq!(dr.add_key_pos(0, 0.5), 1);
    assert_eq!(dr.kx, vec![0.0, 0.5, 1.0]);
    assert_eq!(dr.binds[0].pts[0].i, 2);
    assert_eq!(dr.add_key_pos(0, 0.5), 1);
    assert!((dr.binds[0].eval(&dr, 1.0, 0.0).unwrap()[0] - 10.0).abs() < 1e-5);
    dr.remove_key_pos(0, 0);
    assert_eq!(dr.binds[0].pts[0].i, 1);
    dr.remove_key_pos(0, 1);
    assert!(dr.binds[0].pts.is_empty());
}
#[test]
fn drive_deltas_compose_with_animation_and_bones() {
    let mut d = doc();
    let mut dr = Drive::new(1, "m", false, 0.0, 0.0, 1.0);
    dr.value = [1.0, 0.0];
    dr.bind_mut(&Prop::Node { id: 4, ch: Chan::X }).set_pt(1, 0, vec![10.0]);
    dr.bind_mut(&Prop::Bone { id: 1, ch: Chan::Rot }).set_pt(1, 0, vec![30.0]);
    dr.bind_mut(&Prop::Visible(4)).set_pt(1, 0, vec![0.0]);
    d.ext.rigx.drives.push(dr);
    d.nodes[4].xf.x = 5.0;
    let rest = d.eval_pose(None, 0.0);
    assert_eq!(rest.nodes[4].xf.x, 5.0, "the rest pose is undriven");
    assert!(!rest.nodes[4].hidden);
    let p = d.eval_pose(None, 0.3);
    assert_eq!(p.nodes[4].xf.x, 15.0);
    assert!((p.bones[&1].rot - 30.0).abs() < 1e-4);
    assert!(p.nodes[4].hidden, "visibility binding is absolute");
    let mut a = Anim::new(1, "a");
    set_key(&mut a.nodes.entry(4).or_default().x, 0.0, 100.0);
    d.anims.push(a);
    let a = d.anims[0].clone();
    assert_eq!(d.eval_pose(Some(&a), 0.5).nodes[4].xf.x, 110.0, "additive on top of keys");
    let mut a2 = a.clone();
    a2.params.insert(param_name(1, 0), vec![Key::new(0.0, 0.0, Ease::Linear), Key::new(1.0, 1.0, Ease::Linear)]);
    assert!((d.eval_pose(Some(&a2), 0.5).nodes[4].xf.x - 105.0).abs() < 1e-3);
    set_skip(Some(1));
    assert_eq!(d.eval_pose(None, 0.3).nodes[4].xf.x, 5.0);
    set_skip(None);
}
#[test]
fn neutral_snapshot_records_and_restores_deltas() {
    let mut d = doc();
    d.make_switch(0);
    let n = Neutral::capture(&d);
    d.nodes[4].xf.rot = 12.0;
    d.nodes[1].hidden = true;
    d.bones[0].x = 3.0;
    d.ext.rigx.switches.get_mut(&0).unwrap().active = 2;
    let all = n.deltas(&d, None);
    assert!(all.contains(&(Prop::Node { id: 4, ch: Chan::Rot }, vec![12.0])));
    assert!(all.contains(&(Prop::Switch(0), vec![2.0])));
    assert!(all.contains(&(Prop::Visible(1), vec![0.0])));
    assert!(all.iter().any(|(p, _)| matches!(p, Prop::Bone { id: 1, ch: Chan::X })));
    let one = n.deltas(&d, Some(Only::Node(4)));
    assert_eq!(one.len(), 1);
    let mut dr = Drive::new(7, "x", false, 0.0, 0.0, 1.0);
    assert_eq!(dr.record(1, 0, all, &|_| true), 4 + 0);
    assert_eq!(dr.binds.len(), 4);
    n.restore(&mut d);
    assert_eq!(d.nodes[4].xf.rot, 0.0);
    assert!(!d.nodes[1].hidden && d.bones[0].x == 0.0 && d.ext.rigx.switches[&0].active == 0);
    assert!(n.deltas(&d, None).is_empty());
    assert_eq!(dr.record(1, 0, vec![], &|_| true), 0);
    assert!(dr.binds.is_empty());
    d.ext.rigx.drives.push(dr);
}
#[test]
fn letting_go_of_a_pose_keeps_what_was_added_since() {
    use crate::screenfx::{FxStack, rigdoc::EffectLayer};
    let mut d = doc();
    let mut look = FxStack::new("look");
    look.add("vignette");
    d.fx.layer_stacks.insert(4, look.clone());
    let n = Neutral::capture(&d);
    d.nodes[4].xf.x = 9.0;
    d.nodes[1].xf.x = 9.0;
    d.nodes[1].parent = Some(4);
    if let Some(s) = d.fx.layer_stacks.get_mut(&4) {
        s.items[0].amount = 0.2;
        s.add("grain");
    }
    d.nodes.push(Node { name: "new".into(), parent: None, hidden: false, xf: Xf::default(), kind: Kind::Group { children: vec![] } });
    d.roots.push(5);
    d.nodes[5].xf.x = 7.0;
    d.fx.effect_layers.insert(5, EffectLayer { stack: look, alpha_mask: false });
    n.restore_pose(&mut d);
    assert_eq!(d.nodes[4].xf.x, 0.0, "the posed layer is back");
    assert_eq!(d.nodes[5].xf.x, 7.0, "the new layer stays where it is");
    assert_eq!(d.nodes[1].xf.x, 9.0, "a place measured from another parent is not mixed up");
    assert!(d.fx.effect_layers.contains_key(&5));
    let items = &d.fx.layer_stacks[&4].items;
    assert_eq!((items.len(), items[0].amount), (2, 1.0));
}
#[test]
fn serde_defaults_and_presets() {
    let r: RigX = serde_json::from_str("{}").unwrap();
    assert!(r.is_empty());
    let d: Drive = serde_json::from_str(r#"{"id":3,"name":"x"}"#).unwrap();
    assert_eq!(d.kx.len(), 2);
    let mut doc = doc();
    let id = preset(&mut doc, "Head turn 2D", Some(4));
    let d = doc.ext.rigx.drive(id).unwrap();
    assert!(d.two_d && d.binds.len() == 3 && d.anchor == Some(4));
    let s = serde_json::to_string(&doc.ext.rigx).unwrap();
    let back: RigX = serde_json::from_str(&s).unwrap();
    assert_eq!(back, doc.ext.rigx);
    doc.make_switch(0);
    let id = preset(&mut doc, "Mouth open", Some(0));
    assert_eq!(doc.ext.rigx.drive(id).unwrap().kx.len(), 3);
    let id = preset(&mut doc, "Blink", Some(0));
    assert!(matches!(doc.ext.rigx.drive(id).unwrap().binds[0].prop, Prop::Switch(0)));
}
