use super::*;

#[test]
fn default_curve_changes_nothing() {
    let c = PenCurve::default();
    for p in [0.0, 0.25, 0.5, 1.0] {
        assert!((c.apply(p) - p).abs() < 1e-6);
    }
    assert!(c.is_default());
}

#[test]
fn full_point_and_floor_map_to_the_ends() {
    let c = PenCurve { lo: 0.1, hi: 0.7, gamma: 1.0 };
    assert_eq!(c.apply(0.05), 0.0);
    assert!((c.apply(0.7) - 1.0).abs() < 1e-6);
    assert_eq!(c.apply(0.95), 1.0);
}

#[test]
fn gamma_below_one_is_softer_and_above_one_is_firmer() {
    let soft = PenCurve { gamma: 0.5, ..PenCurve::default() };
    let firm = PenCurve { gamma: 2.0, ..PenCurve::default() };
    assert!(soft.apply(0.3) > 0.3);
    assert!(firm.apply(0.3) < 0.3);
}

#[test]
fn calibration_needs_enough_readings() {
    assert!(PenCurve::calibrated(&[0.2, 0.4, 0.6]).is_none());
    assert!(PenCurve::calibrated(&[0.0; 20]).is_none());
}

#[test]
fn calibration_makes_the_hardest_press_full_and_the_middle_half() {
    let samples: Vec<f32> = (0..100).map(|i| 0.1 + 0.5 * (i as f32 / 99.0).powi(2)).collect();
    let c = PenCurve::calibrated(&samples).unwrap();
    assert!(c.hi < 0.65 && c.hi > 0.5, "hi {}", c.hi);
    let mut sorted = samples.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let mid = sorted[sorted.len() / 2];
    assert!((c.apply(mid) - 0.5).abs() < 0.05, "mid maps to {}", c.apply(mid));
    assert!(c.apply(0.6) > 0.99);
}

#[test]
fn calibration_ignores_a_stray_spike() {
    let mut samples: Vec<f32> = (0..100).map(|i| 0.2 + 0.4 * i as f32 / 99.0).collect();
    samples.push(1.0);
    let c = PenCurve::calibrated(&samples).unwrap();
    assert!(c.hi < 0.7);
}
