//! Flat colours under made-up line art: boxes with and without gaps, scribbled roughly.

use std::ops::Range;

use kiln_filters::flats::{BACKGROUND, Lines, NONE};
use kiln_filters::{Picture, Pixel};

const W: usize = 300;
const H: usize = 200;
const LINE: Pixel = [20, 20, 20, 255];

/// White paper to draw on, and the map of the strokes on it.
struct Page {
    pixels: Vec<Pixel>,
    strokes: Vec<u8>,
}

impl Page {
    fn new() -> Page {
        Page { pixels: vec![[255; 4]; W * H], strokes: vec![NONE; W * H] }
    }
    fn line(&mut self, x: Range<usize>, y: Range<usize>) {
        for i in y.flat_map(|y| x.clone().map(move |x| y * W + x)) {
            self.pixels[i] = LINE;
        }
    }
    /// A box drawn with a 3 pixel line, open for `gap` pixels in the middle of its right side.
    fn open_box(&mut self, x: Range<usize>, y: Range<usize>, gap: usize) {
        let middle = (y.start + y.end) / 2;
        self.line(x.start..x.end, y.start..y.start + 3);
        self.line(x.start..x.end, y.end - 3..y.end);
        self.line(x.start..x.start + 3, y.clone());
        self.line(x.end - 3..x.end, y.start..middle - gap / 2);
        self.line(x.end - 3..x.end, middle + gap.div_ceil(2)..y.end);
    }
    fn stroke(&mut self, colour: u8, x: Range<usize>, y: usize) {
        for i in (y..y + 4).flat_map(|y| x.clone().map(move |x| y * W + x)) {
            self.strokes[i] = colour;
        }
    }
    fn picture(&self) -> Picture {
        Picture::new([W, H], self.pixels.clone()).unwrap()
    }
    fn colour(&self) -> Vec<u8> {
        let lines = Lines::read(&self.picture(), &|| false).unwrap();
        lines.colour(&self.strokes, &|| false).unwrap()
    }
}

fn at(out: &[u8], x: usize, y: usize) -> u8 {
    out[y * W + x]
}

#[test]
fn a_stroke_fills_its_box_and_nothing_else() {
    let mut page = Page::new();
    page.open_box(60..160, 50..150, 0);
    page.stroke(7, 80..130, 100);
    let out = page.colour();
    for (x, y) in [(66, 56), (153, 56), (66, 143), (153, 143), (110, 70)] {
        assert_eq!(at(&out, x, y), 7, "inside at {x}, {y}");
    }
    for (x, y) in [(5, 5), (50, 100), (170, 100), (290, 190), (110, 40)] {
        assert_eq!(at(&out, x, y), BACKGROUND, "outside at {x}, {y}");
    }
}

#[test]
fn colour_does_not_leak_through_a_gap() {
    let mut page = Page::new();
    page.open_box(60..160, 50..150, 24);
    page.stroke(3, 80..130, 100);
    let out = page.colour();
    assert_eq!(at(&out, 150, 100), 3);
    assert_eq!(at(&out, 175, 100), BACKGROUND);
    assert_eq!(at(&out, 280, 100), BACKGROUND);
}

#[test]
fn two_colours_meet_at_the_line_between_them() {
    let mut page = Page::new();
    page.open_box(40..150, 50..150, 0);
    page.open_box(147..260, 50..150, 0);
    page.stroke(1, 60..120, 90);
    page.stroke(2, 170..230, 110);
    let out = page.colour();
    assert_eq!(at(&out, 143, 60), 1);
    assert_eq!(at(&out, 153, 140), 2);
}

#[test]
fn a_closed_pocket_in_a_shape_is_filled_unless_it_has_a_background_stroke() {
    let mut page = Page::new();
    page.open_box(40..260, 20..180, 0);
    page.open_box(130..160, 90..120, 0);
    page.stroke(5, 60..240, 50);
    assert_eq!(at(&page.colour(), 145, 105), 5);
    page.stroke(BACKGROUND, 140..150, 103);
    let out = page.colour();
    assert_eq!(at(&out, 145, 105), BACKGROUND);
    assert_eq!(at(&out, 100, 150), 5);
}

#[test]
fn lines_on_a_transparent_layer_read_as_on_white_paper() {
    let mut page = Page::new();
    page.open_box(60..160, 50..150, 10);
    page.stroke(9, 80..130, 100);
    let on_paper = page.colour();
    page.pixels.iter_mut().filter(|pixel| pixel[0] == 255).for_each(|pixel| *pixel = [0; 4]);
    assert_eq!(page.colour(), on_paper);
}

#[test]
fn a_big_picture_is_answered_at_its_own_size() {
    const N: usize = 1500;
    let mut pixels = vec![[255; 4]; N * 1000];
    let mut strokes = vec![NONE; N * 1000];
    for y in 200..800 {
        for x in 200..900 {
            let i = y * N + x;
            if !(210..890).contains(&x) || !(210..790).contains(&y) {
                pixels[i] = LINE;
            } else if y == 500 && (300..600).contains(&x) {
                strokes[i] = 1;
            }
        }
    }
    let picture = Picture::new([N, 1000], pixels).unwrap();
    let out = Lines::read(&picture, &|| false).unwrap().colour(&strokes, &|| false).unwrap();
    assert_eq!(out.len(), N * 1000);
    assert_eq!((out[230 * N + 230], out[770 * N + 870], out[500 * N + 1000]), (1, 1, BACKGROUND));
}

#[test]
fn no_strokes_no_lines_and_no_picture() {
    let page = Page::new();
    assert!(page.colour().iter().all(|c| *c == BACKGROUND));
    let mut page = Page::new();
    page.stroke(4, 100..200, 100);
    assert_eq!(page.colour().len(), W * H);
    assert!(Lines::read(&Picture::new([0, 0], vec![]).unwrap(), &|| false).is_none());
}

#[test]
fn it_stops_when_asked() {
    let mut page = Page::new();
    page.open_box(60..160, 50..150, 0);
    page.stroke(1, 80..130, 100);
    assert!(Lines::read(&page.picture(), &|| true).is_none());
    let lines = Lines::read(&page.picture(), &|| false).unwrap();
    assert!(lines.colour(&page.strokes, &|| true).is_none());
}

#[test]
fn the_same_strokes_give_the_same_colours() {
    let mut page = Page::new();
    page.open_box(40..150, 50..150, 16);
    page.open_box(147..260, 50..150, 16);
    page.stroke(1, 60..120, 90);
    page.stroke(2, 170..230, 110);
    assert_eq!(page.colour(), page.colour());
}
