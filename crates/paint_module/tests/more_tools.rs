//! Drawing on a canvas with pencil, shapes, guides and a symmetry, in a view that is flipped or turned, and the order of the tools.
mod common;

use common::canvas::*;
use common::*;
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use kiln_paint::Layout;
use kiln_window::Request;

const WHITE: [u8; 4] = [255; 4];

fn act(kiln: &mut Kiln, action: &'static str) {
    kiln.ask(Request::Run("paint", "paint", action));
}

fn painted(picture: &[[u8; 4]]) -> usize {
    picture.iter().filter(|pixel| **pixel == FIRST).count()
}

#[test]
fn a_pencil_paints_single_pixels() {
    let (mut kiln, _) = in_canvas();
    kiln.key(Modifiers::SHIFT, Key::B);
    drag(&mut kiln, LEFT, NONE, &[[20.5, 30.5], [59.5, 30.5]]);
    let now = seen(&mut kiln);
    assert_eq!((painted(&now), pixel(&now, [20, 30]), pixel(&now, [59, 30])), (40, FIRST, FIRST));
}

#[test]
fn a_box_fits_between_guides_that_were_pulled_from_the_rulers() {
    let (mut kiln, _) = in_canvas();
    act(&mut kiln, "rulers");
    let room = kiln.harness.get_by_label("hero").rect();
    for (from, to) in [(room.left_center(), [40.0, 60.0]), (room.left_center(), [90.0, 60.0])] {
        let to = at(&mut kiln, to);
        kiln.harness.event(egui::Event::PointerMoved(from + egui::vec2(5.0, 0.0)));
        kiln.harness.step();
        for (pos, pressed) in [(from + egui::vec2(5.0, 0.0), true), (to, false)] {
            kiln.harness.event(egui::Event::PointerMoved(pos));
            kiln.harness.step();
            kiln.harness.event(egui::Event::PointerButton { pos, button: LEFT, pressed, modifiers: NONE });
            kiln.harness.step();
        }
    }
    kiln.key(NONE, Key::U);
    kiln.click_button("Smooth");
    drag(&mut kiln, LEFT, NONE, &[[41.0, 20.0], [60.0, 40.0], [89.0, 50.0]]);
    let now = seen(&mut kiln);
    let row: Vec<usize> = (0..SIZE[0] as usize).filter(|x| pixel(&now, [*x, 20]) != WHITE).collect();
    assert_eq!((row.first(), row.last()), (Some(&40), Some(&89)));
}

#[test]
fn what_is_drawn_in_a_flipped_or_turned_view_lands_under_the_pointer() {
    for (key, turns) in [(Key::F, 1), (Key::Period, 6)] {
        let (mut kiln, _) = in_canvas();
        let middle = kiln.harness.get_by_label("hero").rect().center();
        (0..turns).for_each(|_| kiln.key(NONE, key));
        kiln.key(Modifiers::SHIFT, Key::B);
        // To the right of the middle, on the screen.
        let zoom = kiln.window().views[0].board.canvas().zoom();
        let pos = middle + egui::vec2(20.5, 0.5) * zoom;
        for pressed in [true, false] {
            kiln.harness.event(egui::Event::PointerMoved(pos));
            kiln.harness.step();
            kiln.harness.event(egui::Event::PointerButton { pos, button: LEFT, pressed, modifiers: NONE });
            kiln.harness.step();
        }
        let now = seen(&mut kiln);
        // A view that is flipped shows there what is at the left, one that is turned right by a quarter what is above.
        let wanted = if key == Key::F { [79, 60] } else { [100, 39] };
        assert_eq!((painted(&now), pixel(&now, wanted)), (1, FIRST), "{key:?}");
    }
}

#[test]
fn flipping_and_turning_change_nothing() {
    let (mut kiln, _) = in_canvas();
    for key in [Key::F, Key::Comma, Key::Plus] {
        kiln.key(NONE, key);
    }
    assert!(!kiln.project().has_unsaved());
}

#[test]
fn a_mirror_line_is_drawn_and_strokes_follow_it() {
    let (mut kiln, _) = in_canvas();
    kiln.click_button("Symmetry");
    drag(&mut kiln, LEFT, NONE, &[[100.0, 100.0], [100.0, 60.0], [100.0, 20.0]]);
    kiln.key(Modifiers::SHIFT, Key::B);
    drag(&mut kiln, LEFT, NONE, &[[20.5, 30.5]]);
    let now = seen(&mut kiln);
    assert_eq!((painted(&now), pixel(&now, [20, 30]), pixel(&now, [179, 30])), (2, FIRST, FIRST));
    kiln.click_button("Symmetry");
    drag(&mut kiln, LEFT, NONE, &[[20.5, 90.5]]);
    assert_eq!(painted(&seen(&mut kiln)), 3);
    kiln.save();
    let saved = read(&kiln.art("hero"));
    assert!(saved.canvases.values().next().unwrap().list().iter().any(|layer| layer.rulers().is_some()));
}

#[test]
fn hard_pixels_are_kept_in_the_drawing_and_can_be_undone() {
    let (mut kiln, _) = in_canvas();
    act(&mut kiln, "hard_pixels");
    kiln.save();
    assert_eq!(read(&kiln.art("hero")).layout(), Layout { hard_pixels: true, ..Layout::default() });
    kiln.ctrl(Key::Z);
    kiln.save();
    assert_eq!(read(&kiln.art("hero")).layout(), Layout::default());
}

fn height(kiln: &Kiln, tool: &str) -> f32 {
    kiln.harness.get_by_label(tool).rect().center().y
}

#[test]
fn tools_are_dragged_to_another_place_and_stay_there() {
    let (mut kiln, _) = in_canvas();
    let (from, to) = (kiln.harness.get_by_label("Pencil").rect().center(), kiln.harness.get_by_label("Picker").rect().center_bottom());
    for (pos, pressed) in [(from, true), (to, false)] {
        kiln.harness.event(egui::Event::PointerMoved(pos));
        kiln.harness.step();
        kiln.harness.event(egui::Event::PointerButton { pos, button: LEFT, pressed, modifiers: NONE });
        kiln.harness.step();
    }
    kiln.step();
    assert!(height(&kiln, "Pencil") > height(&kiln, "Picker"));
    kiln.again();
    kiln.go_into("hero");
    assert!(height(&kiln, "Pencil") > height(&kiln, "Picker"));
}

#[test]
fn an_order_with_mistakes_still_has_every_tool_once() {
    let mut kiln = with_drawings(&[("hero", &drawing())]);
    let file = kiln.at.path().join("kiln/settings/paint_own.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, r#"{"pen": {"bend": 2.0}, "tools": [["tool_picker", "tool_picker", "tool_gone"], [], ["tool_eraser"]]}"#)
        .unwrap();
    kiln.again();
    kiln.go_into("hero");
    let heights = ["Picker", "Move", "Eraser", "Pencil", "Line"].map(|tool| height(&kiln, tool));
    assert!(heights.is_sorted(), "{heights:?}");
}

#[test]
fn a_click_on_a_ruler_leaves_no_guide() {
    let (mut kiln, _) = in_canvas();
    act(&mut kiln, "rulers");
    let pos = kiln.harness.get_by_label("hero").rect().left_center() + egui::vec2(5.0, 0.0);
    for pressed in [true, false] {
        kiln.harness.event(egui::Event::PointerMoved(pos));
        kiln.harness.step();
        kiln.harness.event(egui::Event::PointerButton { pos, button: LEFT, pressed, modifiers: NONE });
        kiln.harness.step();
    }
    assert!(!kiln.project().has_unsaved());
}

#[test]
fn escape_lets_the_mirror_line_be() {
    let (mut kiln, _) = in_canvas();
    kiln.click_button("Symmetry");
    kiln.key(NONE, Key::Escape);
    kiln.key(Modifiers::SHIFT, Key::B);
    drag(&mut kiln, LEFT, NONE, &[[20.5, 30.5]]);
    assert_eq!(painted(&seen(&mut kiln)), 1);
}

#[test]
fn delete_is_about_the_layers_over_their_list_and_about_the_picked_ruler_elsewhere() {
    let (mut kiln, _) = in_canvas();
    act(&mut kiln, "ruler_line");
    let count = |kiln: &mut Kiln| {
        kiln.save();
        let drawing = read(&kiln.art("hero"));
        let layers = drawing.canvases.values().next().unwrap();
        (layers.list().len(), layers.rulers().count())
    };
    assert_eq!(count(&mut kiln), (3, 1));
    let row = kiln.harness.get_by_label("Rulers 1").rect().center();
    for event in [egui::Event::PointerMoved(row), press(row, true), press(row, false)] {
        kiln.harness.event(event);
        kiln.harness.step();
    }
    // A handle stands at a quarter of the canvas.
    drag(&mut kiln, LEFT, NONE, &[[50.0, 60.0]]);
    kiln.key(NONE, Key::Delete);
    assert_eq!(count(&mut kiln), (3, 0));
    kiln.harness.event(egui::Event::PointerMoved(row));
    kiln.step();
    kiln.key(NONE, Key::Delete);
    assert_eq!(count(&mut kiln), (2, 0));
}

fn press(pos: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton { pos, button: LEFT, pressed, modifiers: NONE }
}
