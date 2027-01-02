//! Palettes beside a canvas: made of its colours, changed, and followed by the canvas and by the brush.
mod common;

use common::by_name::{click, pick_in_menu};
use common::*;
use egui::Key;
use kiln_layers::{Area, Layers};
use kiln_nodes::board::{Node, Place};
use kiln_nodes::id::Id;
use kiln_paint::Drawing;
use kiln_paint_nodes::palettes::{COLOURS, PALETTE_KIND, kept};
use serde_json::json;

const SIZE: [u32; 2] = [60, 40];
const WHITE: [u8; 3] = [255; 3];
const RED: [u8; 3] = [200, 30, 20];
const GREEN: [u8; 3] = [0, 250, 0];
const MAKE: &str = "Make a palette of its colours";

/// Kiln with the user in a white canvas that has a red block.
fn with_block() -> Kiln {
    let mut layers = Layers::blank(SIZE, [255; 4]);
    let top = layers.list()[1].id;
    layers.get_mut(top).unwrap().paint().unwrap().write(Area::new(10, 10, 20, 20), &[[200, 30, 20, 255]; 400]);
    let mut kiln = with_drawings(&[("hero", &Drawing::new("hero", layers).0)]);
    kiln.go_into("hero");
    kiln
}

/// The palette node, and the colours that it keeps.
fn palette(kiln: &mut Kiln) -> Option<(Place, Vec<[u8; 3]>)> {
    let hero = kiln.document("hero");
    let board = &kiln.project().boards[&hero];
    let (id, node) = board.nodes.iter().find(|(_, node)| node.kind == PALETTE_KIND)?;
    let list = kept(board.kinds.get(PALETTE_KIND).unwrap(), node);
    Some((Place::node(hero, *id), list.iter().map(|own| own.colour).collect()))
}

fn colours(layers: &Layers) -> Option<Vec<[u8; 3]>> {
    layers.colours().map(|few| few.list().iter().map(|own| own.colour).collect())
}

/// Gives the canvas a palette by its menu.
fn make(kiln: &mut Kiln) -> Place {
    pick_in_menu(kiln, "hero", MAKE);
    kiln.until("the colours", |kiln| now(kiln, "hero").is_some_and(|layers| layers.colours().is_some()));
    palette(kiln).expect("there is a palette").0
}

/// Gives the red one of the palette another colour.
fn recolour(kiln: &mut Kiln, node: Place) {
    let board = kiln.project().boards.get_mut(&node.document).unwrap();
    let list = board.nodes.get_mut(&node.item.id()).unwrap().settings.get_mut(COLOURS).unwrap();
    let red = list.as_array_mut().unwrap().iter_mut().find(|own| own["colour"] == "#c81e14").expect("the red one");
    red["colour"] = json!("#00fa00");
    kiln.until("the other colour", |kiln| now(kiln, "hero").is_some_and(|layers| colours(&layers).is_some_and(|all| all.contains(&GREEN))));
}

#[test]
fn a_palette_of_a_canvas_has_its_colours_and_changes_nothing() {
    let mut kiln = with_block();
    let before = mixed(&now(kiln.window(), "hero").unwrap());
    make(&mut kiln);
    let mut list = palette(&mut kiln).unwrap().1;
    list.sort_unstable();
    assert_eq!(list, [RED, WHITE]);
    assert!(mixed(&now(kiln.window(), "hero").unwrap()) == before);
}

#[test]
fn a_colour_of_the_palette_changes_the_canvas() {
    let mut kiln = with_block();
    let node = make(&mut kiln);
    recolour(&mut kiln, node);
    let at = (20 * SIZE[0] + 20) as usize;
    assert_eq!(mixed(&now(kiln.window(), "hero").unwrap())[at], [0, 250, 0, 255]);
}

#[test]
fn undo_takes_the_palette_away_and_the_canvas_is_as_before() {
    let mut kiln = with_block();
    let before = now(kiln.window(), "hero").unwrap();
    make(&mut kiln);
    kiln.ctrl(Key::Z);
    assert!(palette(&mut kiln).is_none());
    assert!(now(kiln.window(), "hero").unwrap() == before);
}

#[test]
fn a_canvas_follows_its_palette_after_it_is_opened_again() {
    let mut kiln = with_block();
    let node = make(&mut kiln);
    recolour(&mut kiln, node);
    kiln.save();
    let file = read(&kiln.art("hero"));
    let layers = file.canvases.values().next().unwrap();
    assert!(layers.palette.is_some() && colours(layers).unwrap().contains(&GREEN));
    kiln.again();
    kiln.go_into("hero");
    assert_eq!(palette(&mut kiln).unwrap().0, node);
    assert!(now(kiln.window(), "hero").unwrap() == *layers);
}

/// A second one has no dot to go to.
#[test]
fn a_canvas_follows_one_palette() {
    let mut kiln = with_block();
    make(&mut kiln);
    let hero = kiln.document("hero");
    let nodes = kiln.project().boards[&hero].nodes.len();
    pick_in_menu(&mut kiln, "hero", MAKE);
    assert_eq!(kiln.project().boards[&hero].nodes.len(), nodes);
}

/// A palette that no picture is joined to: nothing takes its colours, so the tick lets go of them.
#[test]
fn a_palette_lets_go_of_its_colours_when_nobody_takes_them() {
    let (mut hero, _) = Drawing::new("hero", Layers::blank([200, 120], [255; 4]));
    let settings = json!({ COLOURS: [{ "id": Id::random(), "colour": "#00fa00" }] }).as_object().unwrap().clone();
    let node = Node { kind: PALETTE_KIND.into(), at: [260, 0], settings, ..Node::default() };
    hero.board.nodes.insert(Id::random(), node);
    let mut kiln = with_drawings(&[("hero", &hero)]);
    kiln.go_into("hero");
    assert_eq!(palette(&mut kiln).unwrap().1, [GREEN]);
    click(&mut kiln, "Keep these");
    assert!(palette(&mut kiln).unwrap().1.is_empty());
}
