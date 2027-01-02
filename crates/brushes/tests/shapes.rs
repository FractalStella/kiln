//! Tests of hard pixels, of lines, arrows, boxes and ellipses, and of the copies of a stroke.
mod common;

use common::{CLEAR, RED, SIZE, covered};
use kiln_base::blend::BlendSpace;
use kiln_brushes::hard::{Ink, Tip, shape, trail};
use kiln_brushes::shapes::{Outline, Shape, even, even_pixels};
use kiln_brushes::{Pen, copies};
use kiln_layers::symmetry::{Symmetry, Turn};
use kiln_layers::{Pixel, Pixels};

const INK: [u8; 3] = [255, 0, 0];
const HARD: Ink = Ink { colour: Some(INK), lock_opacity: false, turns: &[Turn::NONE], goes_round: false };

fn square(size: i32) -> Tip {
    Tip { size, round: false }
}

fn outlined(outline: Outline, tip: Tip) -> Shape {
    Shape { outline, tip, filled: false, arrow: false }
}

/// A shape of hard pixels on an empty picture.
fn hard(what: &Shape, from: [i32; 2], to: [i32; 2]) -> Pixels {
    let mut pixels = Pixels::new(SIZE);
    let dots = shape(what, from, to, HARD.within(&pixels));
    HARD.lay(&mut pixels, &dots);
    pixels
}

fn smooth(what: &Shape, from: (f32, f32), to: (f32, f32)) -> Pixels {
    let mut pixels = Pixels::new(SIZE);
    what.draw(&mut pixels, from, to, Some(INK), false, BlendSpace::default());
    pixels
}

fn is_whole(pixels: &Pixels) -> bool {
    pixels.read(pixels.area()).iter().all(|pixel| [CLEAR, RED].contains(pixel))
}

#[test]
fn a_pencil_paints_whole_pixels_without_gaps() {
    for round in [false, true] {
        let mut pixels = Pixels::new(SIZE);
        HARD.lay(&mut pixels, &trail(Tip { size: 1, round }, [10, 10], [60, 30]));
        assert_eq!(covered(&pixels), 50, "one in each column, and not again where it began");
        assert!((11..=60).all(|x| (10..=30).any(|y| pixels.get([x, y]) == RED)));
        assert!(is_whole(&pixels));
    }
    let mut pixels = Pixels::new(SIZE);
    HARD.lay(&mut pixels, &trail(square(5), [50, 50], [50, 50]));
    assert_eq!(covered(&pixels), 25, "where it stays, it stamps");
    let mut round = Pixels::new(SIZE);
    HARD.lay(&mut round, &trail(Tip { size: 5, round: true }, [50, 50], [50, 50]));
    assert!(covered(&round) < 25 && round.get([50, 50]) == RED && round.get([48, 48]) == CLEAR);
}

#[test]
fn a_light_pen_makes_the_tip_smaller() {
    let tip = square(20);
    assert_eq!((tip.pressed(1.0).size, tip.pressed(0.0).size), (20, 5));
    assert_eq!(square(1).pressed(0.0).size, 1);
}

#[test]
fn hard_shapes_cover_what_they_should() {
    let (from, to) = ([20, 30], [59, 49]);
    let edge = outlined(Outline::Box, square(1));
    assert_eq!(covered(&hard(&edge, from, to)), 2 * 40 + 2 * 18);
    assert_eq!(covered(&hard(&Shape { filled: true, ..edge }, from, to)), 40 * 20);
    assert!(hard(&edge, from, to) == hard(&edge, to, from), "from any corner");
    let round = outlined(Outline::Ellipse, square(2));
    let (ring, full) = (hard(&round, from, to), hard(&Shape { filled: true, ..round }, from, to));
    assert!(ring.get([40, 40]) == CLEAR && full.get([40, 40]) == RED && ring.get([20, 40]) == RED);
    assert!(is_whole(&ring) && covered(&ring) < covered(&full) && covered(&full) < 40 * 20);
    let line = outlined(Outline::Line, square(1));
    assert_eq!(covered(&hard(&line, [0, 0], [9, 0])), 10);
    assert!(covered(&hard(&Shape { arrow: true, ..line }, [20, 30], [90, 30])) > 75);
}

#[test]
fn smooth_shapes_have_soft_edges_and_a_full_middle() {
    let edge = outlined(Outline::Ellipse, Tip { size: 6, round: true });
    let ring = smooth(&edge, (20.0, 20.0), (100.0, 80.0));
    assert!(!is_whole(&ring));
    assert!(ring.get([60, 50]) == CLEAR && ring.get([20, 50]) == RED);
    assert_eq!(smooth(&Shape { filled: true, ..edge }, (20.0, 20.0), (100.0, 80.0)).get([60, 50]), RED);
}

#[test]
fn an_eraser_and_a_layer_that_keeps_its_opacity() {
    let half: Pixel = [0, 0, 255, 128];
    let whole = outlined(Outline::Box, square(1));
    let whole = Shape { filled: true, ..whole };
    let over = |start: Pixel, ink: Ink| {
        let mut pixels = Pixels::filled(SIZE, start);
        let dots = shape(&whole, [10, 10], [20, 20], ink.within(&pixels));
        ink.lay(&mut pixels, &dots);
        pixels.get([15, 15])
    };
    assert_eq!(over(half, Ink { colour: None, ..HARD }), CLEAR);
    let locked = Ink { lock_opacity: true, ..HARD };
    assert_eq!((over(half, locked), over(CLEAR, locked)), ([255, 0, 0, 128], CLEAR));
    // The same with soft edges, also for the lines of an arrow, which lie on each other.
    let arrow = Shape { arrow: true, ..outlined(Outline::Line, Tip { size: 8, round: true }) };
    let mut pixels = Pixels::filled(SIZE, half);
    arrow.draw(&mut pixels, (20.0, 60.0), (150.0, 60.0), Some(INK), true, BlendSpace::default());
    assert!(pixels.read(pixels.area()).iter().all(|pixel| pixel[3] == 128));
    assert_eq!(pixels.get([100, 60]), [255, 0, 0, 128]);
    let before = pixels.clone();
    arrow.draw(&mut pixels, (20.0, 20.0), (150.0, 20.0), None, true, BlendSpace::default());
    assert!(pixels == before, "nothing can be taken away");
}

#[test]
fn hard_pixels_have_copies_and_go_round_the_edges() {
    let dots = |ink: Ink, at: [i32; 2]| {
        let mut pixels = Pixels::new(SIZE);
        ink.lay(&mut pixels, &trail(square(1), at, at));
        pixels
    };
    let turns = Symmetry { across: true, down: true, ..Symmetry::default() }.copies(SIZE);
    let four = dots(Ink { turns: &turns, ..HARD }, [3, 4]);
    assert_eq!(covered(&four), 4);
    assert!([[3, 4], [196, 4], [3, 115], [196, 115]].iter().all(|at| four.get(*at) == RED));
    let round = dots(Ink { goes_round: true, ..HARD }, [-2, 125]);
    assert!(covered(&round) == 1 && round.get([198, 5]) == RED);
    assert_eq!(covered(&dots(HARD, [-2, 125])), 0);
}

#[test]
fn sides_can_be_equal_and_lines_go_in_eight_directions() {
    assert_eq!(even_pixels(Outline::Box, [10, 10], [30, 4]), [30, -10]);
    let (x, y) = even(Outline::Line, (0.0, 0.0), (100.0, 8.0));
    assert!(y.abs() < 0.001 && x > 100.0);
    let (x, y) = even(Outline::Line, (0.0, 0.0), (50.0, -60.0));
    assert!((x + y).abs() < 0.001 && x > 0.0);
}

#[test]
fn a_stroke_has_a_copy_for_each_turn_and_side() {
    let turns = Symmetry { across: true, ..Symmetry::default() }.copies(SIZE);
    let pen = Pen { direction: 0.0, ..Pen::mouse((10.0, 20.0), 0.0) };
    let places = |goes_round| copies(&turns, goes_round, SIZE).iter().map(|copy| copy.pen(&pen).at).collect::<Vec<_>>();
    assert_eq!(places(false), [(10.0, 20.0), (190.0, 20.0)]);
    let all = places(true);
    assert_eq!((all.len(), all[0]), (18, (10.0, 20.0)));
    assert!(all.contains(&(210.0, 20.0)) && all.contains(&(10.0, -100.0)));
}
