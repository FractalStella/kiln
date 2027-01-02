//! Drawings on the big canvas of a project: new, seen, opened, renamed and saved.
mod common;

use common::*;
use egui::{Event, Key, Modifiers, PointerButton};
use egui_kittest::kittest::Queryable;
use kiln_documents::document::{self, Document};
use kiln_nodes::board::{Item, Place};
use kiln_paint::Drawing;
use kiln_paint::file::{KIND, Saved, to_entries};
use kiln_window::{Level, Request};
use kiln_work::board::Thing;
use std::fs;
use std::time::{Duration, Instant};

const SIZE: [u32; 2] = [150, 90];

fn drawing(seed: u8) -> Drawing {
    Drawing::new("Canvas", patterned(SIZE, seed)).0
}

/// What stands on the board of a document.
fn names(kiln: &mut Kiln, name: &str) -> Vec<String> {
    let id = kiln.document(name);
    let board = &kiln.project().boards[&id];
    board.canvases.keys().map(|canvas| board.name(Item::Canvas(*canvas))).collect()
}

/// Double-clicks a name on the big canvas and types another one.
fn rename(kiln: &mut Kiln, from: &str, to: &str) {
    // Everything is shown when nothing is picked.
    kiln.window().views[0].board.picked.clear();
    kiln.ask(Request::Run("big_canvas", "big_canvas", "show_picked"));
    let at = kiln.harness.get_all_by_label(&format!("Name of {from}")).next().expect("it has a name on the big canvas").rect().center();
    kiln.harness.event(Event::PointerMoved(at));
    for pressed in [true, false, true, false] {
        kiln.harness.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        kiln.harness.step();
    }
    kiln.step();
    kiln.ctrl(Key::A);
    kiln.harness.event(Event::Text(to.into()));
    kiln.key(Modifiers::NONE, Key::Enter);
}

#[test]
fn a_new_drawing_asks_for_its_name_and_size_and_is_saved_under_that_name() {
    let mut kiln = with_drawings(&[]);
    kiln.ask(Request::New("paint"));
    assert!(kiln.shows("New drawing") && kiln.project().documents.is_empty(), "nothing is there before the user said so");
    kiln.fill_in("Name", "Hero");
    kiln.harness.get_by_label("64 × 64 px").click();
    kiln.step();
    kiln.click_button("Create drawing");
    assert_eq!(names(&mut kiln, "Hero"), ["Hero"]);
    assert!(kiln.files().is_empty(), "it is written when the user saves");
    kiln.save();
    assert_eq!(kiln.files(), ["Hero"]);
    let saved = read(&kiln.art("Hero"));
    let layers = saved.canvases.values().next().unwrap();
    assert_eq!((layers.size(), layers.list().len()), ([64, 64], 2));
    assert!(mixed(layers).iter().all(|pixel| *pixel == [255; 4]));
}

#[test]
fn cancelling_a_new_drawing_makes_nothing() {
    let mut kiln = with_drawings(&[]);
    kiln.ask(Request::New("paint"));
    kiln.click_button("Cancel");
    assert!(kiln.project().documents.is_empty());
}

#[test]
fn only_the_drawing_that_the_user_goes_into_has_its_pixels() {
    let mut kiln = with_drawings(&[("hero", &drawing(1)), ("tree", &drawing(2))]);
    assert!(!kiln.is_open("hero") && !kiln.is_open("tree"));
    kiln.go_into("hero");
    assert!(kiln.is_open("hero") && !kiln.is_open("tree"));
    kiln.go_into("tree");
    assert!(kiln.is_open("hero"), "it stays, with its undo");
}

#[test]
fn a_drawing_that_is_opened_and_saved_has_the_same_pixels() {
    let mut two = drawing(1);
    two.add("Another", [300, 0], patterned([33, 500], 9));
    let mut kiln = with_drawings(&[("hero", &two)]);
    kiln.go_into("hero");
    // Something else than pixels changes, so that the file is written.
    rename(&mut kiln, "hero", "knight");
    kiln.save();
    assert_eq!(kiln.files(), ["knight"]);
    let saved = read(&kiln.art("knight"));
    assert_eq!(saved.canvases.len(), 2);
    for (canvas, layers) in &two.canvases {
        assert_eq!(pixels(&saved.canvases[canvas]), pixels(layers));
        assert_eq!(saved.board.canvases[canvas].name, two.board.canvases[canvas].name);
    }
}

#[test]
fn renaming_the_only_canvas_renames_the_file_also_when_nobody_opened_it() {
    let hero = drawing(1);
    let mut kiln = with_drawings(&[("hero", &hero)]);
    assert_eq!(names(&mut kiln, "hero"), ["hero"]);
    rename(&mut kiln, "hero", "knight");
    assert_eq!(names(&mut kiln, "hero"), ["knight"], "the file has its old name until the user saves");
    kiln.save();
    assert_eq!(kiln.files(), ["knight"]);
    assert_eq!(pixels(&read(&kiln.art("knight")).canvases[&hero.main.unwrap()]), pixels(&hero.canvases[&hero.main.unwrap()]));
    kiln.window().views[0].board.go_into(None);
    kiln.ctrl(Key::Z);
    kiln.save();
    assert_eq!(kiln.files(), ["hero"]);
    kiln.again();
    assert_eq!(names(&mut kiln, "hero"), ["hero"]);
}

#[test]
fn one_more_canvas_goes_in_the_drawing_and_the_first_keeps_its_name() {
    let mut kiln = with_drawings(&[("hero", &drawing(1))]);
    kiln.go_into("hero");
    kiln.ask(Request::Add);
    kiln.harness.get_by_label("New canvas").click();
    kiln.step();
    kiln.fill_in("Name", "mask");
    kiln.click_button("Create canvas");
    let mut all = names(&mut kiln, "hero");
    all.sort();
    assert_eq!(all, ["hero", "mask"]);
    let id = kiln.document("hero");
    assert_eq!(kiln.project().boards[&id].name, "hero");
    kiln.save();
    assert_eq!((kiln.files(), read(&kiln.art("hero")).canvases.len()), (vec!["hero".to_string()], 2));
    // Undo takes it away with what it holds, and doing it again brings it back.
    kiln.window().views[0].board.go_into(None);
    kiln.ctrl(Key::Z);
    kiln.save();
    assert_eq!(read(&kiln.art("hero")).canvases.len(), 1);
    kiln.ctrl(Key::Y);
    kiln.save();
    assert_eq!(read(&kiln.art("hero")).canvases.len(), 2);
}

#[test]
fn a_deleted_drawing_that_nobody_opened_comes_back_with_its_pixels() {
    let hero = drawing(7);
    let mut kiln = with_drawings(&[("hero", &hero)]);
    let (id, canvas) = (kiln.document("hero"), hero.main.unwrap());
    let view = &mut kiln.window().views[0].board;
    view.picked = [Thing::Item(Place::canvas(id, canvas))].into();
    kiln.ask(Request::Run("big_canvas", "big_canvas", "delete"));
    kiln.save();
    assert!(kiln.files().is_empty());
    kiln.ctrl(Key::Z);
    kiln.save();
    assert_eq!(pixels(&read(&kiln.art("hero")).canvases[&canvas]), pixels(&hero.canvases[&canvas]));
}

#[test]
fn a_deleted_canvas_comes_back_after_kiln_was_closed() {
    let (hero, card) = (drawing(7), drawing(2));
    let mut kiln = with_drawings(&[("hero", &hero), ("card", &card)]);
    let canvas = kiln.go_into("hero");
    kiln.go_into("card");
    kiln.window().views[0].board.picked = [Thing::Item(canvas)].into();
    kiln.ask(Request::Run("big_canvas", "big_canvas", "delete"));
    kiln.save();
    assert_eq!(kiln.files(), ["card"]);
    kiln.again();
    kiln.go_into("card");
    kiln.ask(Request::Run("paint", "paint", "restore_canvas"));
    let since = Instant::now();
    while !kiln.shows("Restore") {
        assert!(since.elapsed() < Duration::from_secs(20), "it never asked");
        kiln.step();
    }
    kiln.click_button("Restore");
    let id = kiln.document("card");
    kiln.until("the canvas", |kiln| kiln.open.as_ref().is_some_and(|open| open.boards[&id].canvases.len() == 2));
    kiln.save();
    let wanted = pixels(&hero.canvases[&hero.main.unwrap()]);
    assert!(read(&kiln.art("card")).canvases.values().any(|layers| pixels(layers) == wanted));
}

#[test]
fn a_damaged_drawing_says_so_keeps_its_old_file_and_the_others_open() {
    let mut kiln = with_drawings(&[("hero", &drawing(1)), ("torn", &drawing(2)), ("tree", &drawing(3))]);
    kiln.ask(Request::Project(None));
    let (hero, torn) = (kiln.art("hero"), kiln.art("torn"));
    let text = fs::read_to_string(&hero).unwrap();
    let damaged = text.replacen("\"name\": \"Layer 1\"", "\"opacity\": \"loud\", \"name\": \"Layer 1\"", 1);
    assert_ne!(text, damaged);
    fs::write(&hero, &damaged).unwrap();
    fs::write(&torn, "{ broken").unwrap();
    kiln.open_project();
    let said = kiln.said();
    assert!(said.iter().any(|words| words.starts_with("Parts of hero could not be read")), "{said:?}");
    assert!(said.iter().any(|words| words.starts_with("torn.kpaint could not be read")), "{said:?}");
    assert!(kiln.window().messages.list().iter().any(|message| message.level == Level::Error));
    kiln.go_into("tree");
    kiln.go_into("hero");
    rename(&mut kiln, "hero", "knight");
    kiln.save();
    let mut kept = vec![kiln.moss.join(".kiln/backups")];
    let mut old = false;
    while let Some(folder) = kept.pop() {
        for file in fs::read_dir(folder).unwrap().map(|file| file.unwrap().path()) {
            if file.is_dir() { kept.push(file) } else { old |= fs::read_to_string(&file).is_ok_and(|text| text == damaged) }
        }
    }
    assert!(old, "the damaged file is in the backups as it was");
    assert_eq!(fs::read_to_string(&torn).unwrap(), "{ broken", "what cannot be read is never written over");
}

#[test]
fn a_picture_is_kept_for_a_drawing_that_nobody_opened() {
    let mut kiln = with_drawings(&[("hero", &drawing(1))]);
    let previews = kiln.moss.join(".kiln/cache/paint/previews");
    kiln.until("the picture", |_| fs::read_dir(&previews).is_ok_and(|mut all| all.next().is_some()));
    assert!(!kiln.is_open("hero"));
}

#[test]
fn a_damaged_picture_of_a_drawing_that_nobody_opened_is_never_saved_over_in_silence() {
    let hero = drawing(1);
    let mut kiln = with_drawings(&[("hero", &hero)]);
    kiln.ask(Request::Project(None));
    let mut entries = to_entries(&hero, &Saved::default()).unwrap();
    let picture = entries.0.keys().find(|name| name.starts_with("pixels/")).unwrap().clone();
    entries.add(&picture, b"no picture".to_vec());
    let file = kiln.art("hero");
    document::save(&file, &Document { kind: KIND.into(), kiln_version: VERSION, entries }).unwrap();
    kiln.open_project();
    assert!(!kiln.said().iter().any(|words| words.contains("could not be read")), "nobody read the pixels yet");
    rename(&mut kiln, "hero", "knight");
    assert!(!kiln.is_open("hero"));
    kiln.save();
    let said = kiln.said();
    assert!(said.iter().any(|words| words.starts_with("Parts of") && words.contains("could not be read")), "{said:?}");
    assert!(fs::read_dir(kiln.moss.join(".kiln/backups")).unwrap().next().is_some(), "the old file is kept");
}

#[test]
fn a_new_canvas_in_a_drawing_that_was_deleted_meanwhile_makes_nothing() {
    let hero = drawing(1);
    let mut kiln = with_drawings(&[("hero", &hero)]);
    kiln.go_into("hero");
    kiln.ask(Request::Part("canvas"));
    let (id, canvas) = (kiln.document("hero"), hero.main.unwrap());
    let view = &mut kiln.window().views[0].board;
    view.go_into(None);
    view.picked = [Thing::Item(Place::canvas(id, canvas))].into();
    kiln.ask(Request::Run("big_canvas", "big_canvas", "delete"));
    assert!(!kiln.project().boards.contains_key(&id));
    kiln.click_button("Create canvas");
    assert!(!kiln.project().boards.contains_key(&id));
}
