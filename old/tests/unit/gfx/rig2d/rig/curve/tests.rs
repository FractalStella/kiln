use super::*;
use crate::gfx::rig2d::rig::*;
fn ks() -> Vec<Key> {
    vec![Key::new(0.0, 0.0, Ease::Bezier), Key::new(1.0, 10.0, Ease::Bezier), Key::new(2.0, 0.0, Ease::Bezier)]
}
#[test]
fn auto_is_flat_at_extremes_and_hits_keys() {
    let k = ks();
    assert!((sample_keys(&k, 1.0, 0.0) - 10.0).abs() < 1e-3);
    assert!((sample_keys(&k, 0.0, 0.0)).abs() < 1e-3);
    let (hl, hr) = auto_handles(&k, 1);
    assert!(hl[1].abs() < 1e-6 && hr[1].abs() < 1e-6, "peak must be flat: {hl:?} {hr:?}");
    let mid = sample_keys(&k, 0.5, 0.0);
    assert!(mid > 0.0 && mid < 10.0);
}
#[test]
fn monotone_data_stays_monotone() {
    let k = vec![Key::new(0.0, 0.0, Ease::Bezier), Key::new(1.0, 1.0, Ease::Bezier), Key::new(2.0, 5.0, Ease::Bezier)];
    let mut last = -1.0;
    for i in 0..=200 {
        let v = sample_keys(&k, i as f32 / 100.0, 0.0);
        assert!(v >= last - 1e-4);
        last = v;
    }
}
#[test]
fn free_handles_overshoot_and_old_keys_deserialize() {
    let mut k = vec![Key::new(0.0, 0.0, Ease::Bezier), Key::new(1.0, 1.0, Ease::Linear)];
    apply_cubic(&mut k, 0, [0.34, 1.56, 0.64, 1.0]);
    let m = (0..=100).map(|i| sample_keys(&k, i as f32 / 100.0, 0.0)).fold(0.0f32, f32::max);
    assert!(m > 1.02, "back preset should overshoot, max {m}");
    let old: Key = serde_json::from_str(r#"{"t":0.5,"v":2.0,"e":"Smooth"}"#).unwrap();
    assert_eq!(old.e, Ease::Smooth);
    assert_eq!(old.ht, Hnd::Auto);
}
#[test]
fn bounce_and_elastic_end_on_target() {
    for b in [true, false] {
        let mut k = vec![Key::new(0.0, 0.0, Ease::Linear), Key::new(1.0, 1.0, Ease::Linear)];
        let n = apply_motion(&mut k, 0, b);
        assert!(n > 5);
        assert!((sample_keys(&k, 1.0, 0.0) - 1.0).abs() < 1e-4);
        assert!(k.windows(2).all(|w| w[0].t < w[1].t));
    }
}
#[test]
fn linear_bezier_equals_linear_when_handles_on_chord() {
    let mut k = vec![Key::new(0.0, 0.0, Ease::Bezier), Key::new(1.0, 3.0, Ease::Linear)];
    k[0].ht = Hnd::Free;
    k[0].hr = [1.0 / 3.0, 1.0];
    k[1].ht = Hnd::Free;
    k[1].hl = [-1.0 / 3.0, -1.0];
    for i in 0..=10 {
        let t = i as f32 / 10.0;
        assert!((sample_keys(&k, t, 0.0) - 3.0 * t).abs() < 1e-3);
    }
}
