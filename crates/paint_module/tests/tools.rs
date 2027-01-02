//! Drawing on a canvas of the big canvas with the mouse and with a pretended pen.
mod common;

use common::*;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, TouchDeviceId, TouchId, TouchPhase, vec2};
use egui_kittest::kittest::Queryable;
use kiln_layers::Layers;
use kiln_nodes::board::Place;
use kiln_paint::Drawing;
use kiln_paint_module::PAINT;
use kiln_window::Request;

const SIZE: [u32; 2] = [200, 120];
const NONE: Modifiers = Modifiers::NONE;
const LEFT: PointerButton = PointerButton::Primary;
const RIGHT: PointerButton = PointerButton::Secondary;
/// The two colours of a new user.
const FIRST: [u8; 4] = [0xe8, 0xde, 0xc4, 255];
const SECOND: [u8; 4] = [0x25, 0x1f, 0x19, 255];

fn drawing() -> Drawing {
    Drawing::new("Canvas", Layers::blank(SIZE, [255; 4])).0
}

/// Kiln with the user in a white canvas that fills the work area, and the canvas.
fn in_canvas() -> (Kiln, Place) {
    let mut kiln = with_drawings(&[("hero", &drawing())]);
    let canvas = kiln.go_into("hero");
    kiln.window().views[0].board.show_full_screen(Some(canvas));
    kiln.step();
    (kiln, canvas)
}

/// Where a pixel is on the screen: the canvas is in the middle of the work area, as large as fits.
fn at(kiln: &mut Kiln, [x, y]: [f32; 2]) -> Pos2 {
    let room = kiln.harness.get_by_label("hero").rect();
    let zoom = kiln.window().views[0].board.canvas().zoom();
    room.center() + (vec2(x, y) - vec2(SIZE[0] as f32, SIZE[1] as f32) / 2.0) * zoom
}

fn button(kiln: &mut Kiln, to: [f32; 2], button: PointerButton, pressed: bool, modifiers: Modifiers) {
    let pos = at(kiln, to);
    kiln.harness.event(Event::PointerButton { pos, button, pressed, modifiers });
    kiln.harness.step();
}

fn go(kiln: &mut Kiln, to: [f32; 2]) {
    let pos = at(kiln, to);
    kiln.harness.event(Event::PointerMoved(pos));
    kiln.harness.step();
}

/// Presses at the first place, goes to the others, and lets go.
fn drag(kiln: &mut Kiln, which: PointerButton, modifiers: Modifiers, way: &[[f32; 2]]) {
    go(kiln, way[0]);
    button(kiln, way[0], which, true, modifiers);
    way[1..].iter().for_each(|to| go(kiln, *to));
    button(kiln, way[way.len() - 1], which, false, modifiers);
    kiln.step();
}

/// What the canvas shows now.
fn seen(kiln: &mut Kiln) -> Vec<[u8; 4]> {
    let id = kiln.document("hero");
    let open = kiln.project();
    let board = open.boards[&id].clone();
    let copy = open.modules.peek("paint", |module| module.copy(id)).unwrap();
    let small = (PAINT.files.unwrap().picture)(&copy, &board, *board.canvases.keys().next().unwrap(), SIZE[0]).unwrap();
    small.rgba.as_chunks().0.to_vec()
}

fn pixel(picture: &[[u8; 4]], [x, y]: [usize; 2]) -> [u8; 4] {
    picture[y * SIZE[0] as usize + x]
}

#[test]
fn the_left_button_paints_with_the_first_colour_and_the_right_one_with_the_second() {
    let (mut kiln, _) = in_canvas();
    drag(&mut kiln, LEFT, NONE, &[[20.0, 30.0], [100.0, 30.0], [180.0, 30.0]]);
    drag(&mut kiln, RIGHT, NONE, &[[20.0, 80.0], [100.0, 80.0], [180.0, 80.0]]);
    let now = seen(&mut kiln);
    assert_eq!([pixel(&now, [60, 30]), pixel(&now, [60, 80]), pixel(&now, [60, 55])], [FIRST, SECOND, [255; 4]]);
    assert_eq!(pixel(&now, [180, 30]), FIRST, "a steadied brush ends where the hand did");
    kiln.ctrl(Key::Z);
    kiln.ctrl(Key::Z);
    assert!(seen(&mut kiln).iter().all(|pixel| *pixel == [255; 4]), "each stroke is a step");
    kiln.ctrl(Key::Y);
    kiln.ctrl(Key::Y);
    assert_eq!(seen(&mut kiln), now);
    kiln.save();
    assert_eq!(mixed(read(&kiln.art("hero")).canvases.values().next().unwrap()), now, "and the file has the same pixels");
}

#[test]
fn undo_during_a_stroke_takes_only_that_back() {
    let (mut kiln, _) = in_canvas();
    drag(&mut kiln, LEFT, NONE, &[[20.0, 30.0], [180.0, 30.0]]);
    let before = seen(&mut kiln);
    go(&mut kiln, [20.0, 80.0]);
    button(&mut kiln, [20.0, 80.0], LEFT, true, NONE);
    go(&mut kiln, [100.0, 80.0]);
    assert_eq!(seen(&mut kiln), before, "what is not over is not saved");
    kiln.ctrl(Key::Z);
    go(&mut kiln, [180.0, 80.0]);
    button(&mut kiln, [180.0, 80.0], LEFT, false, NONE);
    kiln.step();
    assert_eq!(seen(&mut kiln), before);
    kiln.ctrl(Key::Z);
    assert!(seen(&mut kiln).iter().all(|pixel| *pixel == [255; 4]), "the next one undoes the stroke before");
}

#[test]
fn shift_goes_on_in_a_straight_line() {
    let (mut kiln, _) = in_canvas();
    drag(&mut kiln, LEFT, NONE, &[[20.0, 60.0]]);
    drag(&mut kiln, LEFT, Modifiers::SHIFT, &[[180.0, 60.0]]);
    let now = seen(&mut kiln);
    assert!((20..=180).all(|x| pixel(&now, [x, 60]) == FIRST));
}

#[test]
fn the_eraser_has_a_brush_of_its_own() {
    let (mut kiln, _) = in_canvas();
    drag(&mut kiln, LEFT, NONE, &[[20.0, 60.0], [180.0, 60.0]]);
    kiln.key(NONE, Key::CloseBracket);
    kiln.key(NONE, Key::E);
    drag(&mut kiln, LEFT, NONE, &[[100.0, 20.0], [100.0, 100.0]]);
    let now = seen(&mut kiln);
    assert_eq!((pixel(&now, [100, 60]), pixel(&now, [60, 60])), ([255; 4], FIRST));
    assert!(kiln.shows("Size") && !kiln.shows("Second colour"), "it has no colours");
}

#[test]
fn the_picker_takes_what_shows_and_its_key_can_be_held() {
    let (mut kiln, _) = in_canvas();
    drag(&mut kiln, LEFT, NONE, &[[20.0, 30.0], [180.0, 30.0]]);
    // The second colour becomes that of the stroke, and the tool stays the brush.
    drag(&mut kiln, RIGHT, Modifiers::ALT, &[[60.0, 30.0]]);
    drag(&mut kiln, RIGHT, NONE, &[[20.0, 80.0], [180.0, 80.0]]);
    assert_eq!(pixel(&seen(&mut kiln), [60, 80]), FIRST);
    // The first becomes white, with the key down.
    kiln.harness.key_down(Key::I);
    kiln.step();
    drag(&mut kiln, LEFT, NONE, &[[60.0, 5.0]]);
    kiln.harness.key_up(Key::I);
    kiln.step();
    drag(&mut kiln, LEFT, NONE, &[[100.0, 20.0], [100.0, 100.0]]);
    assert_eq!(pixel(&seen(&mut kiln), [100, 80]), [255; 4], "the brush is back, with the white that was picked");
}

#[test]
fn a_press_of_the_picker_key_keeps_the_picker() {
    let (mut kiln, _) = in_canvas();
    kiln.harness.key_press(Key::I);
    kiln.step();
    let before = seen(&mut kiln);
    drag(&mut kiln, LEFT, NONE, &[[20.0, 30.0], [180.0, 30.0]]);
    assert!(seen(&mut kiln) == before && kiln.shows("1 × 1"));
}

#[test]
fn a_drag_with_alt_sizes_the_brush() {
    let (mut kiln, _) = in_canvas();
    drag(&mut kiln, RIGHT, Modifiers::ALT, &[[60.0, 60.0], [80.0, 60.0]]);
    drag(&mut kiln, LEFT, NONE, &[[100.0, 60.0]]);
    let now = seen(&mut kiln);
    let wide = (0..SIZE[0] as usize).filter(|x| pixel(&now, [*x, 60]) == FIRST).count();
    assert!(wide > 40, "it is {wide} pixels wide");
}

#[test]
fn a_pen_that_presses_lightly_draws_a_thin_line() {
    let (mut kiln, _) = in_canvas();
    let line = |kiln: &mut Kiln, y: f32, force: f32| {
        let touch = |kiln: &mut Kiln, to: [f32; 2], phase| {
            let pos = at(kiln, to);
            kiln.harness.event(Event::Touch { device_id: TouchDeviceId(1), id: TouchId(0), phase, pos, force: Some(force) });
        };
        go(kiln, [20.0, y]);
        touch(kiln, [20.0, y], TouchPhase::Start);
        button(kiln, [20.0, y], LEFT, true, NONE);
        for x in [60.0, 100.0, 140.0, 180.0] {
            touch(kiln, [x, y], TouchPhase::Move);
            go(kiln, [x, y]);
        }
        touch(kiln, [180.0, y], TouchPhase::End);
        button(kiln, [180.0, y], LEFT, false, NONE);
        kiln.step();
    };
    line(&mut kiln, 30.0, 0.2);
    line(&mut kiln, 80.0, 1.0);
    let now = seen(&mut kiln);
    let high = |from: usize| (from..from + 40).filter(|y| pixel(&now, [100, *y]) != [255; 4]).count();
    assert!(0 < high(10) && high(10) < high(60), "{} and {}", high(10), high(60));
}

#[test]
fn a_hidden_layer_says_why_nothing_is_painted() {
    let mut layers = Layers::blank(SIZE, [255; 4]);
    let top = layers.list()[1].id;
    layers.get_mut(top).unwrap().shown = false;
    let mut kiln = with_drawings(&[("hero", &Drawing::new("Canvas", layers).0)]);
    let canvas = kiln.go_into("hero");
    kiln.window().views[0].board.show_full_screen(Some(canvas));
    kiln.step();
    drag(&mut kiln, LEFT, NONE, &[[20.0, 30.0], [180.0, 30.0]]);
    assert!(kiln.said().iter().any(|words| words.starts_with("This layer is hidden")));
    assert!(seen(&mut kiln).iter().all(|pixel| *pixel == [255; 4]));
}

#[test]
fn undo_in_one_drawing_leaves_the_other() {
    let mut kiln = with_drawings(&[("hero", &drawing()), ("tree", &Drawing::new("Canvas", patterned(SIZE, 7)).0)]);
    let tree = kiln.go_into("tree");
    let canvas = kiln.go_into("hero");
    kiln.window().views[0].board.show_full_screen(Some(canvas));
    kiln.step();
    drag(&mut kiln, LEFT, NONE, &[[20.0, 30.0], [180.0, 30.0]]);
    let painted = seen(&mut kiln);
    kiln.window().views[0].board.show_full_screen(None);
    kiln.window().views[0].board.go_into(Some(tree));
    kiln.step();
    kiln.ctrl(Key::Z);
    assert_eq!(seen(&mut kiln), painted);
}

#[test]
fn the_tools_are_actions_too() {
    let (mut kiln, _) = in_canvas();
    kiln.ask(Request::Run("paint", "paint", "tool_eraser"));
    assert!(!kiln.shows("Second colour"));
    kiln.ask(Request::Run("paint", "paint", "tool_brush"));
    assert!(kiln.shows("Second colour"));
}

/// Begins a stroke and does not let go.
fn begin(kiln: &mut Kiln) {
    go(kiln, [20.0, 30.0]);
    button(kiln, [20.0, 30.0], LEFT, true, NONE);
    go(kiln, [100.0, 30.0]);
}

#[test]
fn a_stroke_ends_when_paint_goes_off_the_screen() {
    let (mut kiln, _) = in_canvas();
    begin(&mut kiln);
    kiln.ask(Request::Home);
    assert!(kiln.project().has_unsaved());
    assert_eq!(pixel(&seen(&mut kiln), [60, 30]), FIRST);
}

#[test]
fn quitting_during_a_stroke_asks_about_it() {
    let (mut kiln, _) = in_canvas();
    begin(&mut kiln);
    kiln.ask(Request::Project(None));
    assert!(kiln.window().open.is_some() && kiln.shows("Save Moss?"));
}

#[test]
fn redo_during_a_stroke_ends_it() {
    let (mut kiln, _) = in_canvas();
    drag(&mut kiln, LEFT, NONE, &[[20.0, 80.0], [180.0, 80.0]]);
    kiln.ctrl(Key::Z);
    begin(&mut kiln);
    kiln.ctrl(Key::Y);
    let now = seen(&mut kiln);
    assert_eq!((pixel(&now, [60, 30]), pixel(&now, [60, 80])), (FIRST, [255; 4]));
}

#[test]
fn a_canvas_that_goes_during_a_stroke_does_not_stop_the_others() {
    let mut kiln = with_drawings(&[("hero", &drawing()), ("tree", &drawing())]);
    let tree = kiln.go_into("tree");
    kiln.window().views[0].board.show_full_screen(Some(tree));
    kiln.step();
    let middle = kiln.harness.get_by_label("tree").rect().center();
    kiln.harness.event(Event::PointerMoved(middle));
    kiln.harness.event(Event::PointerButton { pos: middle, button: LEFT, pressed: true, modifiers: NONE });
    kiln.harness.step();
    kiln.project().modules.tell("paint", |module| module.remove(tree).is_some());
    kiln.harness.event(Event::PointerButton { pos: middle, button: LEFT, pressed: false, modifiers: NONE });
    let hero = kiln.go_into("hero");
    kiln.window().views[0].board.show_full_screen(Some(hero));
    kiln.step();
    drag(&mut kiln, LEFT, NONE, &[[20.0, 30.0], [180.0, 30.0]]);
    assert_eq!(pixel(&seen(&mut kiln), [60, 30]), FIRST);
}

#[test]
fn another_tool_keeps_its_size_when_it_is_taken_during_a_drag() {
    let (mut kiln, _) = in_canvas();
    drag(&mut kiln, LEFT, NONE, &[[20.0, 60.0], [180.0, 60.0]]);
    go(&mut kiln, [60.0, 60.0]);
    button(&mut kiln, [60.0, 60.0], RIGHT, true, Modifiers::ALT);
    go(&mut kiln, [90.0, 60.0]);
    kiln.ask(Request::Run("paint", "paint", "tool_eraser"));
    go(&mut kiln, [120.0, 60.0]);
    button(&mut kiln, [120.0, 60.0], RIGHT, false, Modifiers::ALT);
    drag(&mut kiln, LEFT, NONE, &[[100.0, 30.0], [100.0, 90.0]]);
    let now = seen(&mut kiln);
    assert_eq!((pixel(&now, [100, 60]), pixel(&now, [112, 60])), ([255; 4], FIRST));
}
