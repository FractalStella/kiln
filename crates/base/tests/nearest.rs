//! Tests of finding the nearest marked pixel.

use kiln_base::nearest::nearest;

#[test]
fn it_finds_the_same_as_looking_at_every_pixel() {
    let (w, h) = (23, 17);
    let marked = |x: usize, y: usize| (x * 7 + y * 13) % 41 == 5;
    let found = nearest(w, h, marked, |_, near, out| out.clone_from_slice(near));
    for y in 0..h {
        for x in 0..w {
            let near = found[y * w + x];
            let square = |a: usize, b: usize| (a as f64 - b as f64).powi(2);
            let all = (0..w * h).filter(|i| marked(i % w, i / w)).map(|i| square(i % w, x) + square(i / w, y));
            assert_eq!(near.d, all.fold(f64::INFINITY, f64::min), "{x} {y}");
            assert!(marked(near.x, near.y));
            assert_eq!(square(near.x, x) + square(near.y, y), near.d);
        }
    }
}

#[test]
fn with_nothing_marked_all_is_far_away() {
    let found: Vec<f64> = nearest(5, 4, |_, _| false, |_, near, out| near.iter().zip(out).for_each(|(near, out)| *out = near.d));
    assert!(found.len() == 20 && found.iter().all(|d| *d > 1e9));
    assert!(nearest::<f32>(0, 4, |_, _| true, |_, _, _| ()).is_empty());
}
