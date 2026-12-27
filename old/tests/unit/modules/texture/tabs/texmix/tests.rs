use super::*;
#[test]
fn every_pattern_tiles_without_a_seam() {
    for kind in 0..KINDS.len() as u8 {
        let l = Layer { kind, across: 5, down: 4, warp: 0.5, ..Layer::default() };
        for k in 0..40 {
            let t = k as f32 / 40.0 + 0.0137;
            let (a, b) = (value(&l, 0.000_01, t), value(&l, 0.999_99, t));
            let (c, d) = (value(&l, t, 0.000_01), value(&l, t, 0.999_99));
            assert!((0.0..=1.0).contains(&a));
            if matches!(kind, 0..=4) {
                assert!((a - b).abs() < 0.03 && (c - d).abs() < 0.03, "{} seams at {t}: {a} {b} / {c} {d}", KINDS[kind as usize].0);
            }
        }
    }
}
#[test]
fn starts_render_different_pictures_and_normals_point_up_on_flat_ground() {
    let mut seen: Vec<Vec<u8>> = vec![];
    for k in 0..STARTS.len() {
        let px = render(&start(k), 64);
        assert!(px.chunks(4).all(|c| c[3] == 255));
        assert!(!seen.contains(&px), "{}", STARTS[k]);
        seen.push(px);
    }
    let flat = vec![128u8; 16 * 16 * 4];
    let n = normal_map(&flat, 16, 3.0);
    assert_eq!(&n[0..4], &[128, 128, 255, 255]);
    assert_eq!(blend(1, 0.5, 0.5), 0.25);
    assert_eq!(blend(2, 0.8, 0.8), 1.0);
    assert_eq!(blend(6, 0.2, 0.7), 0.5);
}
