use super::*;
use std::sync::Arc;

const SIDE: i32 = 64;

fn hole(from: i32, to: i32) -> Mask {
    let on = |i: i32| (from..to).contains(&(i % SIDE)) && (from..to).contains(&(i / SIDE));
    Mask { w: SIDE, h: SIDE, d: Arc::new((0..SIDE * SIDE).map(|i| if on(i) { 255 } else { 0 }).collect()) }
}

/// Stripes of four pixels, with a red blot in the middle.
fn stripes(blot: std::ops::Range<i32>) -> Img {
    let one = |i: i32| {
        let (x, y) = (i % SIDE, i / SIDE);
        if blot.contains(&x) && blot.contains(&y) {
            [255, 0, 0, 255]
        } else if x / 4 % 2 == 0 {
            [20, 40, 200, 255]
        } else {
            [240, 240, 240, 255]
        }
    };
    Img { w: SIDE, h: SIDE, d: (0..SIDE * SIDE).flat_map(one).collect() }
}

#[test]
fn a_blot_is_filled_with_the_pattern_round_it() {
    let out = repair(&stripes(26..38), &hole(25, 39), 20);
    let whole = stripes(0..0);
    let off = |i: usize| out.d[i * 4].abs_diff(whole.d[i * 4]);
    let wrong = (0..(SIDE * SIDE) as usize).filter(|i| off(*i) > 60).count();
    assert!(wrong < 20, "{wrong} of 196 pixels are not of the stripes");
    assert_eq!(out.d[..400], whole.d[..400], "what the mask leaves out stays");
}

#[test]
fn nothing_to_fill_or_nothing_to_fill_it_from_changes_nothing() {
    let img = stripes(10..20);
    assert_eq!(repair(&img, &hole(0, 0), 10).d, img.d);
    assert_eq!(repair(&img, &hole(0, SIDE), 10).d, img.d);
}
