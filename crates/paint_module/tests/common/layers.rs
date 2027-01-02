//! What the tests do with the layers of the only canvas.
use super::canvas::{NONE, at};
use super::*;
use egui::{Event, PointerButton};
use kiln_layers::Layer;

pub fn act(kiln: &mut Kiln, action: &'static str) {
    kiln.ask(Request::Run("paint", "paint", action));
}

/// The layers as they are now.
pub fn layers(kiln: &mut Kiln) -> Layers {
    now(kiln.window(), "hero").expect("the canvas is there")
}

/// Their names, the lowest first.
pub fn names(kiln: &mut Kiln) -> Vec<String> {
    layers(kiln).list().iter().map(|layer| layer.name.clone()).collect()
}

pub fn layer(kiln: &mut Kiln, name: &str) -> Layer {
    let layers = layers(kiln);
    layers.list().iter().find(|layer| layer.name == name).unwrap_or_else(|| panic!("there is no {name}")).clone()
}

/// Opens the menu of a layer and goes through its entries, the last of which is clicked.
pub fn pick(kiln: &mut Kiln, of: &str, entries: &[&str]) {
    let place = by_name::place_of(kiln, of);
    kiln.harness.event(Event::PointerMoved(place));
    kiln.harness.step();
    by_name::button(kiln, place, PointerButton::Secondary, true);
    by_name::button(kiln, place, PointerButton::Secondary, false);
    kiln.step();
    entries.iter().for_each(|entry| by_name::click(kiln, entry));
    kiln.step();
}

/// A click in the canvas, at this pixel.
pub fn click_at(kiln: &mut Kiln, place: [f32; 2]) {
    let pos = at(kiln, place);
    kiln.harness.event(Event::PointerMoved(pos));
    kiln.harness.step();
    for pressed in [true, false] {
        kiln.harness.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: NONE });
        kiln.harness.step();
    }
    kiln.step();
}
