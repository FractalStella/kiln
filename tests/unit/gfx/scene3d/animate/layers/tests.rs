use super::*;
use crate::gfx::scene3d::model::ObjKind;
fn clip(id: u32, obj: ObjId, from: f32, to: f32) -> Anim {
    let mut a = Anim::new(id, "c");
    a.length = 1.0;
    let t = a.tracks.entry(obj).or_default();
    t.pos = vec![Key::new(0.0, [from, 0.0, 0.0], Ease::Linear), Key::new(1.0, [to, 0.0, 0.0], Ease::Linear)];
    a
}
#[test]
fn strips_replace_add_repeat_and_fade() {
    let mut s = BuildScene::default();
    let id = s.add_object("o", ObjKind::Empty);
    s.anims.push(clip(1, id, 0.0, 2.0));
    s.anims.push(clip(2, id, 5.0, 6.0));
    let mut mix = Anim::new(3, "mix");
    mix.length = 4.0;
    mix.strips =
        vec![Strip { clip: 1, repeat: 2.0, ..Default::default() }, Strip { clip: 2, start: 2.0, additive: true, ..Default::default() }];
    let x = |t: f32, m: &Anim| layered(&s, m, t, 0).get(&id).and_then(|v| v.pos).map(|p| p[0]);
    assert!((x(0.5, &mix).unwrap() - 1.0).abs() < 1e-4 && (x(1.5, &mix).unwrap() - 1.0).abs() < 1e-4);
    assert_eq!(x(3.5, &mix), None);
    assert!((x(2.5, &mix).unwrap() - 0.5).abs() < 1e-4, "additive adds its change on the rest value: {:?}", x(2.5, &mix));
    mix.strips = vec![Strip { clip: 2, fade_in: 1.0, ..Default::default() }];
    assert!((x(0.5, &mix).unwrap() - 2.75).abs() < 1e-4);
    assert!(uses(&s, 1, 1, 0) && !uses(&s, 1, 2, 0));
}
#[test]
fn formulas_and_drivers() {
    for (text, x, want) in [
        ("x*2+1", 3.0, 7.0),
        ("clamp(x, 0, 1)", 5.0, 1.0),
        ("map(x,0,90,0,1)", 45.0, 0.5),
        ("sin(x)", 90.0, 1.0),
        ("-x^2", 3.0, -9.0),
        ("max(x,0)", -2.0, 0.0),
    ] {
        assert!((formula(text, x).unwrap() - want).abs() < 1e-5, "{text}");
    }
    assert!(formula("x+", 1.0).is_none() && formula("exit()", 1.0).is_none() && formula("1/0", 0.0).is_none());
    let mut s = BuildScene::default();
    let a = s.add_object("a", ObjKind::Empty);
    let b = s.add_object("b", ObjKind::Empty);
    s.drivers.push(Driver { target: b, slot: Slot::Pos(1), source: a, from: Slot::Rot(2), formula: "x/90".into(), on: true });
    s.obj_mut(a).unwrap().rot[2] = std::f32::consts::FRAC_PI_2;
    assert!(drive(&mut s));
    assert!((s.obj(b).unwrap().pos[1] - 1.0).abs() < 1e-4);
    assert!(!drive(&mut s));
}
