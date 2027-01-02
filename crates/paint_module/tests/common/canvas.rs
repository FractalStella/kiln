//! A white canvas that fills the work area, and a hand that draws on it.
use super::*;
use egui::{Event, PointerButton, Pos2};

pub const SIZE: [u32; 2] = [200, 120];
pub const NONE: Modifiers = Modifiers::NONE;
pub const LEFT: PointerButton = PointerButton::Primary;
pub const RIGHT: PointerButton = PointerButton::Secondary;
/// The two colours of a new user.
pub const FIRST: [u8; 4] = [0xe8, 0xde, 0xc4, 255];
pub const SECOND: [u8; 4] = [0x25, 0x1f, 0x19, 255];

pub fn drawing() -> Drawing {
    Drawing::new("Canvas", Layers::blank(SIZE, [255; 4])).0
}

/// Kiln with the user in a white canvas that fills the work area, and the canvas.
pub fn in_canvas() -> (Kiln, Place) {
    let mut kiln = with_drawings(&[("hero", &drawing())]);
    let canvas = kiln.go_into("hero");
    kiln.window().views[0].board.show_full_screen(Some(canvas));
    kiln.step();
    (kiln, canvas)
}

/// Where a pixel is on the screen: the canvas is in the middle of the work area, as large as fits.
pub fn at(kiln: &mut Kiln, [x, y]: [f32; 2]) -> Pos2 {
    let room = kiln.harness.get_by_label("hero").rect();
    let zoom = kiln.window().views[0].board.canvas().zoom();
    room.center() + (vec2(x, y) - vec2(SIZE[0] as f32, SIZE[1] as f32) / 2.0) * zoom
}

pub fn button(kiln: &mut Kiln, to: [f32; 2], button: PointerButton, pressed: bool, modifiers: Modifiers) {
    let pos = at(kiln, to);
    kiln.harness.event(Event::PointerButton { pos, button, pressed, modifiers });
    kiln.harness.step();
}

pub fn go(kiln: &mut Kiln, to: [f32; 2]) {
    let pos = at(kiln, to);
    kiln.harness.event(Event::PointerMoved(pos));
    kiln.harness.step();
}

/// Presses at the first place, goes to the others, and lets go.
pub fn drag(kiln: &mut Kiln, which: PointerButton, modifiers: Modifiers, way: &[[f32; 2]]) {
    go(kiln, way[0]);
    button(kiln, way[0], which, true, modifiers);
    way[1..].iter().for_each(|to| go(kiln, *to));
    button(kiln, way[way.len() - 1], which, false, modifiers);
    kiln.step();
}

/// What the canvas shows now.
pub fn seen(kiln: &mut Kiln) -> Vec<[u8; 4]> {
    let id = kiln.document("hero");
    let open = kiln.project();
    let board = open.boards[&id].clone();
    let copy = open.modules.peek("paint", |module| module.copy(id)).unwrap();
    let small = (PAINT.files.unwrap().picture)(&copy, &board, *board.canvases.keys().next().unwrap(), SIZE[0]).unwrap();
    small.rgba.as_chunks().0.to_vec()
}

pub fn pixel(picture: &[[u8; 4]], [x, y]: [usize; 2]) -> [u8; 4] {
    picture[y * SIZE[0] as usize + x]
}
