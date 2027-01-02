//! The templates that come with Paint.

use std::collections::BTreeSet;

use kiln_nodes::board::Item;
use kiln_nodes::wires::Took;
use kiln_paint_nodes::forms::PICTURE;
use kiln_paint_nodes::kinds;
use serde_json::Value;

#[test]
fn every_template_is_whole() {
    let kinds = kinds();
    assert_eq!(kinds.templates().len(), 12);
    let names: BTreeSet<&str> = kinds.templates().iter().map(|ready| ready.template.name.as_str()).collect();
    assert_eq!(names.len(), 12, "each has a name of its own");
    for ready in kinds.templates() {
        let (name, board) = (&ready.template.name, ready.template.board());
        assert!(ready.template.wrongs.is_empty(), "{name}");
        let fed = ready.template.takes(&PICTURE);
        assert!(!fed.is_empty(), "{name} takes a picture");
        for (id, node) in &board.nodes {
            let kind = kinds.get(&node.kind).unwrap_or_else(|| panic!("{name}: no kind {}", node.kind));
            // The strokes of flat colours are for the user to draw.
            for takes in kind.takes.iter().filter(|takes| takes.needed && takes.key != "hints") {
                let is_joined = node.takes.contains_key(takes.key) || fed.iter().any(|at| at.node == *id && at.dot == takes.key);
                assert!(is_joined, "{name}: nothing goes into {} of {}", takes.key, kind.key);
            }
            for (_, from) in node.takes.values().flat_map(Took::wires) {
                assert!(matches!(from.place.item, Item::Node(id) if board.nodes.contains_key(&id)), "{name}");
            }
        }
        let gives = ready.template.gives(|form| *form == PICTURE).is_some();
        assert_eq!(gives, name != "Check a drawing", "{name}");
    }
}

/// A setting that a node refuses would be left out without a word.
#[test]
fn the_settings_of_the_templates_are_those_of_the_nodes() {
    let kinds = kinds();
    let value = |name: &str, kind: &str, key: &str| -> Value {
        let ready = kinds.templates().iter().find(|ready| ready.template.name == name).unwrap();
        let node = ready.template.board().nodes.values().find(|node| node.kind == kind).unwrap();
        node.settings.get(key).unwrap_or_else(|| panic!("{name}: {kind} has no {key}")).clone()
    };
    assert_eq!(value("Night scene", "glow", "radius").as_f64(), Some(24.0));
    assert_eq!(value("Night scene", "balance", "shadows").as_array().map(Vec::len), Some(3));
    assert_eq!(value("Comic print", "halftone", "cell").as_f64(), Some(7.0));
    assert_eq!(value("Old photo", "gradient_map", "stops").as_array().map(Vec::len), Some(2));
    assert_eq!(value("Sticker", "outline", "colour"), "#ffffff");
    assert_eq!(value("Pixel sprite", "resize", "sharp"), true);
    assert_eq!(value("Painted on paper", "paper", "mode"), "multiply");
}
