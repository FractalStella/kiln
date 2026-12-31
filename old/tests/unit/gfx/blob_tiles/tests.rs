use super::*;

/// Ground of `side` pixels: 9 inside, 1 on its rim, `rim` pixels wide where `on` says it ends.
fn tile(side: usize, on: impl Fn(usize, usize) -> bool) -> Vec<u8> {
    (0..side * side).flat_map(|i| [if on(i % side, i / side) { 1 } else { 9 }, 0, 0, 255]).collect()
}

#[test]
fn there_are_47_tiles_from_alone_to_all_round() {
    assert_eq!(masks().len(), 47);
    assert_eq!((masks()[0], masks()[46]), (0, 255));
}

#[test]
fn the_rim_runs_along_every_side_without_a_neighbour() {
    let (middle, edge) = (tile(8, |_, _| false), tile(8, |_, y| y < 2));
    let corner = tile(8, |x, y| x < 2 || y < 2);
    for given in [None, Some(corner.as_slice())] {
        let all = draw(&Parts { middle: &middle, edge: &edge, corner: given }, 8);
        assert_eq!(all.len(), 64 * 48 * 4);
        let at = |n: usize, x: usize, y: usize| all[((n / 8 * 8 + y) * 64 + n % 8 * 8 + x) * 4];
        for (n, m) in masks().iter().enumerate() {
            assert_eq!(at(n, 4, 4), 9, "tile {n}");
            for (bit, x, y) in [(N, 4, 0), (E, 7, 4), (S, 4, 7), (W, 0, 4), (NE, 7, 0), (SE, 7, 7), (SW, 0, 7), (NW, 0, 0)] {
                let rim = if m & bit == 0 { 1 } else { 9 };
                assert_eq!(at(n, x, y), rim, "tile {n} with neighbours {m:08b} at {x}, {y}");
            }
            // The corner of a gap is as large as the rim is wide.
            assert_eq!(at(n, 2, 2), 9, "tile {n}");
        }
    }
}
