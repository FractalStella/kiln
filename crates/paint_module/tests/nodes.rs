//! Nodes of a drawing beside its canvases: corrections that follow a node, the forms of nodes, and brushes that filter.
mod common;

use common::canvas::*;
use common::*;
use egui::{Event, Key};
use egui_kittest::kittest::Queryable;
use kiln_layers::correction::Correction;
use kiln_layers::{Kind as LayerKind, Layer, Layers, Place as Where};
use kiln_nodes::board::{Node, Place};
use kiln_nodes::id::Id;
use kiln_nodes::wires::{Dot, From};
use kiln_paint::Drawing;
use serde_json::json;

/// A white canvas with a correction layer that follows a node of this kind, which stands at its right.
fn with_node(kind: &str) -> (Kiln, Place) {
    let mut hero = drawing();
    let node = Id::random();
    hero.board.nodes.insert(node, Node { kind: kind.into(), at: [SIZE[0] as i32 + 60, 0], ..Node::default() });
    let from = From { place: Place::node(hero.board.id, node), dot: Dot::new("correction") };
    let layers = hero.canvases.values_mut().next().unwrap();
    let wired = Layer { from: Some(from.clone()), ..Layer::new("Wired", LayerKind::Correction(Correction::new("curves").unwrap())) };
    layers.add(wired, Where::Above, layers.list().last().unwrap().id).unwrap();
    let mut kiln = with_drawings(&[("hero", &hero)]);
    kiln.go_into("hero");
    (kiln, from.place)
}

/// What the canvas is in the file when it is saved now.
fn saved(kiln: &mut Kiln) -> Layers {
    kiln.save();
    read(&kiln.art("hero")).canvases.into_values().next().unwrap()
}

fn wired(layers: &Layers) -> &Layer {
    layers.list().iter().find(|layer| layer.name == "Wired").expect("the layer is there")
}

fn click(kiln: &mut Kiln, name: &str) {
    let at = kiln.harness.query_all_by_label(name).next().unwrap_or_else(|| panic!("nothing is called {name}")).rect().center();
    kiln.harness.event(Event::PointerMoved(at));
    kiln.harness.step();
    for pressed in [true, false] {
        kiln.harness.event(Event::PointerButton { pos: at, button: LEFT, pressed, modifiers: NONE });
        kiln.harness.step();
    }
    kiln.step();
}

#[test]
fn a_correction_layer_is_as_its_node_is_set() {
    let (mut kiln, _) = with_node("invert");
    for _ in 0..10 {
        kiln.step();
    }
    let layers = saved(&mut kiln);
    let LayerKind::Correction(correction) = &wired(&layers).kind else { panic!("it is a correction") };
    assert_eq!(*correction, Correction::Invert);
    assert!(wired(&layers).from.is_some());
    assert_eq!(mixed(&layers)[0], [0, 0, 0, 255], "white turned over");
}

#[test]
fn a_node_becomes_another_one_of_its_family() {
    let (mut kiln, node) = with_node("invert");
    click(&mut kiln, "Invert colours");
    click(&mut kiln, "Threshold");
    let kind = |kiln: &mut Kiln| kiln.project().boards[&node.document].nodes[&node.item.id()].kind.clone();
    assert_eq!(kind(&mut kiln), "threshold");
    assert!(kiln.shows("Level"), "and has the settings of that one");
    kiln.ctrl(Key::Z);
    assert_eq!(kind(&mut kiln), "invert");
}

#[test]
fn the_form_of_a_correction_draws_its_settings() {
    for (kind, control) in
        [("levels", "Auto"), ("curves", "Curve"), ("balance", "Cyan to red"), ("hue_mix", "Lightness"), ("gradient_map", "Brush colours")]
    {
        let (kiln, _) = with_node(kind);
        assert!(kiln.shows(control), "{kind} has no {control}");
    }
}

#[test]
fn a_drawing_with_settings_of_nodes_opens_again_as_it_was() {
    let (mut kiln, node) = with_node("hue");
    let settings = json!({ "turn": 90.0, "one_hue": true }).as_object().unwrap().clone();
    kiln.project().boards.get_mut(&node.document).unwrap().nodes.get_mut(&node.item.id()).unwrap().settings = settings.clone();
    // Something that makes it unsaved.
    let canvas = kiln.go_into("hero");
    kiln.window().views[0].board.show_full_screen(Some(canvas));
    kiln.step();
    drag(&mut kiln, LEFT, NONE, &[[20.0, 30.0], [100.0, 30.0]]);
    kiln.save();
    let again: Drawing = read(&kiln.art("hero"));
    assert_eq!(again.board.nodes[&node.item.id()].settings, settings);
}

#[test]
fn a_brush_can_filter_what_is_under_it() {
    let (mut kiln, _) = in_canvas();
    drag(&mut kiln, LEFT, NONE, &[[20.0, 60.0], [180.0, 60.0]]);
    let before = seen(&mut kiln);
    click(&mut kiln, "Brushes");
    kiln.fill_in("Search", "Filter blur");
    click(&mut kiln, "Filter blur");
    drag(&mut kiln, LEFT, NONE, &[[60.0, 60.0], [140.0, 60.0]]);
    let after = seen(&mut kiln);
    assert_ne!(after, before);
    // Softer: a colour between the line and the paper, which was not there.
    let between = |pixel: &&[u8; 4]| pixel[2] > FIRST[2] && pixel[2] < 255;
    assert!(after.iter().filter(between).count() > before.iter().filter(between).count());
    assert_eq!(pixel(&after, [5, 5]), [255; 4]);
}
