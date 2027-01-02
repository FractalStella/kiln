//! Putting line art, pixel art and photos right, and the ways to look at a picture.

use kiln_filters::looks::{Blind, Look, MOST_COLOURS, TONES, as_colour_blind, closeness, count, light_and_paint, look, tone_shares};
use kiln_filters::{Picture, Pixel, drop_corners, drop_strays, lines_only, repair};

/// A picture from rows of letters: a dot is clear, any other letter a colour of its own.
fn drawn(rows: &[&str]) -> Picture {
    let pixel = |letter: u8| if letter == b'.' { [0; 4] } else { [letter, letter, letter, 255] };
    Picture::new([rows[0].len(), rows.len()], rows.iter().flat_map(|row| row.bytes().map(pixel)).collect()).unwrap()
}

fn read(picture: &Picture) -> Vec<String> {
    let letter = |pixel: &Pixel| if pixel[3] == 0 { '.' } else { pixel[0] as char };
    picture.pixels.chunks_exact(picture.size[0]).map(|row| row.iter().map(letter).collect()).collect()
}

fn row(pixels: &[Pixel]) -> Picture {
    Picture::new([pixels.len(), 1], pixels.to_vec()).unwrap()
}

#[test]
fn paper_goes_and_lines_stay() {
    let was = row(&[[250, 248, 240, 255], [20, 20, 25, 255], [140, 190, 240, 255], [0, 0, 0, 0]]);
    let mut clean = was.clone();
    lines_only(&mut clean, 0.85, true);
    let there: Vec<u8> = clean.pixels.iter().map(|pixel| pixel[3]).collect();
    assert_eq!(there, [0, 255, 0, 0], "paper, ink, blue pencil, nothing");
    let mut kept = was;
    lines_only(&mut kept, 0.85, false);
    let [r, _, b, there] = kept.pixels[2];
    assert!(there > 0 && b > r, "the pencil stays blue");
}

#[test]
fn stray_pixels_go_and_dither_stays() {
    let mut picture = drawn(&["aaaaaa", "aabaaa", "aaaaaa", "ababab", "bababa", "ababab"]);
    drop_strays(&mut picture);
    assert_eq!(read(&picture), ["aaaaaa", "aaaaaa", "aaaaaa", "ababab", "bababa", "ababab"]);
}

#[test]
fn double_corners_go_and_filled_shapes_keep_theirs() {
    let mut line = drawn(&["x.....", "xx....", ".xx...", "..xxxx", "......"]);
    drop_corners(&mut line);
    assert!(read(&line).concat().matches('x').count() <= 7, "{:?}", read(&line));
    let shape = ["......", ".xxxx.", ".xxxx.", ".xxxx.", "......"];
    let mut full = drawn(&shape);
    drop_corners(&mut full);
    assert_eq!(read(&full), shape);
}

const SIDE: usize = 64;

/// 255 from one place to another, across and down.
fn hole(from: usize, to: usize) -> Vec<u8> {
    let is_in = |n: usize| (from..to).contains(&n);
    (0..SIDE * SIDE).map(|n| if is_in(n % SIDE) && is_in(n / SIDE) { 255 } else { 0 }).collect()
}

/// Stripes of four pixels, with a red blot.
fn stripes(blot: std::ops::Range<usize>) -> Picture {
    let pixel = |n: usize| match [n % SIDE, n / SIDE] {
        [x, y] if blot.contains(&x) && blot.contains(&y) => [255, 0, 0, 255],
        [x, _] if x / 4 % 2 == 0 => [20, 40, 200, 255],
        _ => [240, 240, 240, 255],
    };
    Picture::new([SIDE, SIDE], (0..SIDE * SIDE).map(pixel).collect()).unwrap()
}

#[test]
fn a_blot_is_filled_with_the_pattern_round_it() {
    let (mut picture, whole) = (stripes(26..38), stripes(0..0));
    repair(&mut picture, &hole(25, 39), 20);
    let wrong = picture.pixels.iter().zip(&whole.pixels).filter(|(a, b)| a[0].abs_diff(b[0]) > 60).count();
    assert!(wrong < 20, "{wrong} of 196 pixels are not of the stripes");
    assert_eq!(picture.pixels[..SIDE * 25], whole.pixels[..SIDE * 25], "what the mask leaves out stays");
}

#[test]
fn nothing_to_fill_or_nothing_to_fill_it_from_changes_nothing() {
    let was = stripes(10..20);
    for cover in [hole(0, 0), hole(0, SIDE)] {
        let mut picture = was.clone();
        repair(&mut picture, &cover, 10);
        assert_eq!(picture.pixels, was.pixels);
    }
}

fn seen(pixels: &[Pixel], by: Look) -> Vec<Pixel> {
    let mut picture = row(pixels);
    look(&mut picture, by);
    picture.pixels
}

const GREY: Pixel = [90, 90, 90, 255];

#[test]
fn a_value_check_weighs_colours_as_light_does() {
    // Far apart in value, though taking the saturation away would make all three the same.
    let greys = seen(&[[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255], GREY], Look::Grey);
    assert_eq!(greys.iter().map(|pixel| pixel[0]).collect::<Vec<_>>(), [127, 220, 76, 90]);
}

#[test]
fn three_tones_say_how_much_each_takes() {
    let mut picture = row(&[[0, 0, 0, 255], [0, 0, 0, 255], [0, 0, 0, 255], [255; 4]]);
    look(&mut picture, Look::Tones);
    assert_eq!(tone_shares(&picture), [0.75, 0.0, 0.25]);
    assert_eq!((picture.pixels[0][0], picture.pixels[3][0]), (TONES[0], TONES[2]));
    assert_eq!(tone_shares(&row(&[[0; 4]])), [0.0; 3], "a clear picture has none");
}

#[test]
fn each_look_shows_one_thing() {
    assert_eq!(seen(&[[1, 1, 1, 255], [2, 2, 2, 255]], Look::Mirrored), [[2, 2, 2, 255], [1, 1, 1, 255]]);
    assert_eq!(seen(&[[200, 10, 10, 255], [0; 4]], Look::Silhouette), [[0, 0, 0, 255], [255; 4]]);
    assert_eq!(seen(&[[20, 0, 0, 255], GREY], Look::Saturation), [[20, 20, 20, 255], [0, 0, 0, 255]]);
    assert_eq!(seen(&[GREY; 200], Look::Blurred), [GREY; 200]);
}

#[test]
fn colour_blindness_brings_red_and_green_together_and_leaves_grey() {
    for blind in [Blind::RedGreen, Blind::RedGreenDark, Blind::BlueYellow] {
        let mut grey = row(&[GREY]);
        as_colour_blind(&mut grey, blind);
        assert!(grey.pixels[0][..3].iter().all(|v| v.abs_diff(GREY[0]) <= 1), "{blind:?}: {:?}", grey.pixels[0]);
    }
    let mut red = row(&[[255, 0, 0, 255]]);
    as_colour_blind(&mut red, Blind::RedGreen);
    assert!(red.pixels[0][1] > 100, "red gains green: {:?}", red.pixels[0]);
}

#[test]
fn a_picture_is_counted_and_measured() {
    assert_eq!(count(&[[0; 4], [1, 2, 3, 255], [1, 2, 3, 90], [4, 5, 6, 255]]), (2, 2));
    let many: Vec<Pixel> = (0..MOST_COLOURS as u32 + 500).map(|n| [n as u8, (n >> 8) as u8, (n >> 16) as u8, 255]).collect();
    assert_eq!(count(&many).0, MOST_COLOURS + 1);
    let [light, painted] = light_and_paint(&[[255; 4], [0; 4]]);
    assert!((light - 1.0).abs() < 0.001 && (painted - 0.5).abs() < 0.001, "{light} {painted}");
    assert_eq!(light_and_paint(&[]), [0.0; 2]);
}

#[test]
fn the_same_colours_are_close_and_others_are_not() {
    let (red, blue) = ([([200, 30, 30], 1.0)], [([0, 200, 220], 1.0)]);
    assert!(closeness(&red, &red) > 0.95 && closeness(&red, &blue) < 0.1);
    assert_eq!(closeness(&red, &[]), 0.0);
}
