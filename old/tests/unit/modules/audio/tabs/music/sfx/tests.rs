use super::*;
#[test]
fn rng_matches_js() {
    let mut r = Rng::new(1);
    let v: Vec<f32> = (0..3).map(|_| r.next()).collect();
    assert!(v.iter().all(|x| (0.0..1.0).contains(x)));
    assert!((v[0] - 0.6270739405881613).abs() < 1e-6, "{v:?}");
}
#[test]
fn presets_render_finite_and_nonempty() {
    for (k, _) in PRESET_LABELS {
        for seed in [3, 7, 11, 99] {
            let pcm = generate(&preset(k, seed), 44100);
            assert!(!pcm.is_empty(), "{k}");
            assert!(pcm.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
            assert!(*k == "random" || pcm.iter().any(|x| x.abs() > 0.01), "{k} silent");
            assert!(pcm.len() <= 44100 * 6);
        }
    }
}
#[test]
fn resample_length() {
    let a = generate(&preset("pickup", 3), 44100);
    let b = generate(&preset("pickup", 3), 22050);
    assert!((b.len() as f32 - a.len() as f32 / 2.0).abs() < 2.0);
}
