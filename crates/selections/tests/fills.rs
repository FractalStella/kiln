//! Tests of filling what a click found, and of gradients.

mod common;

use common::{BLUE, CLEAR, RED, SIZE, block};
use kiln_base::blend::BlendSpace;
use kiln_base::gradient::{Shape, tidy};
use kiln_layers::{Area, Pixels};
use kiln_selections::fill::{Paint, fill};
use kiln_selections::find::{Reach, touching};
use kiln_selections::gradient::Gradient;

const REACH: Reach = Reach { tolerance: 0.1, gap: 0, grow: 0 };

#[test]
fn a_fill_stays_in_its_area() {
    let mut pixels = block(Area::new(20, 20, 30, 30));
    let region = touching(&pixels, [25, 25], REACH, pixels.area()).unwrap();
    let paint = Paint { colour: Some([BLUE[0], BLUE[1], BLUE[2]]), space: BlendSpace::default() };
    let whole = pixels.area();
    fill(&mut pixels, &region, [25, 25], paint, true, whole);
    assert_eq!([[20, 20], [49, 49], [50, 50]].map(|at| pixels.get(at)), [BLUE, BLUE, CLEAR]);
    let region = touching(&pixels, [25, 25], REACH, pixels.area()).unwrap();
    fill(&mut pixels, &region, [25, 25], Paint { colour: None, ..paint }, true, whole);
    assert!(pixels.drawn().is_empty(), "no colour takes the paint away");
}

fn gradient(shape: Shape, dots: bool) -> Gradient {
    Gradient { shape, stops: tidy(&[], [RED, BLUE]), dots, from: [10, 40], to: [90, 40] }
}

#[test]
fn a_gradient_goes_from_one_colour_to_the_other() {
    for shape in [Shape::Linear, Shape::Radial] {
        let mut pixels = Pixels::new(SIZE);
        gradient(shape, false).lay(&mut pixels, Area::whole(SIZE), BlendSpace::default());
        let red: Vec<u8> = (10..=90).map(|x| pixels.get([x, 40])[0]).collect();
        assert!(red.is_sorted_by(|a, b| a >= b), "{shape:?}");
        assert_eq!((pixels.get([10, 40]), pixels.get([90, 40])), (RED, BLUE), "{shape:?}");
    }
}

#[test]
fn a_gradient_of_dots_has_only_its_colours_and_keeps_to_its_area() {
    let mut pixels = Pixels::new(SIZE);
    let area = Area::new(0, 0, 100, 30);
    gradient(Shape::Linear, true).lay(&mut pixels, area, BlendSpace::default());
    assert!(pixels.read(area).iter().all(|pixel| [RED, BLUE].contains(pixel)));
    assert!(pixels.read(Area::new(0, 30, 100, 50)).iter().all(|pixel| *pixel == CLEAR));
}
