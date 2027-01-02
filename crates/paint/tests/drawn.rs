//! Tests of what is drawn with other things than one plain brush: hard pixels, shapes, symmetry, and the edges of a canvas that
//! repeats.

mod common;

use common::{BLUE, RED, SIZE, simple, stroke};
use kiln_brushes::Pen;
use kiln_brushes::hard::Tip;
use kiln_brushes::shapes::{Outline, Shape};
use kiln_layers::{Layers, Pixels};
use kiln_paint::{Drawing, End, Layout, On, Painting};

/// A canvas with an empty layer to paint on.
fn empty() -> (Painting, On) {
    let mut layers = simple();
    let layer = layers.list()[1].id;
    *layers.get_mut(layer).unwrap().paint().unwrap() = Pixels::new(SIZE);
    (Painting::new(layers), On { layer, mask: false })
}

fn of(painting: &Painting, on: On) -> &Pixels {
    painting.layers().get(on.layer).unwrap().pixels().unwrap()
}

fn covered(pixels: &Pixels) -> usize {
    pixels.read(pixels.area()).iter().filter(|pixel| pixel[3] > 0).count()
}

fn end(x: i32, y: i32) -> End {
    End { at: (x as f32, y as f32), pixel: [x, y] }
}

fn mirror(layers: &mut Layers) {
    layers.change_rulers(None, |rulers| rulers.symmetry.across = true);
}

const SQUARE: Tip = Tip { size: 1, round: false };
const LINE: Shape = Shape { outline: Outline::Line, tip: SQUARE, filled: false, arrow: false };

#[test]
fn a_pencil_line_is_one_step() {
    let (mut painting, on) = empty();
    painting.press_hard(SQUARE, Some(RED), false, on, &Pen::mouse((10.5, 10.5), 0.0)).unwrap();
    painting.follow(&Pen::mouse((60.2, 10.9), 0.1));
    painting.lift(0.2);
    assert_eq!(covered(of(&painting, on)), 51);
    let mut step = painting.take_step().unwrap();
    assert!(painting.take_step().is_none());
    painting.press_hard(SQUARE, None, true, on, &Pen::mouse((20.5, 10.5), 1.0)).unwrap();
    painting.lift(1.1);
    assert_eq!(covered(of(&painting, on)), 50, "the eraser takes a pixel away");
    let mut erased = painting.take_step().unwrap();
    painting.turn(&mut erased.before);
    painting.turn(&mut step.before);
    assert_eq!(covered(of(&painting, on)), 0);
}

#[test]
fn a_shape_is_drawn_again_until_the_pen_lifts() {
    let (mut painting, on) = empty();
    let pen = Pen::mouse((10.0, 10.0), 0.0);
    painting.press_shape(LINE, false, Some(RED), on, (end(10, 10), &pen)).unwrap();
    painting.shape_to(end(90, 70), 1.0, false);
    painting.shape_to(end(30, 12), 1.0, true);
    assert_eq!(covered(of(&painting, on)), 21, "what was drawn first is gone, and it is level");
    painting.cancel();
    assert_eq!(covered(of(&painting, on)), 0);
    assert!(painting.take_step().is_none());
    // With soft edges it ends where the hand is, and not on a pixel.
    let soft = Shape { tip: Tip { size: 4, round: true }, ..LINE };
    painting.press_shape(soft, true, Some(RED), on, (end(10, 10), &pen)).unwrap();
    painting.shape_to(End { at: (50.5, 10.0), pixel: [50, 10] }, 1.0, false);
    painting.lift(0.5);
    assert!(of(&painting, on).get([30, 10])[3] == 255 && painting.take_step().is_some());
}

#[test]
fn every_way_to_draw_follows_the_symmetry() {
    let mirrored = |draw: &dyn Fn(&mut Painting, On)| {
        let (mut painting, on) = empty();
        painting.change(true, mirror);
        draw(&mut painting, on);
        let pixels = of(&painting, on);
        assert!(covered(pixels) > 0);
        let [w, h] = SIZE.map(|side| side as i32);
        // Not the last bit: a brush counts its soft edge from the other side.
        let same = |x: i32, y: i32| pixels.get([x, y])[3].abs_diff(pixels.get([w - 1 - x, y])[3]) <= 2;
        assert!((0..h).all(|y| (0..w).all(|x| same(x, y))));
    };
    mirrored(&|painting, on| {
        painting.press_hard(SQUARE, Some(RED), false, on, &Pen::mouse((10.5, 10.5), 0.0)).unwrap();
        painting.follow(&Pen::mouse((60.5, 40.5), 0.1));
        painting.lift(0.2);
    });
    mirrored(&|painting, on| {
        let soft = Shape { tip: Tip { size: 4, round: true }, ..LINE };
        painting.press_shape(soft, true, Some(RED), on, (end(10, 10), &Pen::mouse((10.0, 10.0), 0.0))).unwrap();
        painting.shape_to(end(50, 60), 1.0, false);
        painting.lift(0.5);
    });
    // A hidden layer of rulers copies nothing.
    let (mut painting, on) = empty();
    painting.change(true, mirror);
    let rulers = painting.layers().list().last().unwrap().id;
    painting.change(true, |layers| layers.get_mut(rulers).unwrap().shown = false);
    painting.press_hard(SQUARE, Some(RED), false, on, &Pen::mouse((10.5, 10.5), 0.0)).unwrap();
    painting.lift(0.2);
    assert_eq!(covered(of(&painting, on)), 1);
}

#[test]
fn a_brush_stroke_comes_in_on_the_other_side() {
    let (mut painting, on) = empty();
    painting.goes_round = true;
    // It begins right at the upper edge.
    stroke(&mut painting, on, BLUE, 0.0).unwrap();
    let pixels = of(&painting, on);
    let bottom = SIZE[1] as i32 - 1;
    assert!(pixels.get([60, 0])[3] > 0 && pixels.get([60, bottom])[3] > 0);
    assert!(painting.take_step().is_some() && painting.take_step().is_none(), "all copies are one step");
}

#[test]
fn nothing_is_drawn_on_a_layer_of_rulers() {
    let (mut painting, _) = empty();
    painting.change(true, mirror);
    let on = On { layer: painting.layers().list().last().unwrap().id, mask: false };
    let pen = Pen::mouse((10.0, 10.0), 0.0);
    assert!(stroke(&mut painting, on, BLUE, 30.0).is_err());
    assert!(painting.press_hard(SQUARE, Some(RED), false, on, &pen).is_err());
    assert!(painting.press_shape(LINE, false, Some(RED), on, (end(10, 10), &pen)).is_err());
}

#[test]
fn what_is_usual_of_a_layout_is_not_written() {
    let (mut drawing, _) = Drawing::new("Hero", simple());
    assert_eq!(drawing.layout(), Layout::default());
    let other = drawing.other.clone();
    let layout = Layout { grid_step: 8, bleed_mm: 6.1, margin_mm: 0.0, hard_pixels: true };
    drawing.set_layout(layout);
    assert_eq!(drawing.layout(), layout);
    assert_eq!(drawing.other["bleed_mm"], serde_json::json!(6.1));
    drawing.set_layout(Layout::default());
    assert!(drawing.other == other);
}
