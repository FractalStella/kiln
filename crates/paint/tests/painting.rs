//! Tests of painting on a canvas with undo.

mod common;

use common::{BLUE, RED, SIZE, simple, stroke};
use egui::Context;
use kiln_brushes::{Group, Pen, Setup, packs};
use kiln_layers::{Kind, Layer, Layers, Made, Mask, Pixels, Place};
use kiln_paint::view::View;
use kiln_paint::{On, Painting};

fn on(painting: &Painting, place: usize) -> On {
    On { layer: painting.layers().list()[place].id, mask: false }
}

#[test]
fn every_step_goes_back_and_forth_exactly() {
    let mut painting = Painting::new(simple());
    let top = on(&painting, 1);
    let mut states = vec![painting.layers().clone()];
    stroke(&mut painting, top, BLUE, 30.0).unwrap();
    states.push(painting.layers().clone());
    painting.change(true, |layers| layers.get_mut(top.layer).unwrap().opacity = 0.5);
    states.push(painting.layers().clone());
    let new = Layer::new("New", Kind::Paint(Pixels::new(SIZE)));
    painting.change(true, |layers| layers.add(new, Place::Above, top.layer)).flatten().unwrap();
    states.push(painting.layers().clone());
    let new = on(&painting, 2);
    stroke(&mut painting, new, RED, 60.0).unwrap();
    states.push(painting.layers().clone());
    painting.merge(&[painting.layers().list()[1].id, painting.layers().list()[2].id]).unwrap();
    states.push(painting.layers().clone());
    assert_eq!(painting.undo().past().done(), 5);
    for done in (0..=5).rev().chain(0..=5) {
        painting.go_to(done);
        assert!(*painting.layers() == states[done], "after {done} steps");
    }
}

#[test]
fn a_change_that_goes_on_is_one_step() {
    let mut painting = Painting::new(simple());
    let top = on(&painting, 1).layer;
    for opacity in [0.9, 0.7, 0.4] {
        painting.change(opacity == 0.4, |layers| layers.get_mut(top).unwrap().opacity = opacity);
    }
    assert_eq!(painting.undo().past().done(), 1);
    painting.go_to(0);
    assert_eq!(painting.layers().get(top).unwrap().opacity, 1.0);
    // Nothing changed, so there is nothing to undo.
    painting.change(true, |_| ());
    assert_eq!(painting.undo().past().done(), 0);
}

#[test]
fn a_stroke_that_is_taken_back_leaves_nothing() {
    let mut painting = Painting::new(simple());
    let (before, top) = (painting.layers().clone(), on(&painting, 1));
    let brush = packs::find(packs::USUAL).unwrap();
    let start = |painting: &mut Painting| {
        painting.press(brush, Setup::default(), top, &Pen::mouse((40.0, 40.0), 0.0), &Group::seeded(1)).unwrap();
        painting.follow(&Pen::mouse((90.0, 50.0), 0.1));
        painting.show();
        assert!(painting.is_drawing() && *painting.layers() != before);
    };
    start(&mut painting);
    // The layers stay as they are while it is drawn.
    assert!(painting.change(true, |layers| layers.remove(&[top.layer])).is_none());
    painting.cancel();
    assert!(!painting.is_drawing() && *painting.layers() == before);
    start(&mut painting);
    assert!(painting.go_to(0));
    assert!(*painting.layers() == before && painting.undo().past().done() == 0);
}

#[test]
fn a_mask_is_painted_and_the_layer_stays() {
    let mut layers = simple();
    let top = layers.list()[1].id;
    layers.get_mut(top).unwrap().mask = Some(Mask::open(SIZE));
    let mut painting = Painting::new(layers);
    let before = painting.layers().get(top).unwrap().clone();
    stroke(&mut painting, On { layer: top, mask: true }, [0; 3], 20.0).unwrap();
    let after = painting.layers().get(top).unwrap();
    assert_eq!(after.pixels(), before.pixels());
    assert_ne!(after.mask, before.mask);
}

#[test]
fn what_cannot_be_painted_says_why() {
    let mut layers = simple();
    let top = layers.list()[1].id;
    layers.get_mut(top).unwrap().lock_pixels = true;
    let mut painting = Painting::new(layers);
    let before = painting.layers().clone();
    assert!(stroke(&mut painting, On { layer: top, mask: false }, RED, 20.0).is_err());
    assert!(stroke(&mut painting, On { layer: top, mask: true }, RED, 20.0).is_err());
    assert!(stroke(&mut painting, On { layer: kiln_nodes::id::Id::random(), mask: false }, RED, 20.0).is_err());
    assert!(*painting.layers() == before && !painting.is_drawing());
}

#[test]
fn deleted_layers_come_back() {
    let mut painting = Painting::new(simple());
    let (before, top) = (painting.layers().clone(), on(&painting, 1).layer);
    assert!(painting.remove(&[top]));
    assert!(!painting.remove(&[painting.layers().list()[0].id]), "one has to stay");
    assert!(painting.removed().is_some());
    assert_eq!(painting.bring_back(), Some(top));
    assert!(*painting.layers() == before);
    assert_eq!(painting.bring_back(), None);
}

#[test]
fn few_colours_stay_few() {
    let mut layers = simple();
    let list = [[255, 255, 255], RED, BLUE];
    layers.set_colours(kiln_layers::few::FewColours::new(&list, None));
    let mut painting = Painting::new(layers);
    let top = on(&painting, 1);
    stroke(&mut painting, top, BLUE, 45.0).unwrap();
    let used = painting.layers().used_colours();
    assert!(used.iter().all(|(colour, _)| list.contains(colour)) && used.iter().any(|(colour, _)| *colour == BLUE), "{used:?}");
}

#[test]
fn without_a_graphics_card_the_processor_makes_the_picture() {
    let (ctx, mut view) = (Context::default(), View::default());
    let mut layers = simple();
    let mut shown = |layers: &Layers, is_sharp| {
        let mut id = None;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| id = Some(view.show(ui.ctx(), layers, None, is_sharp)));
        let sent = std::mem::take(&mut out.textures_delta.set);
        let pixels =
            sent.into_iter().find(|(sent, _)| Some(*sent) == id).and_then(|(_, deltas)| deltas.into_iter().next()).map(|delta| delta.image);
        (id.unwrap(), pixels)
    };
    let (first, pixels) = shown(&layers, true);
    let egui::ImageData::Color(image) = pixels.expect("it is sent once");
    let wanted = layers.picture(&mut Made::default(), None);
    for at in [[0, 0], [15, 15], [149, 89]] {
        let [r, g, b, a] = wanted.get(at);
        let color = egui::Color32::from_rgba_unmultiplied(r, g, b, a);
        assert_eq!(image.pixels()[at[1] as usize * SIZE[0] as usize + at[0] as usize], color, "{at:?}");
    }
    // Nothing changed, so nothing is sent.
    assert!(shown(&layers, true) == (first, None));
    let top = layers.list()[1].id;
    layers.get_mut(top).unwrap().shown = false;
    assert!(shown(&layers, true).1.is_some());
    assert!(shown(&layers, false).1.is_some());
}
