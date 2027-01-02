//! One canvas in another: wires between drawings, where what comes lies, and what is kept of it.
mod common;

use common::canvas::{LEFT, NONE};
use common::*;
use egui::{Event, Key, PointerButton, Pos2, Vec2, vec2};
use egui_kittest::kittest::Queryable;
use kiln_documents::document::{self, Document};
use kiln_layers::received::{Lies, Received};
use kiln_layers::{Area, Kind as LayerKind, Layer, Layers, Place as Where};
use kiln_nodes::board::Place;
use kiln_nodes::wires::{Dot, From, WHOLE};
use kiln_paint::Drawing;
use kiln_paint_module::PAINT;
use kiln_window::{KilnWindow, Request};
use std::fs;

const HERO: [u32; 2] = [60, 40];
const CARD: [u32; 2] = [100, 80];

fn corners([x, y]: [f32; 2]) -> [[f32; 2]; 4] {
    let [w, h] = HERO.map(|side| side as f32);
    [[x, y], [x + w, y], [x + w, y + h], [x, y + h]]
}

/// The drawing "hero", and "card" with a layer that comes from it and lies at (10, 20).
fn pair() -> (Drawing, Drawing) {
    let (hero, canvas) = Drawing::new("hero", patterned(HERO, 7));
    let mut layers = Layers::blank(CARD, [255; 4]);
    let top = layers.list()[1].id;
    let lies = Lies { size: HERO, corners: corners([10.0, 20.0]), smooth: true };
    let from = From { place: Place::canvas(hero.board.id, canvas), dot: Dot::new(WHOLE) };
    let layer = Layer { from: Some(from), ..Layer::new("Friend", LayerKind::Received(Received::new(lies, CARD))) };
    layers.add(layer, Where::Above, top).unwrap();
    (hero, Drawing::new("card", layers).0)
}

/// Kiln with both, and the user in the card.
fn with_pair() -> Kiln {
    let (hero, card) = pair();
    let mut kiln = with_drawings(&[("card", &card), ("hero", &hero)]);
    kiln.go_into("card");
    came(&mut kiln);
    kiln
}

/// The only canvas of a drawing, as it is in Kiln now.
fn now(kiln: &KilnWindow, name: &str) -> Option<Layers> {
    let open = kiln.open.as_ref()?;
    let id = *open.documents.iter().find(|(_, document)| document.file.file_stem().is_some_and(|stem| stem == name))?.0;
    let board = open.boards.get(&id)?;
    let copy = open.modules.peek("paint", |module| module.copy(id))?;
    let entries = (PAINT.files?.write)(&copy, board).ok()?;
    let saved = kiln_paint::file::Saved::default();
    kiln_paint::file::from_entries(entries, Some(id), &saved).ok()?.drawing.canvases.into_values().next()
}

/// What a canvas shows: the file does not have what came in.
fn looks(kiln: &KilnWindow, name: &str) -> Option<Vec<[u8; 4]>> {
    let open = kiln.open.as_ref()?;
    let id = *open.documents.iter().find(|(_, document)| document.file.file_stem().is_some_and(|stem| stem == name))?.0;
    let board = open.boards.get(&id)?;
    let copy = open.modules.peek("paint", |module| module.copy(id))?;
    let picture = (PAINT.files?.picture)(&copy, board, *board.canvases.keys().next()?, CARD[0])?;
    Some(picture.rgba.as_chunks().0.to_vec())
}

fn pixel(picture: &[[u8; 4]], [x, y]: [u32; 2]) -> [u8; 4] {
    picture[(y * CARD[0] + x) as usize]
}

/// Waits until the card shows the picture of the hero where the layer lies.
fn came(kiln: &mut Kiln) {
    let hero = mixed(&patterned(HERO, 7));
    kiln.until("the picture of the hero", move |kiln| {
        looks(kiln, "card").is_some_and(|card| pixel(&card, [15, 25]) == hero[(5 * HERO[0] + 5) as usize])
    });
}

fn place_of(kiln: &Kiln, name: &str) -> Pos2 {
    let found = kiln.harness.query_all_by_label(name).next();
    found.unwrap_or_else(|| panic!("nothing on the screen is called {name}")).rect().center()
}

fn button(kiln: &mut Kiln, pos: Pos2, button: PointerButton, pressed: bool) {
    kiln.harness.event(Event::PointerButton { pos, button, pressed, modifiers: NONE });
    kiln.harness.step();
}

fn drag(kiln: &mut Kiln, from: Pos2, by: Vec2) {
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

fn pick_in_menu(kiln: &mut Kiln, of: &str, entry: &str) {
    let at = place_of(kiln, of);
    kiln.harness.event(Event::PointerMoved(at));
    kiln.harness.step();
    button(kiln, at, PointerButton::Secondary, true);
    button(kiln, at, PointerButton::Secondary, false);
    kiln.step();
    click(kiln, entry);
}

fn click(kiln: &mut Kiln, name: &str) {
    let at = place_of(kiln, name);
    drag(kiln, at, Vec2::ZERO);
}

/// Where a pixel of a canvas is on the screen.
fn on_screen(kiln: &mut Kiln, name: &str, [x, y]: [f32; 2], size: [u32; 2]) -> Pos2 {
    let id = kiln.document(name);
    let canvas = *kiln.project().boards[&id].canvases.keys().next().unwrap();
    let at = kiln.window().views[0].board.place_of(Place::canvas(id, canvas)).expect("it is in sight");
    at.min + vec2(x / size[0] as f32, y / size[1] as f32) * at.size()
}

fn friend(layers: &Layers) -> Option<&Layer> {
    layers.list().iter().find(|layer| layer.name == "Friend")
}

fn lies(kiln: &mut Kiln) -> Lies {
    let layers = now(kiln.window(), "card").unwrap();
    match &friend(&layers).expect("the layer is there").kind {
        LayerKind::Received(received) => received.lies(),
        _ => panic!("it is an ordinary layer now"),
    }
}

#[test]
fn the_picture_of_another_drawing_comes_and_is_not_in_the_file() {
    let mut kiln = with_pair();
    let hero = mixed(&patterned(HERO, 7));
    let card = looks(kiln.window(), "card").unwrap();
    for (x, y) in [(0, 0), (59, 0), (30, 20), (59, 39)] {
        assert_eq!(pixel(&card, [x + 10, y + 20]), hero[(y * HERO[0] + x) as usize], "{x}, {y}");
    }
    assert_eq!(pixel(&card, [5, 5]), [255; 4]);
    let card = read(&kiln.art("card"));
    let LayerKind::Received(received) = &friend(card.canvases.values().next().unwrap()).unwrap().kind else { panic!("it is one") };
    assert!(received.source().is_none());
}

#[test]
fn a_stroke_on_one_shows_on_the_other() {
    let mut kiln = with_pair();
    let before = looks(kiln.window(), "card").unwrap();
    kiln.go_into("hero");
    let from = on_screen(&mut kiln, "hero", [10.0, 20.0], HERO);
    let to = on_screen(&mut kiln, "hero", [50.0, 20.0], HERO);
    drag(&mut kiln, from, to - from);
    kiln.until("the stroke", move |kiln| looks(kiln, "card").is_some_and(|card| card != before));
    let card = looks(kiln.window(), "card").unwrap();
    assert_eq!(pixel(&card, [5, 5]), [255; 4], "and nothing else changed");
}

#[test]
fn painting_on_it_says_where_it_is_edited_and_leads_there() {
    let mut kiln = with_pair();
    let before = looks(kiln.window(), "card");
    let at = on_screen(&mut kiln, "card", [30.0, 40.0], CARD);
    drag(&mut kiln, at, vec2(20.0, 0.0));
    assert_eq!(kiln.said().first().map(String::as_str), Some("Edited on hero"));
    assert!(looks(kiln.window(), "card") == before);
    click(&mut kiln, "Go to hero");
    let hero = kiln.document("hero");
    assert_eq!(kiln.window().views[0].board.open().map(|canvas| canvas.document), Some(hero));
}

#[test]
fn it_is_moved_with_the_mouse_and_undo_puts_it_back() {
    let mut kiln = with_pair();
    kiln.key(NONE, Key::V);
    let (from, to) = (on_screen(&mut kiln, "card", [30.0, 35.0], CARD), on_screen(&mut kiln, "card", [37.0, 30.0], CARD));
    drag(&mut kiln, from, to - from);
    assert_eq!(lies(&mut kiln).corners, corners([17.0, 15.0]));
    kiln.ctrl(Key::Z);
    assert_eq!(lies(&mut kiln).corners, corners([10.0, 20.0]));
    kiln.ctrl(Key::Y);
    kiln.save();
    kiln.again();
    kiln.go_into("card");
    assert_eq!(lies(&mut kiln).corners, corners([17.0, 15.0]), "and it is saved");
}

#[test]
fn a_box_that_is_dragged_goes_back_with_escape() {
    let mut kiln = with_pair();
    kiln.key(NONE, Key::V);
    let from = on_screen(&mut kiln, "card", [30.0, 35.0], CARD);
    kiln.harness.event(Event::PointerMoved(from));
    kiln.harness.step();
    button(&mut kiln, from, LEFT, true);
    kiln.harness.event(Event::PointerMoved(from + vec2(40.0, 0.0)));
    kiln.harness.step();
    kiln.key(NONE, Key::Escape);
    button(&mut kiln, from + vec2(40.0, 0.0), LEFT, false);
    assert_eq!(lies(&mut kiln).corners, corners([10.0, 20.0]));
}

#[test]
fn a_layer_with_a_locked_position_stays_where_it_is() {
    let mut kiln = with_pair();
    click(&mut kiln, "Lock position");
    kiln.key(NONE, Key::V);
    let from = on_screen(&mut kiln, "card", [30.0, 35.0], CARD);
    drag(&mut kiln, from, vec2(40.0, 0.0));
    assert!(kiln.said()[0].contains("position is locked"), "{:?}", kiln.said());
    // The bar is there, and off.
    click(&mut kiln, "Mirror left to right");
    assert_eq!(lies(&mut kiln).corners, corners([10.0, 20.0]));
}

#[test]
fn undo_on_the_board_never_makes_a_circle() {
    let mut kiln = with_pair();
    let (hero, card) = (kiln.document("hero"), kiln.document("card"));
    let canvas = |kiln: &mut Kiln, id| Place::canvas(id, *kiln.project().boards[&id].canvases.keys().next().unwrap());
    let (hero, card) = (canvas(&mut kiln, hero), canvas(&mut kiln, card));
    // Card lets go of it in the canvas, so that hero can take card and let go of that on the board.
    pick_in_menu(&mut kiln, "Friend", "Make it mine");
    let start = place_of(&kiln, "Picture out of card");
    let end = on_screen(&mut kiln, "hero", [0.0, HERO[1] as f32 / 2.0], HERO);
    drag(&mut kiln, start, end - start);
    let at = place_of(&kiln, "card into hero");
    drag(&mut kiln, at, vec2(0.0, 260.0));
    kiln.key(NONE, Key::Escape);
    kiln.window().views[0].board.go_into(Some(card));
    kiln.ctrl(Key::Z);
    kiln.window().views[0].board.go_into(None);
    kiln.ctrl(Key::Z);
    let wired = |kiln: &mut Kiln, name: &str| now(kiln.window(), name).unwrap().list().iter().filter(|layer| layer.from.is_some()).count();
    assert_eq!((wired(&mut kiln, "card"), wired(&mut kiln, "hero")), (1, 0));
    assert_ne!(hero, card);
}

#[test]
fn made_ones_own_it_stays_as_it_looks_and_the_wire_goes() {
    let mut kiln = with_pair();
    let before = looks(kiln.window(), "card");
    pick_in_menu(&mut kiln, "Friend", "Make it mine");
    let layers = now(kiln.window(), "card").unwrap();
    let layer = friend(&layers).unwrap();
    assert!(matches!(layer.kind, LayerKind::Paint(_)) && layer.from.is_none());
    assert!(looks(kiln.window(), "card") == before);
    // A step from a panel is what Undo is about.
    kiln.ctrl(Key::Z);
    assert!(friend(&now(kiln.window(), "card").unwrap()).unwrap().from.is_some());
}

#[test]
fn a_wire_that_is_pulled_away_takes_the_layer_and_undo_brings_it_back() {
    let mut kiln = with_pair();
    let (hero, card) = (kiln.document("hero"), kiln.document("card"));
    let id = friend(&now(kiln.window(), "card").unwrap()).unwrap().id;
    let wires = |kiln: &mut Kiln| {
        let layers = now(kiln.window(), "card").unwrap();
        layers.get(id).and_then(|layer| layer.from.as_ref().map(|from| from.place.document))
    };
    assert_eq!(wires(&mut kiln), Some(hero));
    let at = place_of(&kiln, "Friend into card");
    drag(&mut kiln, at, vec2(-30.0, 260.0));
    kiln.key(NONE, Key::Escape);
    assert_eq!(wires(&mut kiln), None);
    kiln.ctrl(Key::Z);
    assert_eq!(wires(&mut kiln), Some(hero));
    came(&mut kiln);
    assert!(kiln.project().boards.contains_key(&card));
}

#[test]
fn a_wire_to_a_canvas_makes_a_layer_and_one_back_a_guide() {
    let (hero, _) = pair();
    let card = Drawing::new("card", Layers::blank(CARD, [255; 4])).0;
    let mut kiln = with_drawings(&[("card", &card), ("hero", &hero)]);
    let join = |kiln: &mut Kiln, from: &str, to: &str| {
        kiln.go_into(from);
        // The dots show near the pointer.
        let size = if from == "hero" { HERO } else { CARD };
        let near = on_screen(kiln, from, [size[0] as f32 - 1.0, size[1] as f32 / 2.0], size);
        kiln.harness.event(Event::PointerMoved(near));
        kiln.step();
        let start = place_of(kiln, &format!("Picture out of {from}"));
        let size = if to == "hero" { HERO } else { CARD };
        let end = on_screen(kiln, to, [0.0, size[1] as f32 / 2.0], size);
        drag(kiln, start, end - start);
    };
    join(&mut kiln, "hero", "card");
    join(&mut kiln, "card", "hero");
    let top = |kiln: &mut Kiln, name: &str| now(kiln.window(), name).unwrap().list().last().unwrap().clone();
    let (on_card, on_hero) = (top(&mut kiln, "card"), top(&mut kiln, "hero"));
    assert!(on_card.from.is_some() && !on_card.only_here && on_card.name == "hero");
    assert!(on_hero.from.is_some() && on_hero.only_here, "it would show itself");
}

#[test]
fn a_drawing_that_is_used_is_not_deleted() {
    let mut kiln = with_pair();
    pick_in_menu(&mut kiln, "hero", "Delete");
    assert!(kiln.said().iter().any(|words| words.contains("card")), "{:?}", kiln.said());
    let hero = kiln.document("hero");
    assert!(kiln.project().boards.contains_key(&hero));
}

#[test]
fn what_came_shows_at_once_the_next_time_and_without_the_kept_files_too() {
    let mut kiln = with_pair();
    // A change, so that there is something to save.
    pick_in_menu(&mut kiln, "Friend", "Only to look at");
    kiln.save();
    let kept = kiln.moss.join(".kiln/cache/paint/results").join(kiln.document("card").to_string());
    let files = || fs::read_dir(&kept).map_or(0, |files| files.count());
    assert_eq!(files(), 1);
    kiln.again();
    kiln.go_into("card");
    came(&mut kiln);
    kiln.ask(Request::Project(None));
    fs::remove_dir_all(&kept).unwrap();
    kiln.open_project();
    kiln.go_into("card");
    came(&mut kiln);
}

#[test]
fn a_drawing_that_is_missing_is_told_and_the_place_stays() {
    let (_, card) = pair();
    let mut kiln = with_drawings(&[("card", &card)]);
    kiln.go_into("card");
    kiln.step();
    assert!(looks(kiln.window(), "card").unwrap().iter().all(|pixel| *pixel == [255; 4]));
    assert!(kiln.harness.query_all_by_label_contains("Missing").next().is_some());
    assert_eq!(lies(&mut kiln).corners, corners([10.0, 20.0]));
}

#[test]
fn a_copy_for_someone_else_has_it_as_an_ordinary_layer() {
    let (_, card) = pair();
    let files = PAINT.files.unwrap();
    let results = files.results.unwrap();
    let canvas = *card.canvases.keys().next().unwrap();
    let id = friend(&card.canvases[&canvas]).unwrap().id;
    let at = tempfile::tempdir().unwrap();
    let entries = kiln_paint::file::to_entries(&card, &Default::default()).unwrap();
    let open = || (files.load)(card.board.id, entries.clone()).unwrap().0;
    let copied = |mut loaded| {
        (results.take_in)(&mut loaded, &card.board);
        let entries = (files.write)(&loaded, &card.board).unwrap();
        let path = at.path().join("copy.kpaint");
        document::save_single(&path, &Document { kind: PAINT.id.into(), kiln_version: VERSION, entries }).unwrap();
        read(&path).canvases.into_values().next().unwrap()
    };
    // Without its picture it goes on saying that something is missing.
    assert!(friend(&copied(open())).unwrap().from.is_some());
    // The picture as Kiln keeps it on this computer.
    let png = kiln_pictures::save::png_small(HERO[0], HERO[1], mixed(&patterned(HERO, 7)).as_flattened()).unwrap();
    fs::write(at.path().join(format!("{canvas}-{id}.png")), png).unwrap();
    let mut loaded = open();
    (results.recall)(&mut loaded, at.path());
    let copy = copied(loaded);
    let layer = friend(&copy).unwrap();
    assert!(layer.from.is_none());
    let LayerKind::Paint(pixels) = &layer.kind else { panic!("it is an ordinary layer") };
    assert_eq!(pixels.read(Area { x: 10, y: 20, ..Area::whole(HERO) }), mixed(&patterned(HERO, 7)));
}
