//! A hand that finds things on the screen by their names.
use super::canvas::{LEFT, NONE};
use super::*;
use egui::{Event, PointerButton, Pos2};

pub fn place_of(kiln: &Kiln, name: &str) -> Pos2 {
    let found = kiln.harness.query_all_by_label(name).next();
    found.unwrap_or_else(|| panic!("nothing on the screen is called {name}")).rect().center()
}

pub fn button(kiln: &mut Kiln, pos: Pos2, button: PointerButton, pressed: bool) {
    kiln.harness.event(Event::PointerButton { pos, button, pressed, modifiers: NONE });
    kiln.harness.step();
}

pub fn drag(kiln: &mut Kiln, from: Pos2, by: Vec2) {
    kiln.harness.event(Event::PointerMoved(from));
    kiln.harness.step();
    button(kiln, from, LEFT, true);
    for part in [0.3, 0.7, 1.0] {
        kiln.harness.event(Event::PointerMoved(from + by * part));
        kiln.harness.step();
    }
    button(kiln, from + by, LEFT, false);
    kiln.step();
}

pub fn pick_in_menu(kiln: &mut Kiln, of: &str, entry: &str) {
    let at = place_of(kiln, of);
    kiln.harness.event(Event::PointerMoved(at));
    kiln.harness.step();
    button(kiln, at, PointerButton::Secondary, true);
    button(kiln, at, PointerButton::Secondary, false);
    kiln.step();
    click(kiln, entry);
}

pub fn click(kiln: &mut Kiln, name: &str) {
    let at = place_of(kiln, name);
    drag(kiln, at, Vec2::ZERO);
}
