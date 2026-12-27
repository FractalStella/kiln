use super::*;
#[test]
fn split_finds_bursts_and_edits_render() {
    let rate = 1000.0;
    let mut d = vec![0f32; 3000];
    for i in 200..500 {
        d[i] = 0.8;
    }
    for i in 1500..1600 {
        d[i] = -0.5;
    }
    for i in 2500..2510 {
        d[i] = 0.9;
    }
    let p = Pcm { data: d, rate };
    let r = split(&p, -30.0, 0.1, 0.05, 0.0);
    assert_eq!(r.len(), 2, "{r:?}");
    assert!((r[0].0 - 0.2).abs() < 0.02 && (r[0].1 - 0.5).abs() < 0.02);
    let e = Edit { start: 0.2, end: 0.5, reverse: true, normalize: true, fade_in: 0.1, ..Default::default() };
    let q = render(&p, &e);
    assert_eq!(q.data.len(), 300);
    assert!(q.data[0].abs() < 1e-6 && (q.data[299] - 0.98).abs() < 1e-3);
    let w = wav(&q);
    assert_eq!(&w[0..4], b"RIFF");
    let back = decode(&w).unwrap();
    assert_eq!(back.data.len(), 300);
}
