//! The Scribble flats tool: strokes make a layer of flat colours below the lines, which follows them and is undone by stroke.
mod common;

use common::by_name::click;
use common::canvas::*;
use common::layers::*;
use common::*;
use egui::Key;
use kiln_layers::{Area, Layer};

const BLACK: [u8; 4] = [0, 0, 0, 255];

/// The user has the tool in hand, in a white canvas with the outline of a box on Layer 1.
fn with_box() -> Kiln {
    let mut drawing = drawing();
    let layers = drawing.canvases.values_mut().next().unwrap();
    let top = layers.list()[1].id;
    let lines = layers.get_mut(top).unwrap().paint().unwrap();
    for [x, y, w, h] in [[40, 20, 120, 3], [40, 97, 120, 3], [40, 20, 3, 80], [157, 20, 3, 80]] {
        lines.write(Area::new(x, y, w, h), &vec![BLACK; (w * h) as usize]);
    }
    let mut kiln = with_drawings(&[("hero", &drawing)]);
    let canvas = kiln.go_into("hero");
    kiln.window().views[0].board.show_full_screen(Some(canvas));
    kiln.step();
    act(&mut kiln, "tool_flats");
    kiln
}

/// Draws a stroke in the box, and waits for its colours.
fn scribble(kiln: &mut Kiln, y: f32) {
    drag(kiln, LEFT, NONE, &[[70.0, y], [100.0, y], [130.0, y]]);
    ready(kiln);
}

fn ready(kiln: &mut Kiln) {
    kiln.until("the flat colours", |kiln| {
        let layers = now(kiln, "hero").unwrap();
        layers.list().iter().filter_map(Layer::flats).all(|flats| flats.due().is_none())
    });
}

fn strokes(kiln: &mut Kiln) -> usize {
    layer(kiln, "Flats").flats().unwrap().scribbles().list.len()
}

#[test]
fn a_stroke_fills_the_shape_on_a_layer_below_the_lines() {
    let mut kiln = with_box();
    scribble(&mut kiln, 60.0);
    assert_eq!(names(&mut kiln), ["Background", "Flats", "Layer 1"]);
    let now = seen(&mut kiln);
    assert_eq!([[50, 30], [150, 90], [41, 50]].map(|at| pixel(&now, at)), [FIRST, FIRST, BLACK]);
    scribble(&mut kiln, 80.0);
    assert_eq!(strokes(&mut kiln), 2);
    kiln.ctrl(Key::Z);
    assert_eq!(strokes(&mut kiln), 1);
    kiln.ctrl(Key::Z);
    assert_eq!(names(&mut kiln), ["Background", "Layer 1"]);
}

#[test]
fn rubbing_out_takes_strokes_away_and_the_colours_with_them() {
    let mut kiln = with_box();
    scribble(&mut kiln, 60.0);
    click(&mut kiln, "Rub out");
    drag(&mut kiln, LEFT, NONE, &[[60.0, 60.0], [100.0, 60.0], [140.0, 60.0]]);
    ready(&mut kiln);
    assert_eq!(strokes(&mut kiln), 0);
    assert_eq!(pixel(&seen(&mut kiln), [50, 30]), [255; 4]);
}

#[test]
fn without_lines_it_says_so_and_nothing_changes() {
    let (mut kiln, _) = in_canvas();
    // The white background is the only thing there, and it is a picture on paper.
    pick(&mut kiln, "Background", &["Delete layer"]);
    act(&mut kiln, "tool_flats");
    drag(&mut kiln, LEFT, NONE, &[[70.0, 60.0], [100.0, 60.0]]);
    assert_eq!(names(&mut kiln), ["Layer 1"]);
    assert!(kiln.said()[0].contains("no lines"), "{:?}", kiln.said());
}

#[test]
fn a_drawing_with_scribbles_opens_as_it_was_saved() {
    let mut kiln = with_box();
    scribble(&mut kiln, 60.3);
    kiln.save();
    let before = seen(&mut kiln);
    let saved = read(&kiln.art("hero")).canvases.into_values().next().unwrap();
    assert!(saved == layers(&mut kiln));
    kiln.again();
    kiln.go_into("hero");
    assert!(layers(&mut kiln) == saved && seen(&mut kiln) == before);
}

#[test]
fn it_becomes_one_layer_for_each_colour() {
    let mut kiln = with_box();
    scribble(&mut kiln, 60.0);
    let before = seen(&mut kiln);
    pick(&mut kiln, "Flats", &["Turn into one layer for each colour"]);
    assert_eq!(names(&mut kiln), ["Background", "Flats 1", "Layer 1"]);
    assert!(seen(&mut kiln) == before);
}
