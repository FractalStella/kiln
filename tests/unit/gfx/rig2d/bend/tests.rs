use super::*;
fn straight() -> Bend {
    let mut b = Bend::default();
    b.origin = [0.0, 0.0];
    b.dir = [1.0, 0.0];
    b.s0 = -50.0;
    b.s1 = 50.0;
    b.path = vec![[-50.0, 0.0], [300.0, 0.0]];
    b.insertion = 100.0;
    b
}
#[test]
fn straight_path_is_identity() {
    let b = straight();
    let c = Curve::new(&b.path, b.smooth);
    let st = b.state(None, 0.0);
    for q in [[-50.0, 10.0], [0.0, -7.0], [50.0, 3.0], [20.0, 0.0]] {
        let r = b.map(&c, &st, q, 0.0);
        assert!((r[0] - q[0]).abs() < 1e-3 && (r[1] - q[1]).abs() < 1e-3, "{q:?} -> {r:?}");
    }
}
#[test]
fn insertion_slides_the_object_along_the_path() {
    let mut b = straight();
    let c = Curve::new(&b.path, b.smooth);
    b.insertion = 250.0;
    let st = b.state(None, 0.0);
    let tip = b.map(&c, &st, [50.0, 0.0], 0.0);
    assert!((tip[0] - 200.0).abs() < 1e-3, "{tip:?}");
    let tail = b.map(&c, &st, [-50.0, 0.0], 0.0);
    assert!((tail[0] - 100.0).abs() < 1e-3);
}
#[test]
fn bends_around_a_corner_keeping_length() {
    let mut b = straight();
    b.smooth = false;
    b.path = vec![[-50.0, 0.0], [50.0, 0.0], [50.0, 100.0]];
    b.insertion = 200.0;
    b.preserve = 0.0;
    let c = Curve::new(&b.path, false);
    let st = b.state(None, 0.0);
    let tip = b.map(&c, &st, [50.0, 0.0], 0.0);
    assert!((tip[0] - 50.0).abs() < 1e-3 && (tip[1] - 100.0).abs() < 1e-3, "{tip:?}");
    let off = b.map(&c, &st, [50.0, 10.0], 0.0);
    assert!(off[0] < 50.0, "offset follows the normal (left of the travel direction): {off:?}");
}
#[test]
fn stretch_and_volume() {
    let mut b = straight();
    b.length = 200.0;
    b.preserve = 1.0;
    b.insertion = 200.0;
    let c = Curve::new(&b.path, b.smooth);
    let st = b.state(None, 0.0);
    let q = b.map(&c, &st, [-50.0, 10.0], 0.0);
    assert!((q[0] + 50.0).abs() < 1e-3);
    assert!((q[1] - 10.0 / 2f32.sqrt()).abs() < 1e-3, "{q:?}");
}
#[test]
fn swell_travels_and_flip() {
    let mut b = straight();
    b.bulge = 1.0;
    b.bulge_w = 20.0;
    b.bulge_pos = 100.0;
    b.bulge_speed = 0.0;
    let c = Curve::new(&b.path, b.smooth);
    let st = b.state(None, 0.0);
    let at = b.map(&c, &st, [50.0, 10.0], 0.0)[1];
    let away = b.map(&c, &st, [-50.0, 10.0], 0.0)[1];
    assert!(at > 19.0 && (away - 10.0).abs() < 0.5, "{at} {away}");
    let mut f = straight();
    f.flip = true;
    let c2 = Curve::new(&f.path, f.smooth);
    let st2 = f.state(None, 0.0);
    let tip = f.map(&c2, &st2, [-50.0, 0.0], 0.0);
    assert!((tip[0] - 50.0).abs() < 1e-3, "{tip:?}");
}
#[test]
fn keyed_insertion_and_serde() {
    let mut b = straight();
    b.id = 3;
    let mut a = Anim::new(1, "a");
    crate::gfx::rig2d::rig::set_key(a.params.entry(key(3, "insertion")).or_default(), 0.0, 50.0);
    crate::gfx::rig2d::rig::set_key(a.params.entry(key(3, "insertion")).or_default(), 2.0, 250.0);
    assert!((b.state(Some(&a), 1.0).insertion - 150.0).abs() < 1e-3);
    let s = serde_json::to_string(&b).unwrap();
    assert_eq!(serde_json::from_str::<Bend>(&s).unwrap(), b);
    assert_eq!(serde_json::from_str::<Bend>("{}").unwrap().name, "Bend path");
}
#[test]
fn portal_pushes_body_only_when_inserted() {
    let mut b = straight();
    b.portal = Some(Portal { c: [150.0, 0.0], ..Default::default() });
    let c = Curve::new(&b.path, b.smooth);
    let q = [150.0, 40.0];
    b.insertion = 100.0;
    let st = b.state(None, 0.0);
    assert_eq!(b.body_offset(&c, &st, q, 0.0), [0.0, 0.0]);
    b.insertion = 300.0;
    let st2 = b.state(None, 0.0);
    let o = b.body_offset(&c, &st2, q, 0.0);
    assert!(o[1] > 1.0, "{o:?}");
    let poly = b.hide_polygon().unwrap();
    assert!(crate::gfx::rig2d::masks::point_in_poly(&poly, [200.0, 5.0]) && !crate::gfx::rig2d::masks::point_in_poly(&poly, [100.0, 5.0]));
}
#[test]
fn axis_fit() {
    let v: Vec<V2> = (0..20).flat_map(|i| [[i as f32 * 10.0, 5.0], [i as f32 * 10.0, -5.0]]).collect();
    let (_, d, lo, hi) = fit_axis(&v);
    assert!(d[0].abs() > 0.99 && (hi - lo - 190.0).abs() < 1.0);
}
