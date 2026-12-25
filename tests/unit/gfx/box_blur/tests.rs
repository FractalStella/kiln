use super::*;

/// The mean of the pixels around each one, counted out.
fn slow(px: &[f32], w: i32, h: i32, r: i32, edge: Edge) -> Vec<f32> {
    let at = |x: i32, y: i32| {
        let inside = (0..w).contains(&x) && (0..h).contains(&y);
        if inside || edge == Edge::Repeat { px[(y.clamp(0, h - 1) * w + x.clamp(0, w - 1)) as usize] } else { 0.0 }
    };
    let mean =
        |x: i32, y: i32| (-r..=r).flat_map(|j| (-r..=r).map(move |i| at(x + i, y + j))).sum::<f32>() / ((2 * r + 1) * (2 * r + 1)) as f32;
    (0..w * h).map(|i| mean(i % w, i / w)).collect()
}

#[test]
fn it_is_the_mean_around_each_pixel_at_both_edges() {
    let (w, h) = (9, 6);
    let px: Vec<f32> = (0..w * h).map(|i| ((i * 37) % 11) as f32).collect();
    for edge in [Edge::Repeat, Edge::Empty] {
        // Also a radius larger than the picture.
        for r in [1, 2, 12] {
            let mut fast = px.clone();
            blur::<1>(&mut fast, w, h, &[r], edge);
            for (a, b) in fast.iter().zip(slow(&px, w as i32, h as i32, r as i32, edge)) {
                assert!((a - b).abs() < 1e-3, "{edge:?} {r}: {a} {b}");
            }
        }
    }
}

#[test]
fn the_numbers_of_a_pixel_do_not_mix_and_a_big_picture_is_the_same() {
    let (w, h) = (300, 200);
    let one: Vec<f32> = (0..w * h).map(|i| ((i * 31) % 17) as f32).collect();
    let mut two: Vec<f32> = one.iter().flat_map(|v| [*v, 5.0]).collect();
    let mut alone = one;
    blur::<1>(&mut alone, w, h, &[3, 2], Edge::Repeat);
    blur::<2>(&mut two, w, h, &[3, 2], Edge::Repeat);
    assert!(two.chunks(2).zip(&alone).all(|(p, a)| (p[0] - a).abs() < 1e-3 && (p[1] - 5.0).abs() < 1e-3));
    let same = alone.clone();
    blur::<1>(&mut alone, w, h, &[0], Edge::Empty);
    assert_eq!(alone, same);
}
