use super::*;
fn dot(w: usize, h: usize) -> Vec<[f32; 4]> {
    let mut p = vec![[0.0, 0.0, 0.0, 1.0]; w * h];
    p[(h / 2) * w + w / 2] = [30.0, 30.0, 30.0, 1.0];
    p
}
#[test]
fn bloom_spreads_light_and_keeps_roughly_its_amount() {
    let mut p = dot(64, 64);
    apply(&mut p, 64, 64, &Effects { bloom: 1.0, ..Default::default() }, None, None);
    assert!(p[32 * 64 + 36][0] > 0.001 && p[0][0] < 0.001);
    let soft = blur(&vec![Vec3::ONE; 100], 10, 10, 4);
    assert!(soft.iter().all(|v| (v.x - 1.0).abs() < 1e-4));
}
#[test]
fn colour_controls_and_vignette_and_bytes_round_trip() {
    let grey = |e: &Effects| {
        let mut p = vec![[0.18, 0.18, 0.18, 1.0]; 81];
        apply(&mut p, 9, 9, e, None, None);
        (p[40], p[0])
    };
    assert!((grey(&Effects { exposure: 1.0, ..Default::default() }).0[0] - 0.36).abs() < 1e-4);
    assert!((grey(&Effects { contrast: 2.0, ..Default::default() }).0[0] - 0.18).abs() < 1e-4, "the pivot stays put");
    let v = grey(&Effects { vignette: 1.0, ..Default::default() });
    assert!(v.1[0] < v.0[0]);
    let bytes: Vec<u8> = vec![200, 100, 50, 255, 10, 20, 30, 128];
    let back = to_bytes(&from_bytes(&bytes), false);
    assert!(bytes.iter().zip(&back).all(|(a, b)| (i16::from(*a) - i16::from(*b)).abs() <= 1), "{back:?}");
    assert_eq!(on_bytes(&bytes, 2, 1, &Effects::default()), bytes);
}
#[test]
fn the_outline_follows_the_silhouette() {
    let rgba: Vec<u8> = (0..100)
        .flat_map(|i| {
            let (x, y) = (i % 10, i / 10);
            if (3..7).contains(&x) && (3..7).contains(&y) { [255, 255, 255, 255] } else { [0, 0, 0, 0] }
        })
        .collect();
    let out = on_bytes(&rgba, 10, 10, &Effects { outline: 1.0, ..Default::default() });
    assert_eq!(&out[(3 * 10 + 3) * 4..(3 * 10 + 3) * 4 + 3], &[0, 0, 0]);
    assert_eq!(&out[(5 * 10 + 5) * 4..(5 * 10 + 5) * 4 + 3], &[255, 255, 255]);
    assert_eq!(out[3], 0);
}
