use super::*;

const SIDE: i32 = 11;
const RED: [u8; 4] = [255, 0, 0, 255];

/// A red square of 3 pixels in the middle of nothing.
fn square() -> Img {
    let mut img = Img::new(SIDE, SIDE);
    for i in 0..(SIDE * SIDE) as usize {
        let (x, y) = (i as i32 % SIDE, i as i32 / SIDE);
        if (4..7).contains(&x) && (4..7).contains(&y) {
            img.d[i * 4..i * 4 + 4].copy_from_slice(&RED);
        }
    }
    img
}
fn at(img: &Img, x: i32, y: i32) -> [u8; 4] {
    pixel(img, (y * img.w + x) as usize)
}
fn plain(c: [u8; 4], w: i32, h: i32) -> Img {
    Img { w, h, d: c.repeat((w * h) as usize) }
}
fn still() -> Moved {
    Moved { by: [0.0; 2], scale: 1.0, turn: 0.0, flip: [false; 2], smooth: true }
}

#[test]
fn a_blend_uses_its_mode_opacity_and_mask() {
    let (lower, upper) = (plain([200, 100, 50, 255], 4, 2), plain([128, 128, 128, 255], 4, 2));
    let multiplied = at(&blend(lower.clone(), &upper, None, 1, 1.0), 0, 0);
    assert!(multiplied[0].abs_diff(100) <= 1 && multiplied[1].abs_diff(50) <= 1, "{multiplied:?}");
    assert_eq!(blend(lower.clone(), &upper, None, 0, 0.0).d, lower.d);
    let mask = Mask { w: 4, h: 2, d: Arc::new([255, 0, 0, 0].repeat(2)) };
    let some = blend(lower, &upper, Some(mask), 0, 1.0);
    assert_eq!([at(&some, 0, 0), at(&some, 1, 0)], [[128, 128, 128, 255], [200, 100, 50, 255]]);
}

#[test]
fn a_smaller_picture_is_blended_in_the_middle() {
    let out = blend(plain([0, 0, 0, 255], 5, 5), &plain(RED, 1, 1), None, 0, 1.0);
    assert_eq!([at(&out, 2, 2), at(&out, 1, 2)], [RED, [0, 0, 0, 255]]);
}

#[test]
fn a_transform_moves_flips_and_turns_by_whole_pixels_exactly() {
    let mut img = square();
    assert_eq!(transform(&img, &still()).d, img.d);
    assert_eq!(at(&transform(&img, &Moved { by: [3.0, 0.0], ..still() }), 9, 5), RED);
    // One corner of its own to tell the sides apart.
    img.d[..4].copy_from_slice(&RED);
    assert_eq!(at(&transform(&img, &Moved { flip: [true, false], ..still() }), SIDE - 1, 0), RED);
    let turned = transform(&img, &Moved { turn: 90.0, smooth: false, ..still() });
    assert_eq!(at(&turned, SIDE - 1, 0), RED, "clockwise");
    assert_eq!(transform(&img, &Moved { scale: 0.5, ..still() }).w, SIDE, "the canvas keeps its size");
}

#[test]
fn sizes_follow_and_stay_within_reason() {
    let img = square();
    let twice = resize(&img, 2.0, false);
    assert_eq!((twice.w, twice.h, at(&twice, 8, 8), at(&twice, 7, 7)), (22, 22, RED, [0; 4]));
    let long = resize(&plain(RED, 4000, 1), 8.0, false);
    assert_eq!((long.w, long.h), (MAX_SIDE as i32, 2));
    let many = repeat(&img, [2, 3]);
    assert_eq!((many.w, many.h, at(&many, 5 + SIDE, 5 + SIDE * 2)), (22, 33, RED));
    assert_eq!(repeat(&plain(RED, 4096, 1), [16, 1]).w, 8192);
    assert_eq!(super::framed(&plain(RED, 8000, 1), [0, 0, 8000, 1], 512).w, 8192);
    let framed = framed(&img, [4, 4, 3, 3], 2);
    assert_eq!((framed.w, framed.h, at(&framed, 1, 1), at(&framed, 2, 2)), (7, 7, [0; 4], RED));
}

#[test]
fn an_outline_lies_outside_or_inside_the_edge() {
    let img = square();
    let ink = [0, 0, 255];
    let blue = [0, 0, 255, 255];
    let out = outline(&img, false, ink, 1.0, true);
    assert_eq!([at(&out, 3, 5), at(&out, 5, 5), at(&out, 2, 5)], [blue, RED, [0; 4]]);
    assert_eq!(at(&out, 3, 3)[3], 0, "sharp pixels leave the corner out");
    let inner = outline(&img, true, ink, 1.0, true);
    assert_eq!([at(&inner, 4, 5), at(&inner, 5, 5), at(&inner, 3, 5)], [blue, RED, [0; 4]]);
}

#[test]
fn a_shadow_lies_under_the_shape() {
    let img = square();
    let out = shadow(&img, [0, 0, 0], [2, 0], 0, 1.0, false);
    assert_eq!([at(&out, 6, 5), at(&out, 8, 5), at(&out, 3, 5)], [RED, [0, 0, 0, 255], [0; 4]]);
    assert_eq!(at(&shadow(&img, [0, 0, 0], [2, 0], 0, 1.0, true), 4, 5)[3], 0);
}

#[test]
fn a_rim_light_is_on_the_side_of_the_light_and_within_the_shape() {
    let lit = [255, 255, 255];
    let from_right = rim_light(&square(), lit, 0.0, [1.0, 0.0], 1.0);
    assert_eq!([at(&from_right, 6, 5), at(&from_right, 4, 5), at(&from_right, 7, 5)], [[255; 4], RED, [0; 4]]);
    let from_above = rim_light(&square(), lit, 90.0, [1.0, 0.0], 1.0);
    assert_eq!([at(&from_above, 5, 4), at(&from_above, 5, 6)], [[255; 4], RED]);
}

#[test]
fn channels_split_and_join_to_the_same_picture() {
    let img = Img { w: 2, h: 1, d: vec![10, 20, 30, 40, 50, 60, 70, 80] };
    assert_eq!(joined(channels(&img).map(Some)).unwrap().d, img.d);
    let [_, green, ..] = channels(&img);
    assert_eq!(joined([None, Some(green), None, None]).unwrap().d, [0, 20, 0, 255, 0, 60, 0, 255]);
    assert!(joined([None, None, None, None]).is_none());
}

#[test]
fn a_gradient_goes_from_edge_to_edge_or_outwards() {
    let ends = [[0, 0, 0], [255, 255, 255]];
    let across = gradient(0, ends, 0.0, [100.0, 20.0]);
    assert!(at(&across, 0, 10)[0] < 5 && at(&across, 99, 10)[0] > 250 && at(&across, 50, 0) == at(&across, 50, 19));
    let down = gradient(0, ends, 90.0, [20.0, 100.0]);
    assert!(at(&down, 10, 0)[0] < 5 && at(&down, 10, 99)[0] > 250);
    let round = gradient(1, ends, 0.0, [101.0, 101.0]);
    assert!(at(&round, 50, 50)[0] < 5 && at(&round, 0, 50)[0] > 245 && at(&round, 50, 0)[0] > 245);
}

#[test]
fn a_pattern_has_two_colours_and_a_plain_colour_one() {
    let inks = [RED, [0; 4]];
    let checks = pattern(Some(0), inks, 2, [8.0, 8.0]);
    assert_eq!([at(&checks, 0, 0), at(&checks, 2, 0), at(&checks, 2, 2)], [RED, [0; 4], RED]);
    assert!(pattern(None, [RED; 2], 1, [3.0, 3.0]).d == RED.repeat(9));
}
