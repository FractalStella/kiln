//! Tests of painting on a canvas, and of the steps for undo.

mod common;

use common::{BLUE, RED, SIZE, block, from_palette, received, simple, stroke};
use egui::Context;
use kiln_brushes::{Group, Pen, Setup, packs};
use kiln_layers::few::{FewColours, Own};
use kiln_layers::{Area, Kind, Layer, Layers, Made, Mask, Pixels, Place};
use kiln_nodes::id::Id;
use kiln_paint::view::View;
use kiln_paint::{On, Painting, Step};

fn steps_of(painting: &mut Painting) -> Vec<Step> {
    std::iter::from_fn(|| painting.take_step()).collect()
}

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
    let mut steps = steps_of(&mut painting);
    assert_eq!(steps.len(), 5);
    for done in (0..5).rev() {
        painting.turn(&mut steps[done].before);
        assert!(*painting.layers() == states[done], "after {done} steps");
    }
    for done in 1..=5 {
        painting.turn(&mut steps[done - 1].before);
        assert!(*painting.layers() == states[done], "after {done} steps again");
    }
    assert!(painting.take_step().is_none(), "undoing is no step");
}

#[test]
fn a_change_that_goes_on_is_one_step() {
    let mut painting = Painting::new(simple());
    let top = on(&painting, 1).layer;
    for opacity in [0.9, 0.7, 0.4] {
        painting.change(opacity == 0.4, |layers| layers.get_mut(top).unwrap().opacity = opacity);
    }
    let mut steps = steps_of(&mut painting);
    assert_eq!(steps.len(), 1);
    painting.turn(&mut steps[0].before);
    assert_eq!(painting.layers().get(top).unwrap().opacity, 1.0);
    // Nothing changed, so there is nothing to undo.
    painting.change(true, |_| ());
    assert!(painting.take_step().is_none());
}

#[test]
fn a_stroke_that_is_taken_back_leaves_nothing() {
    let mut painting = Painting::new(simple());
    let (before, top) = (painting.layers().clone(), on(&painting, 1));
    let brush = packs::usual();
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
    painting.change(true, |layers| layers.get_mut(top.layer).unwrap().opacity = 0.5);
    let mut step = painting.take_step().unwrap();
    start(&mut painting);
    painting.turn(&mut step.before);
    assert!(!painting.is_drawing() && *painting.layers() == before && painting.take_step().is_none());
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
    assert!(stroke(&mut painting, On { layer: Id::random(), mask: false }, RED, 20.0).is_err());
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
fn a_folder_that_becomes_a_layer_looks_the_same_and_can_be_brought_back() {
    let mut painting = Painting::new(simple());
    let top = on(&painting, 1).layer;
    assert_eq!(painting.flatten(top), None, "only a folder can");
    let folder = painting.change(true, |layers| layers.group(&[top])).flatten().unwrap();
    let whole = Area::whole(painting.layers().size());
    let picture = |painting: &Painting| painting.layers().picture(&mut Made::default(), None).read(whole);
    let before = picture(&painting);
    let layer = painting.flatten(folder).unwrap();
    assert!(!painting.layers().get(layer).unwrap().is_folder());
    assert!(picture(&painting) == before);
    assert!(painting.removed().is_some());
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

/// A canvas with a red square on the layer that is painted on, and that layer.
fn red_square(keeps_opacity: bool) -> (Painting, On) {
    let mut layers = Layers::blank(SIZE, [0; 4]);
    let top = layers.list()[1].id;
    let layer = layers.get_mut(top).unwrap();
    layer.keep_alpha = keeps_opacity;
    layer.paint().unwrap().write(kiln_layers::Area::new(0, 0, 60, 60), &[RED_PIXEL; 3600]);
    (Painting::new(layers), On { layer: top, mask: false })
}
const RED_PIXEL: [u8; 4] = [255, 0, 0, 255];

#[test]
fn an_eraser_takes_paint_from_a_layer_that_keeps_its_opacity() {
    let (mut painting, on) = red_square(true);
    let brush = packs::usual();
    for erase in [false, true] {
        let setup = Setup { colour: [0, 0, 255], erase, ..Setup::default() };
        painting.press(brush, setup, on, &Pen::mouse((30.0, 30.0), 0.0), &Group::seeded(1)).unwrap();
        painting.lift(0.1);
        let now = painting.layers().get(on.layer).unwrap().pixels().unwrap().get([30, 30]);
        assert_eq!(now, if erase { [0; 4] } else { [0, 0, 255, 255] });
    }
}

#[test]
fn a_steadied_stroke_ends_where_the_pen_did() {
    let (mut painting, on) = red_square(false);
    let mut brush = packs::usual().clone();
    brush.values.set(kiln_brushes::settings::key::STEADY, 95.0);
    let before = painting.layers().clone();
    let setup = Setup { colour: [0, 0, 255], ..Setup::default() };
    painting.press(&brush, setup, on, &Pen::mouse((5.0, 30.0), 0.0), &Group::seeded(1)).unwrap();
    painting.follow(&Pen::mouse((55.0, 30.0), 0.01));
    painting.show();
    assert!(*painting.layers() != before);
    assert!(*painting.settled() == before, "what is saved has no half of a stroke");
    painting.lift(0.02);
    assert_eq!(painting.layers().get(on.layer).unwrap().pixels().unwrap().get([55, 30]), [0, 0, 255, 255]);
    assert!(painting.settled() == painting.layers());
}

/// A canvas with a layer above its own that a wire brings, and that layer.
fn wired() -> (Painting, Id) {
    let mut layers = simple();
    let (top, hero) = (layers.list()[1].id, received("Hero"));
    let id = layers.add(hero, Place::Above, top).unwrap();
    (Painting::new(layers), id)
}

fn source(painting: &Painting, id: Id) -> Option<&Pixels> {
    match &painting.layers().get(id)?.kind {
        Kind::Received(received) => received.source(),
        _ => None,
    }
}

#[test]
fn what_a_wire_brings_is_no_step_and_undo_leaves_it() {
    let (mut painting, hero) = wired();
    painting.receive(hero, Some(block(BLUE, [5, 5])), 1);
    assert!(painting.take_step().is_none());
    let own = on(&painting, 1);
    stroke(&mut painting, own, RED, 40.0).unwrap();
    let mut step = painting.take_step().unwrap();
    painting.receive(hero, Some(block(RED, [50, 5])), 2);
    for _ in 0..2 {
        painting.turn(&mut step.before);
        assert!(source(&painting, hero) == Some(&block(RED, [50, 5])));
    }
    // It was cut after that stroke: undo of the stroke does not join it again.
    painting.lose(hero).unwrap();
    painting.turn(&mut step.before);
    assert!(painting.layers().get(hero).is_none());
}

#[test]
fn a_layer_that_was_made_ones_own_follows_again_after_undo() {
    let (mut painting, hero) = wired();
    painting.receive(hero, Some(block(BLUE, [5, 5])), 1);
    assert_eq!(painting.change(true, |layers| layers.to_paint(hero)), Some(true));
    let mut step = painting.take_step().unwrap();
    assert!(painting.layers().get(hero).unwrap().from.is_none());
    painting.turn(&mut step.before);
    assert!(painting.layers().get(hero).unwrap().from.is_some());
    painting.turn(&mut step.before);
    assert!(painting.layers().get(hero).unwrap().from.is_none());
}

#[test]
fn the_same_picture_again_changes_nothing_for_who_uses_the_canvas() {
    let (mut painting, hero) = wired();
    painting.receive(hero, Some(block(BLUE, [5, 5])), 1);
    let version = painting.version();
    painting.receive(hero, Some(block(BLUE, [5, 5])), 2);
    assert_eq!(painting.version(), version);
    let Kind::Received(_) = &painting.layers().get(hero).unwrap().kind else { panic!("it is one") };
    assert_eq!(painting.layers().get(hero).unwrap().brought.0, Some(2));
    painting.receive(hero, Some(block(RED, [5, 5])), 3);
    assert_ne!(painting.version(), version);
}

#[test]
fn a_picture_that_comes_during_a_stroke_stays_when_the_stroke_is_taken_back() {
    let (mut painting, hero) = wired();
    let on = on(&painting, 1);
    painting.press(packs::usual(), Setup::default(), on, &Pen::mouse((40.0, 40.0), 0.0), &Group::seeded(1)).unwrap();
    painting.receive(hero, Some(block(BLUE, [5, 5])), 1);
    assert!(painting.is_drawing());
    painting.cancel();
    assert!(source(&painting, hero) == Some(&block(BLUE, [5, 5])));
}

/// White and red, all that `simple` has, and the red one in this colour instead.
fn palette(red: [u8; 3]) -> Vec<Own> {
    static LIST: std::sync::LazyLock<Vec<Own>> =
        std::sync::LazyLock::new(|| FewColours::new(&[[255; 3], RED], None).unwrap().list().to_vec());
    vec![LIST[0], Own { colour: red, ..LIST[1] }]
}

/// The pixel in the red block.
fn in_block(painting: &Painting) -> [u8; 4] {
    painting.layers().list()[1].pixels().unwrap().get([15, 15])
}

/// A canvas that follows a palette, which was made blue since.
fn following() -> Painting {
    let mut painting = Painting::new(simple());
    painting.wire_palette(&from_palette());
    painting.receive_palette(Some(&palette(RED)), 1);
    assert_eq!(in_block(&painting), [200, 30, 20, 255]);
    assert!(painting.take_recoloured().is_empty());
    painting.receive_palette(Some(&palette(BLUE)), 2);
    painting
}

#[test]
fn a_canvas_follows_its_palette_without_a_step() {
    let mut painting = following();
    assert_eq!(in_block(&painting), [20, 60, 210, 255]);
    assert_eq!(painting.layers().palette.as_ref().and_then(|palette| palette.brought.0), Some(2));
    assert_eq!(painting.take_recoloured(), [[RED, BLUE]]);
    assert!(painting.take_recoloured().is_empty());
    assert!(painting.take_step().is_none(), "the step is the one of the node");
    painting.receive_palette(None, 3);
    assert_eq!(in_block(&painting), [20, 60, 210, 255], "what is there stays when nothing comes any more");
}

#[test]
fn a_canvas_that_loses_its_palette_is_as_before_when_nobody_touched_it() {
    let mut painting = following();
    let with = painting.layers().clone();
    let lost = painting.lose_palette().unwrap();
    assert!(*painting.layers() == simple_like(&with));
    painting.give_back_palette(lost);
    assert!(*painting.layers() == with);
    assert!(painting.lose_palette().is_some() && painting.lose_palette().is_none());
}

/// `simple` with the ids of these layers.
fn simple_like(with: &Layers) -> Layers {
    let mut list = simple().list().to_vec();
    list.iter_mut().zip(with.list()).for_each(|(layer, other)| layer.id = other.id);
    Layers::new(SIZE, with.space, list).unwrap()
}

#[test]
fn what_was_painted_since_stays_when_the_palette_goes() {
    let mut painting = following();
    let top = on(&painting, 1);
    stroke(&mut painting, top, BLUE, 60.0).unwrap();
    let pixels = painting.layers().list()[1].pixels().unwrap().clone();
    painting.lose_palette().unwrap();
    assert!(painting.layers().palette.is_none() && painting.layers().colours().is_none());
    assert_eq!(painting.layers().list()[1].pixels(), Some(&pixels));
}

/// The steps of undo from before the palette have to fit a canvas that follows one.
#[test]
fn undo_goes_through_a_change_of_the_palette() {
    let mut painting = Painting::new(simple());
    let top = on(&painting, 1);
    painting.change(true, |layers| layers.get_mut(top.layer).unwrap().opacity = 0.5);
    let mut step = painting.take_step().unwrap();
    painting.wire_palette(&from_palette());
    painting.receive_palette(Some(&palette(BLUE)), 1);
    painting.turn(&mut step.before);
    assert!(painting.layers().palette.is_some());
    assert_eq!(painting.layers().get(top.layer).unwrap().opacity, 1.0);
    assert!(painting.layers().used_colours().iter().all(|(colour, _)| [[255; 3], BLUE].contains(colour)));
}

#[test]
fn what_was_painted_before_a_palette_brought_anything_stays() {
    let mut painting = Painting::new(simple());
    painting.wire_palette(&from_palette());
    let top = on(&painting, 1);
    stroke(&mut painting, top, BLUE, 60.0).unwrap();
    let pixels = painting.layers().list()[1].pixels().unwrap().clone();
    let lost = painting.lose_palette().unwrap();
    assert!(painting.layers().palette.is_none());
    assert_eq!(painting.layers().list()[1].pixels(), Some(&pixels));
    painting.give_back_palette(lost);
    assert_eq!(painting.layers().list()[1].pixels(), Some(&pixels), "nothing came, so there are no colours to take");
    painting.receive_palette(Some(&palette(RED)), 1);
    painting.lose_palette().unwrap();
    let colours = painting.layers().used_colours();
    assert!(colours.iter().all(|(colour, _)| [[255; 3], RED].contains(colour)), "what was painted took the colours: {colours:?}");
}

/// Undo, redo and a colour that changed in between.
#[test]
fn a_palette_that_comes_back_finds_every_colour() {
    let mut painting = following();
    let lost = painting.lose_palette().unwrap();
    // Something is done to the canvas without the palette.
    let top = on(&painting, 1);
    painting.change(true, |layers| layers.get_mut(top.layer).unwrap().opacity = 0.5);
    painting.give_back_palette(lost);
    assert_eq!(in_block(&painting), [20, 60, 210, 255], "red is the one that is blue now");
    assert_eq!(painting.layers().get(top.layer).unwrap().opacity, 0.5);
    painting.receive_palette(Some(&palette([0, 200, 0])), 3);
    assert_eq!(in_block(&painting), [0, 200, 0, 255]);
}

#[test]
fn undo_from_before_a_palette_takes_its_changed_colours() {
    let mut painting = Painting::new(simple());
    let top = on(&painting, 1);
    painting.change(true, |layers| layers.get_mut(top.layer).unwrap().opacity = 0.5);
    let mut step = painting.take_step().unwrap();
    painting.wire_palette(&from_palette());
    painting.receive_palette(Some(&palette(RED)), 1);
    // Nearer to white than to red, so that only how it began tells which one it is.
    painting.receive_palette(Some(&palette([250, 240, 230])), 2);
    painting.turn(&mut step.before);
    assert_eq!(in_block(&painting), [250, 240, 230, 255]);
}

#[test]
fn a_palette_waits_for_the_end_of_a_stroke() {
    let mut painting = following();
    let top = on(&painting, 1);
    painting.press(packs::usual(), Setup::default(), top, &Pen::mouse((40.0, 40.0), 0.0), &Group::seeded(1)).unwrap();
    painting.receive_palette(Some(&palette(RED)), 3);
    assert!(painting.is_drawing());
    assert_eq!(painting.layers().palette.as_ref().and_then(|palette| palette.brought.0), Some(2), "so it is brought again");
    painting.cancel();
    painting.receive_palette(Some(&palette(RED)), 3);
    assert_eq!(in_block(&painting), [200, 30, 20, 255]);
}

#[test]
fn colours_that_change_twice_are_told_once() {
    let mut painting = following();
    painting.receive_palette(Some(&palette([0, 200, 0])), 3);
    assert_eq!(painting.take_recoloured(), [[RED, [0, 200, 0]]]);
}
