use super::*;
fn disc(w: usize, cx: f32, cy: f32, r: f32) -> Vec<u8> {
    (0..w * w)
        .map(|k| {
            let (x, y) = ((k % w) as f32 + 0.5, (k / w) as f32 + 0.5);
            let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
            ((r - d + 0.5).clamp(0.0, 1.0) * 255.0) as u8
        })
        .collect()
}
#[test]
fn disc_gives_one_loop_of_the_right_size() {
    let m = disc(64, 32.0, 32.0, 20.0);
    let c = contours(&m, 64, 64);
    assert_eq!(c.len(), 1);
    let a = area2(&c[0]).abs() * 0.5;
    let want = std::f32::consts::PI * 400.0;
    assert!((a - want).abs() / want < 0.02, "{a} vs {want}");
    let s = crate::util::geom::simplify_loop(&relax(&c[0]), 0.5);
    assert!(s.len() >= 8 && s.len() < c[0].len());
    assert!(fit(&s, 50.0, 14.0).iter().any(|p| !p.2));
}
#[test]
fn ring_has_a_hole_wound_the_other_way() {
    let (o, i) = (disc(64, 32.0, 32.0, 24.0), disc(64, 32.0, 32.0, 12.0));
    let m: Vec<u8> = o.iter().zip(&i).map(|(a, b)| a.saturating_sub(*b)).collect();
    let c = contours(&m, 64, 64);
    assert_eq!(c.len(), 2);
    assert!(area2(&c[0]) * area2(&c[1]) < 0.0);
    let outer = c.iter().max_by(|a, b| area2(a).abs().total_cmp(&area2(b).abs())).unwrap();
    assert!(area2(outer) > 0.0);
}
#[test]
fn touching_the_border_still_closes() {
    let m = vec![255u8; 16 * 16];
    let c = contours(&m, 16, 16);
    assert_eq!(c.len(), 1);
    assert!((area2(&c[0]).abs() * 0.5 - 256.0).abs() < 1.0);
}
#[test]
fn square_keeps_its_corners() {
    let sq = [[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]];
    let f = fit(&sq, 50.0, 14.0);
    assert_eq!(f.len(), 4);
    assert!(f.iter().all(|p| p.2));
}
