//! The user's own templates: kept, replaced, deleted, and there in every project.
mod common;

use common::*;
use egui::{Event, Key, Modifiers, PointerButton};
use egui_kittest::kittest::Queryable;
use kiln_nodes::board::{Board, Group, Node, Place};
use kiln_work::board::Thing;
use std::fs;
use std::path::{Path, PathBuf};

/// Puts a node in a group with this name on the board of a drawing, and looks at it.
fn group(kiln: &mut Kiln, file: &Path, name: &str, strength: f64) {
    kiln.go_into(file);
    let document = kiln.document(file);
    let board: &mut Board = kiln.project().boards.get_mut(&document).unwrap();
    let [id, node] = [(); 2].map(|()| kiln_nodes::id::Id::random());
    board.groups.insert(id, Group { name: name.into(), ..Group::default() });
    let settings = [("strength".to_string(), strength.into())].into_iter().collect();
    board.nodes.insert(node, Node { kind: "fade".into(), at: [0, 600], group: Some(id), settings, ..Node::default() });
    let view = &mut kiln.window().views[0].board;
    view.go_into(None);
    view.picked = [Thing::Item(Place::node(document, node))].into();
    view.show_picked();
    kiln.harness.run_steps(8);
}

/// Opens the menu of the group with this name.
fn menu(kiln: &mut Kiln, name: &str) {
    // A group of another drawing can have the same name: it is the one in the middle of the window.
    let places = kiln.harness.get_all_by_label(name).map(|node| node.rect().center());
    let far = |at: &egui::Pos2| at.distance((LARGE * 0.5).to_pos2());
    let pos = places.min_by(|a, b| far(a).total_cmp(&far(b))).expect("the group is there");
    kiln.harness.event(Event::PointerMoved(pos));
    kiln.harness.step();
    for pressed in [true, false] {
        kiln.harness.event(Event::PointerButton { pos, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
        kiln.harness.step();
    }
    kiln.step();
}

/// The files of the templates, with the strength that each has.
fn kept(at: &Path) -> Vec<(PathBuf, f64)> {
    let folder = at.join("kiln/library/templates/draw");
    let strength = |file: &Path| {
        let all: serde_json::Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
        all["nodes"].as_array().unwrap()[0]["settings"]["strength"].as_f64().unwrap()
    };
    let files = fs::read_dir(folder).into_iter().flatten().map(|entry| entry.unwrap().path());
    files.map(|file| (file.clone(), strength(&file))).collect()
}

fn strengths(at: &Path) -> Vec<f64> {
    kept(at).into_iter().map(|(_, strength)| strength).collect()
}

#[test]
fn a_template_is_replaced_and_deleted_only_after_a_question() {
    let (at, moss, mut kiln) = with_drawings(&[("hero", 1), ("tree", 1)]);
    group(&mut kiln, &art(&moss, "hero"), "Glow", 20.0);
    menu(&mut kiln, "Glow");
    kiln.click("Save as template");
    assert_eq!(strengths(at.path()), [20.0]);
    assert!(kiln.said().starts_with("Saved the template"));
    group(&mut kiln, &art(&moss, "tree"), "Glow", 70.0);
    for (button, right) in [("Cancel", 20.0), ("Replace template", 70.0)] {
        menu(&mut kiln, "Glow");
        kiln.click("Save as template");
        assert!(kiln.shows_part("Replace it with this group?"));
        kiln.click_button(button);
        assert_eq!(strengths(at.path()), [right], "{button}");
    }
    for (button, left) in [("Cancel", 1), ("Delete for good", 0)] {
        menu(&mut kiln, "Glow");
        kiln.click("Delete a template");
        let row = kiln.harness.get_all_by_label("Glow").last().unwrap().rect().center();
        for event in [Event::PointerMoved(row), press(row, true), press(row, false)] {
            kiln.harness.event(event);
            kiln.harness.step();
        }
        kiln.step();
        assert!(kiln.shows_part("Delete the template \"Glow\" for good?"));
        kiln.click_button(button);
        assert_eq!(kept(at.path()).len(), left, "{button}");
    }
}

fn press(pos: egui::Pos2, pressed: bool) -> Event {
    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
}

#[test]
fn a_template_is_there_in_another_project() {
    let (at, moss, mut kiln) = with_drawings(&[("hero", 1)]);
    group(&mut kiln, &art(&moss, "hero"), "Glow", 20.0);
    menu(&mut kiln, "Glow");
    kiln.click("Save as template");
    kiln.save();
    let fern = project(at.path(), "Fern");
    drawing(&art(&fern, "leaf"), 1);
    kiln.open_project(&fern);
    kiln.go_into(&art(&fern, "leaf"));
    kiln.key(Modifiers::SHIFT, Key::A);
    kiln.click("Glow");
    let document = kiln.document(&art(&fern, "leaf"));
    let board = &kiln.project().boards[&document];
    assert_eq!(board.nodes.values().map(|node| node.settings["strength"].as_f64()).collect::<Vec<_>>(), [Some(20.0)]);
}
