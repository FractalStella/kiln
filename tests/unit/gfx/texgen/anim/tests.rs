use super::*;
#[test]
fn quick_effects_build_and_eval() {
    for (k, _, _) in EFFECTS.iter().skip(1) {
        let o = QuickOpts { kind: (*k).into(), ..Default::default() };
        let g = build_quick(&o).expect(k);
        assert!(g.compile().is_some(), "{k}");
        assert!(g.godot_shader("t").is_some());
        let a = g.eval(0.3);
        assert!(a.as_array().iter().all(|v| v.is_finite()));
    }
    let g = build_quick(&QuickOpts { kind: "scroll".into(), dir_x: 1, dir_y: 1, ..Default::default() }).unwrap();
    let a = g.eval(2.0);
    assert!((a.off_x + 0.5).abs() < 1e-5 && (a.off_y + 0.5).abs() < 1e-5);
}
#[test]
fn cycles_are_rejected() {
    let mut g = Graph::new_empty();
    let a = g.add(Ty::Abs, 0.0, 0.0);
    let b = g.add(Ty::Abs, 0.0, 0.0);
    g.node_mut(a).unwrap().inp[0] = Some(b);
    assert!(g.would_cycle(a, b));
    assert!(!g.would_cycle(b, a));
}
