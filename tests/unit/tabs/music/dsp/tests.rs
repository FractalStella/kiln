use super::*;
#[test]
fn curve_steps_and_ramps() {
    let mut c = Curve::new(1.0);
    c.step(1.0, 2.0);
    c.ramp(2.0, 4.0);
    let mut cur = 0;
    assert_eq!(c.eval(&mut cur, 0.5), 1.0);
    assert_eq!(c.eval(&mut cur, 1.0), 2.0);
    assert!((c.eval(&mut cur, 1.5) - 3.0).abs() < 1e-5);
    assert_eq!(c.eval(&mut cur, 5.0), 4.0);
}
#[test]
fn env_shapes() {
    let mut e = Env::adsr(0.01, 0.01, 0.5, 0.01, 1000.0);
    let mut mx = 0f32;
    for _ in 0..15 {
        mx = mx.max(e.tick());
    }
    assert!((mx - 1.0).abs() < 1e-5);
    for _ in 0..50 {
        e.tick();
    }
    assert!((e.tick() - 0.5).abs() < 1e-5);
    e.release();
    let mut n = 0;
    while !e.done() {
        e.tick();
        n += 1;
        assert!(n < 100);
    }
    assert!(n >= 4 && n <= 12);
}
