//! Nodes whose dots and settings have names of their own, and the templates in the menus of the big canvas.
mod module;

use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, PointerButton, vec2};
use egui_kittest::kittest::Queryable;
use kiln_nodes::board::{Group, Place};
use kiln_nodes::kind::Kinds;
use kiln_nodes::templates::{At, Making, Ready};
use kiln_work::board::Thing;
use module::desk::Desk;
use module::project::{Project, kinds};
use serde_json::json;
use std::path::PathBuf;
use std::sync::{Arc, LazyLock};

/// A node alone on the board, picked and large.
fn one(kind: &str, settings: serde_json::Value) -> (Desk<'static>, Place) {
    let mut project = Project::empty();
    let node = project.node(kind, [0, 0]);
    for (key, value) in settings.as_object().unwrap() {
        drop(project.change(|whole| whole.set(node, key, value.clone())).unwrap());
    }
    let mut desk = Desk::new(project);
    desk.project().view.picked = [Thing::Item(node)].into();
    desk.project().view.show_picked();
    desk.steps(4);
    (desk, node)
}

#[test]
fn a_dot_is_called_as_its_node_says() {
    let (desk, _) = one("variations", json!({ "names": "Day, Night" }));
    for name in ["Which one out of Variations", "Day out of Variations", "Night out of Variations"] {
        assert!(desk.has(name), "{name}");
    }
    assert!(!desk.has("This variation out of Variations"));
}

#[test]
fn a_setting_with_names_is_picked_by_them() {
    let (mut desk, node) = one("variations", json!({ "names": "Day, Night" }));
    let at = desk.0.get_by_role(Role::ComboBox).rect().center();
    desk.click(at);
    desk.press("Night");
    assert_eq!(desk.board().nodes[&node.item.id()].settings["shown"], 2);
    desk.undo();
    assert!(!desk.board().nodes[&node.item.id()].settings.contains_key("shown"));
}

/// The hand is far from the dot before its press counts as a drag.
#[test]
fn a_wire_is_pulled_by_a_quick_hand() {
    let (mut desk, node) = one("fade", json!({}));
    let flip = desk.project().node("flip", [500, 0]);
    desk.project().view.picked = [Thing::Item(node), Thing::Item(flip)].into();
    desk.project().view.show_picked();
    desk.steps(4);
    // The dots of what is picked are always there.
    desk.project().view.picked.clear();
    desk.steps(4);
    let (from, to) = (desk.at(node).right_center(), desk.at(flip).center());
    desk.move_to(from);
    desk.0.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    desk.0.event(Event::PointerMoved(from + (to - from) * 0.5));
    desk.steps(2);
    desk.move_to(to);
    desk.let_go(to);
    assert!(desk.joined(node, flip));
}

/// A picture that is faded and turned over.
fn ready() -> &'static [Ready] {
    static ALL: LazyLock<Vec<Ready>> = LazyLock::new(|| {
        let mut making = Making::new(Arc::new(kinds()));
        let (fade, flip) = (making.node("fade", [0, 0], &[("strength", json!(20))]), making.node("flip", [260, 0], &[]));
        let at = |node| At { node, dot: "picture".into() };
        making.join(at(fade), at(flip));
        making.feed(at(fade));
        vec![Ready { template: making.done("Ghost").unwrap(), icon: "Eye", what: "Faint and turned over", also: "spirit" }]
    });
    &ALL
}

fn with_ready() -> Kinds {
    kinds().with_templates(ready)
}

#[test]
fn a_template_of_the_module_is_found_and_joined_to_a_wire() {
    let mut project = Project::with(with_ready());
    let forest = project.picture("Forest", [0, 0], vec![]);
    let mut desk = Desk::new(project);
    let from = desk.at(forest).right_center();
    desk.drag(from, desk.at(forest).center_bottom() + vec2(0.0, 120.0));
    desk.0.event(Event::Text("spirit".into()));
    desk.steps(2);
    desk.press("Ghost");
    let board = desk.board();
    assert_eq!((board.nodes.len(), board.groups.values().next().map(|group| group.name.as_str())), (2, Some("Ghost")));
    let fade = *board.nodes.iter().find(|(_, node)| node.kind == "fade").unwrap().0;
    assert_eq!(board.nodes[&fade].settings["strength"].as_f64(), Some(20.0));
    assert!(desk.joined(forest, Place::node(forest.document, fade)));
    desk.undo();
    assert!(desk.board().nodes.is_empty() && desk.board().groups.is_empty(), "one step");
}

#[test]
fn a_template_of_the_user_can_be_deleted_and_those_of_the_module_can_not() {
    let mut project = Project::with(with_ready());
    let node = project.node("fade", [0, 0]);
    let group = Group { name: "Studies".into(), ..Group::default() };
    let (id, _) = project.change(|whole| whole.group(node.document, &[node.item], &[], group)).unwrap();
    let mut desk = Desk::new(project);
    desk.click_with(PointerButton::Secondary, desk.head(node), Modifiers::NONE);
    assert!(desk.has("Duplicate") && !desk.has("Delete a template"), "there is none of the user");
    desk.key(Modifiers::NONE, Key::Escape);
    let template = desk.project().change(|whole| whole.template(node.document, id)).unwrap();
    let file = PathBuf::from("studies.json");
    Arc::make_mut(&mut desk.project().view.templates).push((file.clone(), template));
    desk.click_with(PointerButton::Secondary, desk.head(node), Modifiers::NONE);
    desk.press("Delete a template");
    assert!(!desk.has("Ghost"));
    // The group on the board has the same name: the row of the menu is the last one drawn.
    let row = desk.0.get_all_by_label("Studies").last().unwrap().rect().center();
    desk.click(row);
    assert_eq!(desk.project().deleted, [file]);
}
