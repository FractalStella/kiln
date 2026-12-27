use super::*;
fn lq() -> Liquid {
    let mut l = Liquid::new(vec![[-200.0, 0.0], [200.0, 0.0]], 1.0);
    l.recenter();
    l
}
#[test]
fn recenter_moves_bbox_to_origin() {
    let mut l = Liquid::new(vec![[100.0, 500.0], [300.0, 520.0]], 1.0);
    let c = l.recenter();
    assert!(c[0] > 150.0 && c[1] < 500.0);
    let b = l.bounds();
    assert!(((b[0] + b[2]) / 2.0).abs() < 1e-3 && ((b[1] + b[3]) / 2.0).abs() < 1e-3);
}
#[test]
fn old_json_roundtrip() {
    let l = lq();
    let s = serde_json::to_string(&l).unwrap();
    assert_eq!(serde_json::from_str::<Liquid>(&s).unwrap(), l);
}
