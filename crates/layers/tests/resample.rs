//! Pictures in another size, and turned.
mod common;

use common::*;
use kiln_layers::Pixels;
use kiln_layers::resample::{Moved, moved, resized};

const STILL: Moved = Moved { by: [0.0; 2], scale: [1.0; 2], turn: 0.0, smooth: true };

/// Without the colours that nobody can see.
fn seen(pixels: &Pixels) -> Vec<[u8; 4]> {
    pixels.read(pixels.area()).into_iter().map(|pixel| if pixel[3] == 0 { [0; 4] } else { pixel }).collect()
}

#[test]
fn nothing_changes_when_nothing_is_asked() {
    let own = busy(1);
    assert_eq!(seen(&moved(&own, &STILL)), seen(&own));
    assert_eq!(seen(&resized(&own, SIZE, true)), seen(&own));
}

#[test]
fn a_half_turn_is_two_flips() {
    let own = busy(1);
    let turned = moved(&own, &Moved { turn: 180.0, smooth: false, ..STILL });
    assert_eq!(seen(&turned), seen(&moved(&own, &Moved { scale: [-1.0, -1.0], smooth: false, ..STILL })));
}

#[test]
fn hard_pixels_stay_hard_and_smooth_ones_mix() {
    let two = Pixels::from_rows([2, 1], &[RED, BLUE]).unwrap();
    let hard = resized(&two, [6, 2], false);
    assert_eq!(hard.read(hard.area())[..6], [RED, RED, RED, BLUE, BLUE, BLUE]);
    let soft = resized(&two, [6, 1], true).get([3, 0]);
    assert!(soft != RED && soft != BLUE, "{soft:?}");
}

#[test]
fn a_picture_made_smaller_skips_no_pixel() {
    let rows: Vec<_> = (0..64).map(|n| if n % 2 == 0 { [0, 0, 0, 255] } else { [255; 4] }).collect();
    let small = resized(&Pixels::from_rows([64, 1], &rows).unwrap(), [4, 1], true);
    assert!(small.read(small.area())[1..3].iter().all(|pixel| pixel[0].abs_diff(128) < 12), "stripes become grey");
}

#[test]
fn a_size_of_nothing_is_empty() {
    assert_eq!(resized(&busy(1), [0, 4], true).size(), [0, 4]);
    assert_eq!(moved(&Pixels::new([0, 100]), &Moved { scale: [0.1; 2], ..STILL }).size(), [0, 100]);
    assert_eq!(resized(&Pixels::new([0, 0]), [3, 3], true).get([1, 1]), [0; 4]);
}
