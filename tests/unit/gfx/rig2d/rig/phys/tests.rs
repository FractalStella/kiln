use super::*;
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
    let b = |id: u32, parent: Option<u32>| Bone {
        id,
        name: format!("b{id}"),
        parent,
        x: if parent.is_some() { 50.0 } else { 0.0 },
        y: 0.0,
        rot: 0.0,
        sx: 1.0,
        sy: 1.0,
        len: 50.0,
        phys: BonePhys::default(),
    };
    d.bones = vec![b(1, None), b(2, Some(1)), b(3, Some(2))];
    let mut a = Anim::new(7, "wave");
    a.length = 2.0;
    let tr = a.bones.entry(1).or_default();
    tr.rot = vec![Key::new(0.0, 0.0, Ease::Smooth), Key::new(1.0, 40.0, Ease::Smooth), Key::new(2.0, 0.0, Ease::Smooth)];
    d.anims.push(a);
    d
}
#[test]
fn off_by_default_and_no_effect() {
    let d = doc();
    let a = &d.anims[0];
    assert!(d.phys_dev(a, 0.5).is_none());
}
#[test]
fn deterministic_and_lags_behind_the_animation() {
    let mut d = doc();
    for id in [2, 3] {
        d.bones.iter_mut().find(|b| b.id == id).unwrap().phys = preset("Jiggle chain", id as usize - 2);
    }
    let a = d.anims[0].clone();
    let p1 = d.eval_pose(Some(&a), 0.7);
    clear();
    let p2 = d.eval_pose(Some(&a), 0.7);
    assert_eq!(p1.bones[&3].world, p2.bones[&3].world, "same result after a cache clear");
    clear();
    let _ = d.eval_pose(Some(&a), 1.9);
    let p3 = d.eval_pose(Some(&a), 0.7);
    assert_eq!(p1.bones[&3].world, p3.bones[&3].world);
    let none = {
        let mut d2 = doc();
        d2.anims[0] = a.clone();
        d2.eval_pose(Some(&a), 0.7)
    };
    assert!((p1.bones[&3].world[5] - none.bones[&3].world[5]).abs() > 0.5, "physics must move the tip");
    assert!((p1.bones[&2].prot - 0.0).abs() < 1e-4 && p1.bones[&2].rot != 0.0);
}
#[test]
fn looping_clip_is_seamless_and_gravity_hangs_down() {
    let mut d = doc();
    for id in [2, 3] {
        d.bones.iter_mut().find(|b| b.id == id).unwrap().phys = preset("Hair / tail", 0);
    }
    let a = d.anims[0].clone();
    let (s, e) = (d.eval_pose(Some(&a), 0.0), d.eval_pose(Some(&a), 2.0));
    assert!(
        (s.bones[&3].world[5] - e.bones[&3].world[5]).abs() < 4.0 && (s.bones[&3].world[4] - e.bones[&3].world[4]).abs() < 4.0,
        "loop seam: {:?} vs {:?}",
        s.bones[&3].world,
        e.bones[&3].world
    );
    assert!(wind_amp(1.0, 0.5, 0.3, 0.25, Some(2.0)).is_finite());
    assert!(
        (wind_amp(0.9, 0.7, 1.0, 0.3, Some(2.0)) - wind_amp(0.9, 0.7, 1.0, 2.3, Some(2.0))).abs() < 1e-3,
        "wind is periodic over the loop"
    );
}
#[test]
fn limits_clamp_and_pin_disables() {
    let mut d = doc();
    {
        let b = d.bones.iter_mut().find(|b| b.id == 2).unwrap();
        b.phys = BonePhys { on: true, stiffness: 5.0, gravity: 300.0, limit: true, lim_min: -10.0, lim_max: 10.0, ..Default::default() };
    }
    let a = d.anims[0].clone();
    for i in 0..20 {
        let t = i as f32 * 0.1;
        let p = d.eval_pose(Some(&a), t);
        let dev = p.bones[&2].rot - p.bones[&2].prot;
        assert!(dev.abs() <= 10.5, "t {t}: dev {dev}");
    }
    d.bones.iter_mut().find(|b| b.id == 2).unwrap().phys.pin = true;
    assert!(d.phys_dev(&a, 0.3).is_none());
}
#[test]
fn global_wind_pushes_simulated_bones_only_and_respects_the_multiplier() {
    let mut d = doc();
    for id in [2, 3] {
        d.bones.iter_mut().find(|b| b.id == id).unwrap().phys = BonePhys { on: true, ..Default::default() };
    }
    let a = d.anims[0].clone();
    let calm = d.eval_pose(Some(&a), 1.2).bones[&3].world;
    d.ext.scene.env.strength = 200.0;
    d.ext.scene.env.dir = 90.0;
    clear();
    let windy = d.eval_pose(Some(&a), 1.2).bones[&3].world;
    assert!((windy[5] - calm[5]).abs() > 1.0, "wind must move the tip: {calm:?} vs {windy:?}");
    clear();
    let again = d.eval_pose(Some(&a), 1.2).bones[&3].world;
    assert_eq!(windy, again, "deterministic");
    for id in [2, 3] {
        d.bones.iter_mut().find(|b| b.id == id).unwrap().phys.wind_mul = 0.0;
    }
    clear();
    let immune = d.eval_pose(Some(&a), 1.2).bones[&3].world;
    assert!((immune[5] - calm[5]).abs() < 1e-3, "wind_mul 0 ignores the global wind");
    d.bones.iter_mut().find(|b| b.id == 2).unwrap().phys.wind_mul = 1.0;
    d.ext.scene.env.on = false;
    clear();
    let off = d.eval_pose(Some(&a), 1.2).bones[&3].world;
    assert!((off[5] - calm[5]).abs() < 1e-3, "global switch off");
    d.ext.scene.env.on = true;
    d.bones.iter_mut().find(|b| b.id == 2).unwrap().phys.wind_mul = 1.0;
    d.ext.scene.env.strength = 300.0;
    clear();
    let plain = d.eval_pose(Some(&a), 1.0).bones[&3].world;
    d.ext.scene.env.strength = 0.0;
    d.anims[0].params.insert("env:strength".into(), vec![Key::new(0.0, 300.0, Ease::Linear), Key::new(2.0, 300.0, Ease::Linear)]);
    let a2 = d.anims[0].clone();
    let keyed = d.eval_pose(Some(&a2), 1.0).bones[&3].world;
    for i in 0..6 {
        assert!((plain[i] - keyed[i]).abs() < 1e-2, "{plain:?} vs {keyed:?}");
    }
    d.anims[0].params.insert("env:strength".into(), vec![Key::new(0.0, 0.0, Ease::Linear), Key::new(2.0, 0.0, Ease::Linear)]);
    let a3 = d.anims[0].clone();
    let none = d.eval_pose(Some(&a3), 1.0).bones[&3].world;
    assert!((none[5] - plain[5]).abs() > 1.0, "editing the keys invalidates the cached simulation");
}
#[test]
fn old_bones_deserialize() {
    let b: Bone = serde_json::from_str(r#"{"id":1,"name":"a","parent":null,"x":0,"y":0,"rot":0,"sx":1,"sy":1,"len":10}"#).unwrap();
    assert!(!b.phys.on && b.phys.stiffness > 0.0);
}
