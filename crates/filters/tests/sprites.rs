//! The sprites of games: sheets, pieces, ground tiles and normal maps.

use kiln_filters::{ACROSS, DOWN, Layout, Picture, Pivot, Pixel, draw_cuts, masks, normals, sheet, slice, tiles};

/// A clear picture with a grey box from `at`, `size` large.
fn sprite(whole: [usize; 2], at: [usize; 2], size: [usize; 2], grey: u8) -> Picture {
    let is_on = |n: usize, k: usize| (at[k]..at[k] + size[k]).contains(&n);
    let pixel = |n: usize| if is_on(n % whole[0], 0) && is_on(n / whole[0], 1) { [grey, grey, grey, 255] } else { [0; 4] };
    Picture::new(whole, (0..whole[0] * whole[1]).map(pixel).collect()).unwrap()
}

fn at(picture: &Picture, [x, y]: [u32; 2]) -> Pixel {
    picture.pixels[y as usize * picture.size[0] + x as usize]
}

const CLOSE: Layout = Layout { pivot: Pivot::Feet, trim: true, space: 1, is_even: false };

#[test]
fn a_sheet_is_trimmed_and_says_where_each_sprite_is() {
    let (a, b) = (sprite([20, 20], [4, 6], [10, 12], 50), sprite([8, 8], [0, 0], [8, 8], 90));
    let made = sheet(&[&a, &b], &CLOSE).unwrap();
    let first = made.spots[0];
    assert_eq!((first.size, first.trimmed, first.whole), ([10, 12], [4, 6], [20, 20]));
    assert_eq!(first.pivot, [5.0, 12.0], "its feet");
    for (spot, grey) in made.spots.iter().zip([50, 90]) {
        for corner in [[0, 0], [spot.size[0] - 1, spot.size[1] - 1]] {
            assert_eq!(at(&made.picture, [spot.at[0] + corner[0], spot.at[1] + corner[1]]), [grey, grey, grey, 255]);
        }
        assert_eq!(at(&made.picture, [spot.at[0] - 1, spot.at[1]])[3], 0, "free round it");
    }
    assert!(sheet(&[], &CLOSE).is_none());
}

#[test]
fn nothing_on_a_sheet_lies_on_something_else_or_outside() {
    let sprites: Vec<Picture> =
        (0..30).map(|n| [40 + (n * 7) % 60, 30 + (n * 13) % 70]).map(|size| sprite(size, [0, 0], size, 9)).collect();
    let made = sheet(&sprites.iter().collect::<Vec<_>>(), &Layout { space: 2, ..CLOSE }).unwrap();
    let ends = |n: usize, k: usize| [made.spots[n].at[k], made.spots[n].at[k] + made.spots[n].size[k]];
    for n in 0..sprites.len() {
        assert!((0..2).all(|k| ends(n, k)[1] as usize <= made.picture.size[k]), "{n}");
        for other in n + 1..sprites.len() {
            let is_apart = |k: usize| ends(n, k)[1] <= ends(other, k)[0] || ends(other, k)[1] <= ends(n, k)[0];
            assert!(is_apart(0) || is_apart(1), "{n} and {other}");
        }
    }
    let too_long = sprite([20_000, 1], [0, 0], [20_000, 1], 9);
    assert!(sheet(&[&too_long], &CLOSE).is_none());
}

#[test]
fn places_of_one_size_keep_the_feet_together() {
    let (a, b) = (sprite([20, 20], [4, 6], [10, 12], 50), sprite([20, 20], [8, 2], [4, 16], 90));
    let made = sheet(&[&a, &b], &Layout { space: 0, is_even: true, ..CLOSE }).unwrap();
    assert_eq!(made.picture.size, [20, 16]);
    assert_eq!((made.spots[0].at, made.spots[1].at, made.spots[0].size), ([0, 0], [10, 0], [10, 16]));
    assert_eq!([[0, 15], [13, 15], [12, 15]].map(|place| at(&made.picture, place)[0]), [50, 90, 0]);
}

#[test]
fn a_sheet_is_cut_into_the_pieces_that_have_something() {
    let one = sprite([32, 16], [20, 2], [4, 4], 70);
    let pieces = slice(&one, [16, 16]);
    assert_eq!((pieces.len(), pieces[0].size), (1, [16, 16]));
    assert_eq!(at(&pieces[0], [4, 2]), [70, 70, 70, 255]);
    assert!(slice(&one, [64, 64]).is_empty());
    assert!(!slice(&one, [0, 0]).is_empty(), "a piece has one pixel at least");
}

#[test]
fn cuts_show_on_light_and_on_dark() {
    for (grey, line) in [(255, 0), (0, 255)] {
        let mut small = sprite([16, 8], [0, 0], [16, 8], grey);
        draw_cuts(&mut small, [32, 16], [16, 16]);
        assert_eq!([[7, 3], [8, 3]].map(|place| at(&small, place)[0]), [grey, line]);
    }
    let mut small = sprite([16, 8], [0, 0], [16, 8], 0);
    draw_cuts(&mut small, [32, 16], [4, 4]);
    assert!(small.pixels.iter().all(|pixel| pixel[0] == 0), "too close to draw");
}

/// Ground with sides of `side`: 9 inside, 1 where `is_rim` says that it ends.
fn ground(side: usize, is_rim: impl Fn(usize, usize) -> bool) -> Picture {
    let pixel = |n: usize| [if is_rim(n % side, n / side) { 1 } else { 9 }, 0, 0, 255];
    Picture::new([side, side], (0..side * side).map(pixel).collect()).unwrap()
}

#[test]
fn there_are_47_tiles_from_alone_to_all_round() {
    assert_eq!((masks().len(), masks()[0], masks()[46]), (47, 0, 255));
}

#[test]
fn the_rim_runs_along_every_side_without_a_neighbour() {
    let (middle, edge, corner) = (ground(8, |_, _| false), ground(8, |_, y| y < 2), ground(8, |x, y| x < 2 || y < 2));
    // The side or corner of each bit, clockwise from above.
    let places = [[4, 0], [7, 0], [7, 4], [7, 7], [4, 7], [0, 7], [0, 4], [0, 0]];
    for given in [None, Some(&corner)] {
        let all = tiles(&middle, &edge, given);
        assert_eq!(all.size, [ACROSS as usize * 8, DOWN as usize * 8]);
        for (n, mask) in (0..).zip(masks()) {
            let tile = |[x, y]: [u32; 2]| at(&all, [n % ACROSS * 8 + x, n / ACROSS * 8 + y])[0];
            assert_eq!([tile([4, 4]), tile([2, 2])], [9, 9], "tile {n}: the corner of a gap is as large as the rim is wide");
            for (bit, place) in places.iter().enumerate() {
                let right = if mask >> bit & 1 == 0 { 1 } else { 9 };
                assert_eq!(tile(*place), right, "tile {n} with neighbours {mask:08b} at {place:?}");
            }
        }
    }
}

#[test]
fn tiles_are_as_large_as_the_middle() {
    let all = tiles(&ground(16, |_, _| false), &ground(32, |_, y| y < 4), None);
    assert_eq!(all.size, [128, 96]);
}

#[test]
fn a_normal_map_looks_up_where_a_picture_is_flat() {
    let mut flat = sprite([9, 3], [0, 0], [9, 3], 200);
    normals(&mut flat, 0.5);
    assert!(flat.pixels.iter().all(|pixel| *pixel == [128, 128, 255, 255]));
    let mut step = sprite([9, 3], [4, 0], [3, 3], 200);
    normals(&mut step, 0.5);
    assert!(at(&step, [4, 1])[0] < 128 && at(&step, [6, 1])[0] > 128, "both sides of a step lean away from it");
    assert_eq!(at(&step, [0, 1])[3], 0, "it stays clear");
}
