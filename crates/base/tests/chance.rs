//! Tests of numbers that look like chance.

use std::collections::BTreeSet;

use kiln_base::chance::{cells, clouds, scatter, speck};

#[test]
fn numbers_beside_each_other_land_far_apart() {
    assert_eq!(scatter(0), 0);
    let all: BTreeSet<u32> = (1..1000).map(scatter).collect();
    assert_eq!(all.len(), 999, "no two become the same");
    let high = all.iter().filter(|number| **number > u32::MAX / 2).count();
    assert!((400..600).contains(&high), "{high}");
}

#[test]
fn specks_fill_the_range_evenly() {
    let all: Vec<f32> = (0..10_000).map(|k| speck(k % 100, k / 100, 7)).collect();
    assert!(all.iter().all(|v| (0.0..1.0).contains(v)));
    let mean = all.iter().sum::<f32>() / all.len() as f32;
    assert!((mean - 0.5).abs() < 0.02, "{mean}");
    assert_ne!(speck(3, 4, 1), speck(3, 4, 2), "another seed is another picture");
}

#[test]
fn clouds_are_smooth_and_repeat() {
    for k in 0..200 {
        let (x, y) = (k as f32 * 0.13, k as f32 * 0.07);
        let here = clouds(x, y, 8, 3, 3);
        assert!((0.0..=1.0).contains(&here));
        assert!((clouds(x + 0.001, y, 8, 3, 3) - here).abs() < 0.02, "{x} {y}");
        assert!((clouds(x + 8.0, y + 16.0, 8, 3, 3) - here).abs() < 0.001, "{x} {y}");
    }
}

#[test]
fn cells_repeat_and_the_nearest_point_is_nearer_than_the_next() {
    for (x, y) in [(0.3, 0.7), (2.9, 1.1), (4.0, 4.0)] {
        let (near, next, own) = cells(x, y, 5, 7);
        assert!(near <= next && (0.0..=1.0).contains(&own));
        let (again, ..) = cells(x + 5.0, y + 10.0, 5, 7);
        assert!((near - again).abs() < 1e-4, "{near} and {again}");
    }
}
