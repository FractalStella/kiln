use super::*;
#[test]
fn move_and_delete_extra_keys() {
    let mut a = Anim::new(1, "a");
    a.length = 2.0;
    {
        let t = a.nodes.entry(3).or_default();
        set_step_key(&mut t.vis, 0.5, 0.0);
        set_step_key(&mut t.vis, 1.0, 1.0);
        set_step_key(&mut t.vis, 1.5, 0.0);
    }
    let mut sel = vec![XSel { kind: XKind::Vis(3), t: tq(1.0) }, XSel { kind: XKind::Vis(3), t: tq(1.5) }];
    let dt = move_xkeys(&mut a, &mut sel, 5.0);
    assert!((dt - 0.5).abs() < 1e-4, "clamped to the clip end: {dt}");
    assert_eq!(a.nodes[&3].vis.iter().map(|k| tq(k.t)).collect::<Vec<_>>(), vec![5000, 15000, 20000]);
    let dt = move_xkeys(&mut a, &mut sel, -1.0);
    assert!((dt + 1.0).abs() < 1e-4);
    assert_eq!(a.nodes[&3].vis.len(), 2, "the moved key lands on the unselected 0.5s key and replaces it");
    assert_eq!(delete_xkeys(&mut a, &sel), 2);
    assert_eq!(xkeys(&a, XKind::Vis(3)).len(), 0);
}
