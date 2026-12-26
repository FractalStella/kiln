use super::*;
#[test]
fn toggle_adds_and_removes() {
    let mut v = vec![1, 2];
    assert!(toggle_in(&mut v, 3));
    assert_eq!(v, vec![1, 2, 3]);
    assert!(!toggle_in(&mut v, 2));
    assert_eq!(v, vec![1, 3]);
}
#[test]
fn range_either_direction() {
    let o = [10, 20, 30, 40, 50];
    assert_eq!(range_between(&o, 20, 40), vec![20, 30, 40]);
    assert_eq!(range_between(&o, 40, 20), vec![20, 30, 40]);
    assert_eq!(range_between(&o, 99, 30), vec![30]);
}
#[test]
fn segment_rect() {
    let r = Rect::from_min_max(pos2(0.0, 0.0), pos2(10.0, 10.0));
    assert!(seg_hits_rect(pos2(-5.0, 5.0), pos2(15.0, 5.0), r));
    assert!(seg_hits_rect(pos2(2.0, 2.0), pos2(3.0, 3.0), r));
    assert!(!seg_hits_rect(pos2(-5.0, -5.0), pos2(-1.0, 20.0), r));
    assert!(!seg_hits_rect(pos2(11.0, 0.0), pos2(20.0, 10.0), r));
    assert!(seg_hits_rect(pos2(-2.0, 8.0), pos2(8.0, -2.0), r));
}
#[test]
fn rotate_about_pivot() {
    let p = rot_about([2.0, 0.0], [1.0, 0.0], 90.0);
    assert!((p[0] - 1.0).abs() < 1e-5 && (p[1] - 1.0).abs() < 1e-5);
    let q = rot_about([5.0, 5.0], [5.0, 5.0], 77.0);
    assert!((q[0] - 5.0).abs() < 1e-5 && (q[1] - 5.0).abs() < 1e-5);
}
#[test]
fn bounds_union() {
    let b = bounds_of([pos2(3.0, 4.0), pos2(-1.0, 9.0), pos2(2.0, 0.0)].into_iter()).unwrap();
    assert_eq!((b.min, b.max), (pos2(-1.0, 0.0), pos2(3.0, 9.0)));
    assert!(bounds_of(std::iter::empty()).is_none());
}
#[test]
fn locks_roundtrip_in_ext_json() {
    let mut e = ext::Ext::default();
    e.locked.insert(3);
    e.locked.insert(1);
    e.locked_bones.insert(7);
    let s = serde_json::to_string(&e).unwrap();
    let b: ext::Ext = serde_json::from_str(&s).unwrap();
    assert!(b.locked.contains(&1) && b.locked.contains(&3) && b.locked_bones.contains(&7));
    let old: ext::Ext = serde_json::from_str("{}").unwrap();
    assert!(old.locked.is_empty());
}

#[test]
fn a_bone_let_go_no_longer_marks_its_layers() {
    let (gpu, rs) = crate::test_support::gpu::headless();
    let mut rig = Rig2d::new(&gpu, &rs);
    let mut shared = crate::modules::Shared::default();
    rig.test_scenario(&mut crate::modules::TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 });
    let (bone, layer) = {
        let bones = &rig.doc.as_ref().unwrap().bones;
        bones.iter().find_map(|b| rig.layers_of_bone(b.id).first().map(|layer| (b.id, *layer))).unwrap()
    };
    rig.sel_only(Sel::Bone(bone));
    assert_eq!(rig.picked_bone_of(layer), Some(bone));
    // As Esc does it.
    rig.sel = Sel::None;
    assert_eq!(rig.picked_bone_of(layer), None);
}

#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_rig_windows() {
    use crate::modules::{Shared, Tab, TabCtx};
    // Rig with its sample character, and `open` opening one of its windows.
    let rig = |name: &str, open: fn(&mut Rig2d), show: fn(&mut Rig2d, &egui::Context)| {
        crate::test_support::shots::window(name, |gpu, rs| {
            let mut rig = Rig2d::new(gpu, rs);
            let mut shared = Shared::default();
            rig.test_scenario(&mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 });
            open(&mut rig);
            move |ui, _, _| show(&mut rig, ui.ctx())
        });
    };
    rig("rig_delete_picked", |r| r.multi.confirm = true, |r, ctx| r.confirm_dialog(ctx));
    rig("rig_open_ask", |r| r.qa.open_ask = vec!["hero.png".into()], |r, ctx| r.open_ask_dialog(ctx));
    crate::test_support::shots::window("rig_drive", |gpu, rs| {
        let mut rig = Rig2d::new(gpu, rs);
        let mut shared = Shared::default();
        rig.test_scenario(&mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 });
        rig.panels.want = Some(docks::DRIVE);
        move |ui, gpu, rs| rig.ui(ui, &mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 })
    });
    // Asked from the timeline, so the whole tab is drawn behind it.
    crate::test_support::shots::window("rig_delete_clip", |gpu, rs| {
        let mut rig = Rig2d::new(gpu, rs);
        let mut shared = Shared::default();
        rig.test_scenario(&mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 });
        rig.x.del_clip = rig.doc.as_ref().and_then(|d| d.anims.first().map(|a| a.id));
        move |ui, gpu, rs| rig.ui(ui, &mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 })
    });
}
