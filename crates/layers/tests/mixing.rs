//! Tests of mixing layers on the processor: what each setting does to the picture.

mod common;

use common::{BLUE, RED, SIZE, block, busy, canvas, folder, id, paint, picture};
use kiln_base::blend::{Blend, BlendSpace};
use kiln_layers::correction::Correction;
use kiln_layers::{Area, Kind, Layer, Layers, Made, Mask, Pixels, shows};

const WHOLE: Area = Area::new(0, 0, 100, 80);
const LEFT: Area = Area::new(0, 0, 50, 80);
const TOP: Area = Area::new(0, 0, 100, 40);

/// A canvas of a red layer and another one over it.
fn over_red(layer: Layer) -> Layers {
    canvas(vec![(paint("red", block(RED, WHOLE)), None), (layer, None)])
}

#[test]
fn one_layer_is_its_own_picture() {
    for space in [BlendSpace::Linear, BlendSpace::Gamma] {
        let mut layers = canvas(vec![(paint("a", busy(1)), None)]);
        layers.space = space;
        let (shown, own) = (picture(&layers), busy(1));
        // Nothing is left of the colour of a pixel that is clear.
        assert_eq!(shown, own.map(|pixel| if pixel[3] == 0 { [0; 4] } else { pixel }));
        assert!(layers.is_plain());
    }
}

#[test]
fn what_is_hidden_changes_nothing() {
    for change in [|layer: &mut Layer| layer.shown = false, |layer: &mut Layer| layer.opacity = 0.0] {
        let mut layer = paint("b", busy(2));
        change(&mut layer);
        assert_eq!(picture(&over_red(layer)), block(RED, WHOLE));
    }
    let hidden = Layer { shown: false, ..folder("f", false) };
    let layers = canvas(vec![(paint("red", block(RED, WHOLE)), None), (paint("in", busy(2)), Some(2)), (hidden, None)]);
    assert_eq!(picture(&layers), block(RED, WHOLE));
}

#[test]
fn a_mask_hides_where_it_is_dark() {
    let mut mask = Mask::open(SIZE);
    mask.pixels.write(LEFT, &[[0, 0, 0, 255]; 50 * 80]);
    let layer = Layer { mask: Some(mask.clone()), ..paint("blue", block(BLUE, WHOLE)) };
    let shown = picture(&over_red(layer.clone()));
    assert_eq!((shown.get([49, 3]), shown.get([50, 3])), (RED, BLUE));
    mask.on = false;
    assert_eq!(picture(&over_red(Layer { mask: Some(mask), ..layer })), block(BLUE, WHOLE));
    assert_eq!([shows([255; 4]), shows([0, 0, 0, 255]), shows([255, 255, 255, 0]), shows([128; 4])], [255, 0, 0, 64]);
}

#[test]
fn a_clipped_layer_shows_only_on_the_one_below_it() {
    let low = paint("left", block(RED, LEFT));
    let top = Layer { clipped: true, ..paint("top", block(BLUE, TOP)) };
    let layers = canvas(vec![(low, None), (top.clone(), None), (Layer { opacity: 0.0, ..top.clone() }, None)]);
    let shown = picture(&layers);
    assert_eq!([shown.get([10, 10]), shown.get([60, 10]), shown.get([10, 60])], [BLUE, [0; 4], RED]);
    // Without a layer below it, or with a hidden one, nothing of it shows.
    assert!(picture(&canvas(vec![(top.clone(), None)])).is_empty());
    let hidden = Layer { shown: false, ..paint("left", block(RED, LEFT)) };
    assert!(picture(&canvas(vec![(hidden, None), (top, None)])).is_empty());
}

#[test]
fn a_folder_that_passes_through_changes_nothing() {
    let multiply = || Layer { blend: Blend::Multiply, ..paint("b", busy(2)) };
    let flat = over_red(multiply());
    let inside = |folder: Layer| canvas(vec![(paint("red", block(RED, WHOLE)), None), (multiply(), Some(2)), (folder, None)]);
    assert_eq!(picture(&inside(folder("f", false))), picture(&flat));
    // By itself there is nothing below it to darken.
    let isolated = picture(&inside(folder("f", true)));
    assert_eq!(isolated, picture(&over_red(paint("b", busy(2)))));
    assert!(!Layer { blend: Blend::Screen, ..folder("f", false) }.passes_through());
    assert!(!Layer { clipped: true, ..folder("f", false) }.passes_through());
}

#[test]
fn a_correction_changes_what_is_below_it() {
    let invert = || Layer::new("invert", Kind::Correction(Correction::Invert));
    let turned = [55, 235, 245, 255];
    assert_eq!(picture(&over_red(invert())), block(turned, WHOLE));
    let mut mask = Mask::open(SIZE);
    mask.pixels.write(LEFT, &[[0; 4]; 50 * 80]);
    let shown = picture(&over_red(Layer { mask: Some(mask), ..invert() }));
    assert_eq!((shown.get([49, 3]), shown.get([50, 3])), (RED, turned));
    // In a folder that is isolated, it changes nothing outside.
    let layers = canvas(vec![(paint("red", block(RED, WHOLE)), None), (invert(), Some(2)), (folder("f", true), None)]);
    assert_eq!(picture(&layers), block(RED, WHOLE));
    // What is clear stays clear.
    assert!(picture(&canvas(vec![(invert(), None)])).is_empty());
}

#[test]
fn what_is_only_to_look_at_goes_nowhere() {
    let layers = over_red(Layer { only_here: true, ..paint("sketch", block(BLUE, LEFT)) });
    let mut made = Made::default();
    assert_eq!(layers.picture(&mut made, None).get([5, 5]), BLUE);
    assert_eq!(layers.picture_to_give(&mut made, None), block(RED, WHOLE));
}

#[test]
fn some_layers_alone() {
    let layers = canvas(vec![
        (paint("red", block(RED, WHOLE)), None),
        (paint("left", block(BLUE, LEFT)), Some(3)),
        (paint("top", block(RED, TOP)), Some(3)),
        (Layer { opacity: 0.0, ..folder("f", true) }, None),
    ]);
    let mut made = Made::default();
    let alone = layers.picture_of(&mut made, &[id(&layers, "left")]);
    assert_eq!(alone, block(BLUE, LEFT), "the folder around it does not count");
    assert!(layers.picture_of(&mut made, &[id(&layers, "f")]).is_empty(), "and by itself it does");
}

#[test]
fn a_place_on_the_picture() {
    let mut mask = Mask::open(SIZE);
    mask.pixels.write(TOP, &[[0, 0, 0, 255]; 100 * 40]);
    let layers = over_red(Layer { mask: Some(mask), ..paint("left", block(BLUE, LEFT)) });
    let mut made = Made::default();
    for (at, colour, name) in [([10, 60], BLUE, "left"), ([10, 10], RED, "red"), ([60, 60], RED, "red")] {
        assert_eq!(layers.seen_at(&mut made, at), colour);
        assert_eq!(layers.painted_at(at), Some(id(&layers, name)), "{at:?}");
    }
    assert_eq!((layers.seen_at(&mut made, [-1, 5]), layers.painted_at([-1, 5])), ([0; 4], None));
    let few = layers.seen_in(&mut made, kiln_layers::Area::new(-1, 60, 3, 1));
    assert_eq!(few, [[0; 4], BLUE, BLUE], "a few at once, those outside are clear");
}

#[test]
fn a_new_canvas_is_its_background() {
    let layers = Layers::blank(SIZE, [255; 4]);
    assert_eq!(picture(&layers), Pixels::filled(SIZE, [255; 4]));
    assert_eq!(layers.list().iter().map(|layer| &*layer.name).collect::<Vec<_>>(), ["Background", "Layer 1"]);
}

#[test]
fn what_a_correction_works_on() {
    let invert = Layer::new("invert", Kind::Correction(Correction::Invert));
    let list = |isolated| {
        canvas(vec![
            (paint("red", block(RED, WHOLE)), None),
            (paint("left", block(BLUE, LEFT)), Some(4)),
            (invert.clone(), Some(4)),
            (paint("above", block(BLUE, WHOLE)), Some(4)),
            (folder("f", isolated), None),
        ])
    };
    for (isolated, right) in [(false, RED), (true, [0; 4])] {
        let layers = list(isolated);
        let under = layers.picture_under(&mut Made::default(), id(&layers, "invert"));
        assert_eq!((under.get([5, 5]), under.get([60, 5])), (BLUE, right));
    }
}
