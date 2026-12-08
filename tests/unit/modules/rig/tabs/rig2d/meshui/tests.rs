use super::*;
#[test]
fn falloff_shapes() {
    for c in 0..3u8 {
        assert!((falloff(c, 0.0) - 1.0).abs() < 1e-6 && falloff(c, 1.0).abs() < 1e-6 && falloff(c, 1.5).abs() < 1e-6);
        let mut last = 2.0;
        for i in 0..=10 {
            let f = falloff(c, i as f32 / 10.0);
            assert!(f <= last + 1e-6);
            last = f;
        }
    }
    assert!(falloff(2, 0.5) < falloff(1, 0.5) && falloff(1, 0.5) < falloff(0, 0.5) + 1e-6, "sharp < linear <= smooth at the mid radius");
}
#[test]
fn inverse_2x2() {
    let m = [2.0, 1.0, -1.0, 3.0];
    let i = inv2(m);
    let p = [m[0] * i[0] + m[2] * i[1], m[1] * i[0] + m[3] * i[1]];
    assert!((p[0] - 1.0).abs() < 1e-5 && p[1].abs() < 1e-5);
}
