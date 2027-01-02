//! The panels of Paint: colours, brushes, layers and the history, used with the mouse and the keys.
mod common;

use common::canvas::*;
use common::*;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::kittest::Queryable;
use kiln_layers::Layers;

/// The first thing with this name.
fn place_of(kiln: &Kiln, name: &str) -> Pos2 {
    let found = kiln.harness.query_all_by_label(name).next();
    found.unwrap_or_else(|| panic!("nothing on the screen is called {name}")).rect().center()
}

fn press(kiln: &mut Kiln, pos: Pos2, modifiers: Modifiers) {
    kiln.harness.event(Event::PointerMoved(pos));
    kiln.harness.step();
    for pressed in [true, false] {
        kiln.harness.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers });
        kiln.harness.step();
    }
    kiln.step();
}

fn click(kiln: &mut Kiln, name: &str) {
    let at = place_of(kiln, name);
    press(kiln, at, NONE);
}

/// The layers as they are saved.
fn layers(kiln: &mut Kiln) -> Layers {
    kiln.save();
    read(&kiln.art("hero")).canvases.into_values().next().unwrap()
}

/// Their names, the lowest first.
fn names(kiln: &mut Kiln) -> Vec<String> {
    layers(kiln).list().iter().map(|layer| layer.name.clone()).collect()
}

#[test]
fn outside_of_a_canvas_the_panels_say_what_to_do() {
    let mut kiln = with_drawings(&[("hero", &drawing())]);
    kiln.ask(kiln_window::Request::Show("paint"));
    assert!(kiln.shows("Click in a canvas to see its layers."));
    assert!(kiln.shows("Colour wheel"), "colours and brushes need no canvas");
}

#[test]
fn a_deleted_layer_comes_back_by_undo_and_by_its_button() {
    let (mut kiln, _) = in_canvas();
    click(&mut kiln, "New layer");
    assert_eq!(names(&mut kiln), ["Background", "Layer 1", "Layer 2"]);
    click(&mut kiln, "Delete");
    assert_eq!(names(&mut kiln), ["Background", "Layer 1"]);
    kiln.ctrl(Key::Z);
    assert_eq!(names(&mut kiln), ["Background", "Layer 1", "Layer 2"]);
    kiln.ctrl(Key::Y);
    click(&mut kiln, "Bring back Layer 2");
    assert_eq!(names(&mut kiln), ["Background", "Layer 1", "Layer 2"]);
    assert!(!kiln.shows("Bring back Layer 2"), "it is there");
}

#[test]
fn the_last_layer_stays() {
    let (mut kiln, _) = in_canvas();
    click(&mut kiln, "Delete");
    click(&mut kiln, "Delete");
    assert_eq!(names(&mut kiln).len(), 1);
}

#[test]
fn a_drag_of_the_opacity_is_one_step() {
    let (mut kiln, _) = in_canvas();
    let bar = kiln.harness.query_all_by_label("Opacity").last().expect("the layers have an opacity").rect();
    let way = [0.9, 0.7, 0.5, 0.3].map(|part| bar.left_center() + vec2(bar.width() * part, 0.0));
    kiln.harness.event(Event::PointerMoved(way[0]));
    kiln.harness.step();
    let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: NONE };
    kiln.harness.event(button(way[0], true));
    for to in way {
        kiln.harness.event(Event::PointerMoved(to));
        kiln.harness.step();
    }
    kiln.harness.event(button(way[3], false));
    kiln.step();
    let now = layers(&mut kiln).list()[1].opacity;
    assert!((0.2..0.4).contains(&now), "{now}");
    kiln.ctrl(Key::Z);
    assert_eq!(layers(&mut kiln).list()[1].opacity, 1.0, "one undo takes all of the drag back");
}

#[test]
fn several_layers_are_picked_and_renamed_together() {
    let (mut kiln, _) = in_canvas();
    let below = place_of(&kiln, "Background");
    press(&mut kiln, below, Modifiers::COMMAND | Modifiers::CTRL);
    kiln.key(NONE, Key::F2);
    assert!(kiln.shows("Rename 2 layers"));
    kiln.fill_in("Name", "Arm ##");
    kiln.click_button("Rename");
    assert_eq!(names(&mut kiln), ["Arm 01", "Arm 02"], "they are numbered from the lowest");
    kiln.ctrl(Key::Z);
    assert_eq!(names(&mut kiln), ["Background", "Layer 1"], "it is one step");
}

#[test]
fn grouped_layers_can_be_taken_apart_and_merged() {
    let (mut kiln, _) = in_canvas();
    kiln.ctrl(Key::J);
    assert_eq!(names(&mut kiln).len(), 3);
    kiln.ctrl(Key::G);
    assert!(layers(&mut kiln).list().iter().any(|layer| layer.is_folder()));
    kiln.key(Modifiers::COMMAND | Modifiers::CTRL | Modifiers::SHIFT, Key::G);
    assert!(!layers(&mut kiln).list().iter().any(|layer| layer.is_folder()));
    let before = mixed(&layers(&mut kiln));
    kiln.ctrl(Key::E);
    assert_eq!(names(&mut kiln).len(), 2);
    assert_eq!(mixed(&layers(&mut kiln)), before, "merging changes nothing that is seen");
}

#[test]
fn a_hidden_layer_does_not_show() {
    let (mut kiln, _) = in_canvas();
    // The lowest layer is the last in the list.
    let eye = kiln.harness.query_all_by_label("Hide").last().expect("a layer has an eye").rect().center();
    press(&mut kiln, eye, NONE);
    assert!(!layers(&mut kiln).list()[0].shown);
    press(&mut kiln, eye, NONE);
    assert!(layers(&mut kiln).list()[0].shown);
}

#[test]
fn a_click_in_the_history_goes_there_and_back() {
    let (mut kiln, _) = in_canvas();
    drag(&mut kiln, LEFT, NONE, &[[20.0, 30.0], [180.0, 30.0]]);
    let first = seen(&mut kiln);
    drag(&mut kiln, LEFT, NONE, &[[20.0, 80.0], [180.0, 80.0]]);
    let second = seen(&mut kiln);
    click(&mut kiln, "History");
    assert!(kiln.shows("2 steps kept"));
    click(&mut kiln, "Opened");
    assert!(seen(&mut kiln).iter().all(|pixel| *pixel == [255; 4]));
    let strokes: Vec<Pos2> = kiln.harness.query_all_by_label("Brush stroke").map(|step| step.rect().center()).collect();
    assert_eq!(strokes.len(), 2, "what was undone is still in the list");
    press(&mut kiln, strokes[1], NONE);
    assert!(seen(&mut kiln) == second);
    press(&mut kiln, strokes[0], NONE);
    assert!(seen(&mut kiln) == first);
}

#[test]
fn the_second_colour_changes_place_with_the_first() {
    let (mut kiln, _) = in_canvas();
    click(&mut kiln, "Second colour");
    drag(&mut kiln, LEFT, NONE, &[[20.0, 30.0], [180.0, 30.0]]);
    assert_eq!(pixel(&seen(&mut kiln), [60, 30]), SECOND);
}

#[test]
fn see_through_takes_paint_away() {
    let (mut kiln, _) = in_canvas();
    drag(&mut kiln, LEFT, NONE, &[[20.0, 30.0], [180.0, 30.0]]);
    click(&mut kiln, "See-through");
    drag(&mut kiln, LEFT, NONE, &[[100.0, 10.0], [100.0, 60.0]]);
    let now = seen(&mut kiln);
    assert_eq!([pixel(&now, [60, 30]), pixel(&now, [100, 30])], [FIRST, [255; 4]]);
    click(&mut kiln, "See-through");
    drag(&mut kiln, LEFT, NONE, &[[20.0, 80.0], [180.0, 80.0]]);
    assert_eq!(pixel(&seen(&mut kiln), [60, 80]), FIRST, "the colour is the one of before");
}

#[test]
fn a_project_remembers_its_tool_colours_brush_and_layer_outside_of_its_files() {
    let (mut kiln, _) = in_canvas();
    click(&mut kiln, "Brushes");
    click(&mut kiln, "Calligraphy");
    kiln.key(NONE, Key::X);
    kiln.key(NONE, Key::E);
    click(&mut kiln, "Layers");
    click(&mut kiln, "Background");
    let file = std::fs::read(kiln.art("hero")).unwrap();
    kiln.again();
    assert_eq!(std::fs::read(kiln.art("hero")).unwrap(), file, "the drawing does not know");
    let notes = std::fs::read_to_string(kiln.moss.join(".kiln/state/paint/tools.json")).unwrap();
    let notes: serde_json::Value = serde_json::from_str(&notes).unwrap();
    assert_eq!(notes["tool"], "eraser");
    let canvas = kiln.go_into("hero");
    kiln.window().views[0].board.show_full_screen(Some(canvas));
    kiln.step();
    kiln.key(NONE, Key::B);
    drag(&mut kiln, LEFT, NONE, &[[20.0, 30.0], [180.0, 30.0]]);
    assert_eq!(pixel(&seen(&mut kiln), [60, 30]), SECOND, "the colours are as they were left");
    let all = layers(&mut kiln);
    let clear = Layers::blank(SIZE, [255; 4]);
    assert!(pixels(&all)[0] != pixels(&clear)[0] && pixels(&all)[1] == pixels(&clear)[1], "the lowest layer is painted on again");
}

#[test]
fn what_is_remembered_of_a_drawing_stays_while_only_another_is_used() {
    let mut kiln = with_drawings(&[("hero", &drawing()), ("tree", &drawing())]);
    kiln.go_into("hero");
    click(&mut kiln, "Background");
    kiln.again();
    kiln.go_into("tree");
    kiln.key(NONE, Key::E);
    kiln.again();
    kiln.go_into("hero");
    click(&mut kiln, "New layer");
    assert_eq!(names(&mut kiln), ["Background", "Layer 2", "Layer 1"], "it goes above the layer that was in use");
}

#[test]
fn panels_stay_where_the_user_put_them() {
    let (mut kiln, _) = in_canvas();
    click(&mut kiln, "Panels");
    click(&mut kiln, "Canvas only");
    kiln.key(NONE, Key::Escape);
    assert!(!kiln.shows("Colour wheel"));
    kiln.again();
    kiln.go_into("hero");
    assert!(!kiln.shows("Colour wheel"), "also when the project was closed");
    click(&mut kiln, "Panels");
    click(&mut kiln, "Painting");
    assert!(kiln.shows("Colour wheel"));
}

#[test]
fn a_brush_is_copied_to_the_users_own_and_deleted_again() {
    let (mut kiln, _) = in_canvas();
    let library = kiln.at.path().to_path_buf();
    let own = move || {
        let mut folders = vec![library.join("kiln")];
        let mut found = 0;
        while let Some(folder) = folders.pop() {
            for file in std::fs::read_dir(folder).unwrap().map(|file| file.unwrap().path()) {
                found += usize::from(file.extension().is_some_and(|end| end == kiln_brushes::file::EXTENSION));
                folders.extend(file.is_dir().then_some(file));
            }
        }
        found
    };
    click(&mut kiln, "Brushes");
    click(&mut kiln, "Calligraphy");
    click(&mut kiln, "This brush");
    click(&mut kiln, "Copy to my brushes");
    assert_eq!(own(), 1);
    click(&mut kiln, "This brush");
    click(&mut kiln, "Delete Calligraphy copy…");
    assert_eq!(own(), 1, "it asks first");
    kiln.click_button("Delete");
    assert_eq!(own(), 0);
}

#[test]
fn a_damaged_note_of_the_tools_is_as_if_there_was_none() {
    let mut kiln = with_drawings(&[("hero", &drawing())]);
    let state = kiln.moss.join(".kiln/state/paint");
    std::fs::create_dir_all(&state).unwrap();
    std::fs::write(state.join("tools.json"), "{ \"tool\": 7").unwrap();
    kiln.go_into("hero");
    assert!(kiln.shows("Colour wheel"));
}
