//! The big canvas in Kiln's window, used as a user does: modules, documents, views and undo.
mod common;

use common::*;
use egui::{Key, Modifiers, pos2};
use kiln_nodes::board::Place;
use kiln_nodes::id::Id;
use kiln_window::{Level, Page, Request, State};
use kiln_work::board::Thing;
use std::fs;
use std::sync::{Arc, Mutex};

const NONE: Modifiers = Modifiers::NONE;
const CTRL_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::CTRL).plus(Modifiers::SHIFT);
const CTRL: Modifiers = Modifiers::COMMAND.plus(Modifiers::CTRL);

/// The modules that have a group on the big canvas, in the order of their ids.
fn modules(kiln: &mut Kiln) -> Vec<String> {
    let open = kiln.project();
    let mut all: Vec<String> = open.boards[&open.grid].groups.values().filter_map(|group| group.module.clone()).collect();
    all.sort();
    all
}

/// The documents that are read as a whole.
fn read(kiln: &mut Kiln) -> Vec<String> {
    let open = kiln.project();
    let mut all: Vec<String> = open.documents.values().filter(|document| document.is_open()).map(|document| document.name()).collect();
    all.sort();
    all
}

#[test]
fn a_new_project_is_empty_and_gets_the_modules_that_the_user_adds() {
    let (_at, moss, mut kiln) = with_drawings(&[]);
    assert_eq!((kiln.front(), modules(&mut kiln)), ("canvas".into(), vec![]));
    assert!(!moss.join("project.kgrid").exists(), "looking at a project changes nothing in it");
    kiln.click_button("Add");
    kiln.click("Shapes");
    assert_eq!((kiln.front(), modules(&mut kiln)), ("canvas, shapes".into(), vec!["shapes".to_string()]));
    assert!(kiln.shows("Nothing in Shapes yet") && kiln.shows("The panel of Shapes"));
    kiln.click_button("Add");
    kiln.click("Draw");
    assert_eq!(modules(&mut kiln), ["draw", "shapes"]);
    // Both are there, so the menu offers only what goes in them.
    kiln.click_button("Add");
    assert!(kiln.shows("New drawing") && !kiln.shows_part("Keeps shapes for the pictures"));
}

#[test]
fn two_modules_never_stand_on_each_other() {
    let (_at, _, mut kiln) = with_drawings(&[("hero", 1), ("tree", 1)]);
    // The pointer is over the drawings.
    kiln.harness.event(egui::Event::PointerMoved(pos2(800.0, 400.0)));
    kiln.step();
    kiln.click_button("Add");
    kiln.click("Shapes");
    let open = kiln.project();
    let homes: Vec<[i32; 4]> = open.boards[&open.grid].groups.values().filter_map(|group| group.home).collect();
    let [a, b] = homes[..] else { panic!("{homes:?}") };
    assert!(a[0] + a[2] < b[0] || b[0] + b[2] < a[0] || a[1] + a[3] < b[1] || b[1] + b[3] < a[1], "{homes:?}");
    // Nor does one grow into the other.
    let [draw, shapes] = ["draw", "shapes"].map(|id| open.boards[&open.grid].module_group(id).unwrap());
    kiln.ask(Request::New("draw"));
    let open = kiln.project();
    let grid = &open.boards[&open.grid];
    let shapes = grid.groups[&shapes].home.unwrap();
    let drawings = grid.documents.values().filter(|standing| standing.group == Some(draw));
    assert!(drawings.clone().count() == 3 && drawings.clone().all(|standing| standing.at[0] + 320 < shapes[0]), "{drawings:?}");
}

#[test]
fn a_module_from_home_opens_the_last_project_or_asks_for_one() {
    let at = tempfile::tempdir().unwrap();
    let wanted: Arc<Mutex<Vec<&'static str>>> = Arc::default();
    let folder = at.path().join("kiln");
    let begin = || {
        let same = wanted.clone();
        start_with(&folder, LARGE, move |wallpapers| pretend::Pretended { wallpapers, wanted: same.clone(), ..Default::default() })
    };
    let mut kiln = begin();
    kiln.go("Draw");
    assert_eq!((kiln.front(), wanted.lock().unwrap().clone()), ("Home".into(), vec!["draw"]));
    let moss = project(at.path(), "Moss");
    kiln.open_project(&moss);
    kiln.ask(Request::Project(None));
    assert_eq!(kiln.front(), "Home");
    kiln.go("Draw");
    kiln.until("the project", |kiln| kiln.open.is_some());
    assert_eq!((kiln.front(), modules(&mut kiln)), ("canvas, draw".into(), vec!["draw".to_string()]));
    assert_eq!(wanted.lock().unwrap().len(), 1, "nothing was asked this time");
    // And once more goes to the group that is there.
    kiln.go("Draw");
    assert_eq!(modules(&mut kiln), ["draw"]);
}

#[test]
fn going_to_a_module_leaves_the_canvas_of_another() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 1)]);
    kiln.go_into(&art(&moss, "hero"));
    assert_eq!(kiln.front(), "canvas, draw");
    kiln.go("Shapes");
    assert_eq!(kiln.front(), "canvas, shapes");
    assert_eq!(kiln.window().views[0].board.works_in(), None);
}

#[test]
fn drawings_of_the_folder_are_there_and_only_the_one_the_user_goes_into_is_read() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 3), ("tree", 2)]);
    assert_eq!((kiln.project().documents.len(), read(&mut kiln).len()), (2, 0));
    assert!(kiln.shows_part("hero") && !kiln.shows_part("First"));
    kiln.go_into(&art(&moss, "hero"));
    assert_eq!((read(&mut kiln), kiln.front()), (vec!["hero".to_string()], "canvas, draw".into()));
    assert!(kiln.shows("3 lines in this canvas"));
    // It stays when the user goes elsewhere.
    kiln.go_into(&art(&moss, "tree"));
    assert_eq!(read(&mut kiln), ["hero", "tree"]);
}

#[test]
fn a_module_puts_its_own_rows_in_the_add_menu_while_the_user_is_in_a_drawing() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 1)]);
    kiln.click_button("Add");
    assert!(kiln.shows("New drawing") && !kiln.shows("New canvas"), "there is no drawing to put it in");
    kiln.key(NONE, Key::Escape);
    kiln.go_into(&art(&moss, "hero"));
    kiln.click_button("Add");
    kiln.click("New canvas");
    let id = kiln.document(&art(&moss, "hero"));
    let board = &kiln.project().boards[&id];
    let mut names: Vec<String> = board.canvases.values().map(|canvas| canvas.name.clone()).collect();
    names.sort();
    assert_eq!(names, ["More", "hero"], "the first keeps the name that it had");
    let now = kiln.window().views[0].board.open().unwrap();
    assert_eq!(kiln.project().boards[&id].canvases[&now.item.id()].name, "More", "the user is in the new one");
    kiln.window().views[0].board.go_into(None);
    kiln.ctrl(Key::Z);
    assert_eq!(kiln.project().boards[&id].canvases.len(), 1);
    assert!(kiln.unsaved().is_empty(), "undone is as it was saved");
}

#[test]
fn a_part_can_be_added_by_the_search_too_and_has_a_name_of_its_own() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 1)]);
    kiln.ask(Request::Part("canvas"));
    let id = kiln.document(&art(&moss, "hero"));
    assert_eq!(kiln.project().boards[&id].canvases.len(), 1, "the user is in no drawing");
    for _ in 0..2 {
        kiln.go_into(&art(&moss, "hero"));
        kiln.ask(Request::Part("canvas"));
    }
    let mut names: Vec<String> = kiln.project().boards[&id].canvases.values().map(|canvas| canvas.name.clone()).collect();
    names.sort();
    assert_eq!(names, ["More", "More 2", "hero"]);
}

#[test]
fn the_picture_of_a_drawing_that_is_not_read_is_kept() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 3)]);
    let previews = moss.join(".kiln/cache/draw/previews");
    kiln.until("the picture", |_| fs::read_dir(&previews).is_ok_and(|mut all| all.next().is_some()));
    assert!(read(&mut kiln).is_empty());
}

#[test]
fn what_a_canvas_receives_is_read_with_it() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 3), ("tree", 2), ("rock", 1)]);
    let (hero, tree) = (kiln.go_into(&art(&moss, "hero")), kiln.go_into(&art(&moss, "tree")));
    join(&mut kiln, tree, hero);
    kiln.save();
    kiln.ask(Request::Project(None));
    kiln.open_project(&moss);
    kiln.go_into(&art(&moss, "hero"));
    kiln.until("the other one", |kiln| {
        let open = kiln.open.as_ref().unwrap();
        open.documents.values().filter(|document| document.is_open()).count() == 2
    });
    assert_eq!(read(&mut kiln), ["hero", "tree"]);
    let open = kiln.project();
    let wires = open.boards.len();
    assert_eq!(wires, 4, "three drawings and the canvas itself");
}

/// Puts one canvas under another, as the module does when it is told to.
fn join(kiln: &mut Kiln, from: Place, to: Place) {
    for (canvas, action) in [(from, "remember"), (to, "join")] {
        kiln.window().views[0].board.go_into(Some(canvas));
        kiln.step();
        let module = kiln.project().kind_of(canvas.document).unwrap().id;
        kiln.ask(Request::Run(module, if module == "draw" { "pretend_draw" } else { "pretend_shapes" }, action));
    }
    assert!(!kiln.unsaved().is_empty(), "{}", kiln.said());
}

#[test]
fn a_module_that_others_use_cannot_be_deleted_and_an_unused_one_comes_back() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 1)]);
    kiln.ask(Request::New("shapes"));
    let (hero, shapes) = (kiln.document(&art(&moss, "hero")), kiln.project().documents.keys().copied().collect::<Vec<_>>());
    let shape = shapes.into_iter().find(|id| *id != hero).unwrap();
    let canvas = |kiln: &mut Kiln, id: Id| Place::canvas(id, *kiln.project().boards[&id].canvases.keys().next().unwrap());
    kiln.go_into(&art(&moss, "hero"));
    let (from, to) = (canvas(&mut kiln, shape), canvas(&mut kiln, hero));
    join(&mut kiln, from, to);
    let delete = |kiln: &mut Kiln| {
        let open = kiln.project();
        let group = open.boards[&open.grid].module_group("shapes").unwrap();
        let thing = Thing::Group(open.grid, group);
        kiln.window().views[0].board.picked = [thing].into();
        kiln.ask(Request::Run("big_canvas", "big_canvas", "delete"));
    };
    delete(&mut kiln);
    assert_eq!(modules(&mut kiln), ["draw", "shapes"], "a drawing uses a shape");
    kiln.ctrl(Key::Z);
    delete(&mut kiln);
    assert_eq!(modules(&mut kiln), ["draw"]);
    assert!(!kiln.project().boards.contains_key(&shape));
    kiln.ctrl(Key::Z);
    assert_eq!(modules(&mut kiln), ["draw", "shapes"]);
    assert!(kiln.project().boards.contains_key(&shape));
}

#[test]
fn each_canvas_has_its_own_undo_and_the_board_another() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 1), ("tree", 1)]);
    kiln.go_into(&art(&moss, "hero"));
    kiln.key(NONE, Key::L);
    kiln.key(NONE, Key::L);
    assert!(kiln.shows("3 lines in this canvas"));
    kiln.go_into(&art(&moss, "tree"));
    kiln.key(NONE, Key::L);
    kiln.ctrl(Key::Z);
    assert!(kiln.shows("1 lines in this canvas"));
    assert_eq!(kiln.unsaved(), ["hero"], "undone is as it was saved");
    kiln.go_into(&art(&moss, "hero"));
    kiln.ctrl(Key::Z);
    assert!(kiln.shows("2 lines in this canvas"));
    kiln.ctrl(Key::Y);
    assert!(kiln.shows("3 lines in this canvas"));
    // Outside of all canvases the last thing on the board is undone.
    kiln.ask(Request::Show("shapes"));
    kiln.window().views[0].board.go_into(None);
    kiln.step();
    kiln.ctrl(Key::Z);
    assert_eq!(modules(&mut kiln), ["draw"]);
    assert_eq!(kiln.unsaved(), ["hero"]);
}

#[test]
fn a_step_in_the_history_is_gone_to_forth_and_back() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 1)]);
    let canvas = kiln.go_into(&art(&moss, "hero"));
    (0..3).for_each(|_| kiln.key(NONE, Key::L));
    for (done, says) in [(0, "1 lines"), (2, "3 lines"), (1, "2 lines"), (99, "4 lines")] {
        kiln.ask(Request::GoTo(canvas, done));
        assert!(kiln.shows(&format!("{says} in this canvas")), "after going to {done}");
    }
}

#[test]
fn another_view_shows_the_same_canvas_at_its_own_place() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 1)]);
    kiln.go_into(&art(&moss, "hero"));
    kiln.key(CTRL_SHIFT, Key::P);
    assert_eq!(kiln.window().views.len(), 2);
    let title = "Moss, view 2";
    assert!(kiln.others.borrow().drawn.iter().any(|drawn| drawn.starts_with(title)));
    // What is done in one is there in the other.
    kiln.key(NONE, Key::L);
    let canvas = kiln.window().views[0].board.open();
    kiln.window().views[1].board.go_into(canvas);
    kiln.step();
    kiln.key_in(title, NONE, Key::L);
    assert!(kiln.shows("3 lines in this canvas"));
    kiln.key_in(title, CTRL, Key::Z);
    assert!(kiln.shows("2 lines in this canvas"), "one undo for both");
    let before = kiln.window().views[0].board.place();
    kiln.window().views[1].board.go_back_to((pos2(5000.0, 5000.0), 0.5));
    kiln.step();
    assert_eq!(kiln.window().views[0].board.place(), before);
    // Home shows in Kiln's own window, and the other one goes on.
    kiln.key(Modifiers::ALT, Key::Home);
    assert_eq!((kiln.front(), kiln.window().views.len()), ("Home".into(), 2));
    kiln.others.borrow_mut().close = Some(title.into());
    kiln.step();
    assert_eq!(kiln.window().views.len(), 1);
}

#[test]
fn a_project_opens_where_it_was_left() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 1)]);
    let hero = kiln.go_into(&art(&moss, "hero"));
    kiln.key(CTRL_SHIFT, Key::P);
    let group = {
        let open = kiln.project();
        (open.grid, open.boards[&open.grid].module_group("draw").unwrap())
    };
    kiln.window().views[0].board.go_back_to((pos2(300.0, 200.0), 0.5));
    kiln.step();
    kiln.window().closed.insert(group);
    kiln.step();
    kiln.ask(Request::Project(None));
    assert!(kiln.window().views.len() == 1 && kiln.window().closed.is_empty(), "none of it stays behind");
    kiln.open_project(&moss);
    kiln.step();
    let (middle, zoom) = kiln.window().views[0].board.place().unwrap();
    assert!((middle - pos2(300.0, 200.0)).length() < 1.0 && (zoom - 0.5).abs() < 0.01, "{middle} {zoom}");
    assert_eq!((kiln.window().views.len(), kiln.window().closed.contains(&group)), (2, true));
    assert_eq!(kiln.window().views[0].board.open(), Some(hero));
}

#[test]
fn a_module_that_breaks_takes_nothing_with_it() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 1)]);
    kiln.ask(Request::Show("shapes"));
    kiln.go_into(&art(&moss, "hero"));
    kiln.key(NONE, Key::L);
    kiln.click("Break");
    assert!(kiln.shows("Draw stopped"));
    assert_eq!(kiln.window().messages.list()[0].level, Level::Error);
    kiln.ask(Request::Show("shapes"));
    assert!(kiln.shows("The panel of Shapes"));
    // Nothing is undone in it meanwhile: it would say that it did, and the work would pass for saved.
    kiln.go_into(&art(&moss, "hero"));
    kiln.ctrl(Key::Z);
    assert!(kiln.said().contains("Press Try again in its group first"), "{}", kiln.said());
    // What was done before is still there, and can be saved.
    assert_eq!(kiln.unsaved()[0], "hero");
    kiln.ask(Request::Show("draw"));
    kiln.click_button("Try again");
    kiln.go_into(&art(&moss, "hero"));
    assert!(kiln.shows("2 lines in this canvas"));
}

#[test]
fn the_search_goes_to_canvases_and_groups() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 1), ("tree", 2)]);
    let tree = kiln.document(&art(&moss, "tree"));
    kiln.key(Modifiers::ALT, Key::Home);
    kiln.ctrl(Key::K);
    kiln.harness.event(egui::Event::Text("tree".into()));
    kiln.step();
    kiln.key(NONE, Key::Enter);
    assert_eq!(kiln.window().views[0].board.open().map(|canvas| canvas.document), Some(tree));
    assert_eq!(kiln.front(), "canvas, draw");
    for (typed, front) in [("add a shape", "canvas, shapes"), ("who does what", "team")] {
        kiln.ctrl(Key::K);
        kiln.harness.event(egui::Event::Text(typed.into()));
        kiln.step();
        kiln.key(NONE, Key::Enter);
        assert_eq!(kiln.front(), front);
    }
}

#[test]
fn an_example_is_a_document_of_its_own() {
    let (_at, _, mut kiln) = with_drawings(&[("hero", 1)]);
    kiln.ask(Request::Example("draw"));
    assert!(kiln.shows("5 lines in this canvas") || kiln.shows("1 lines in this canvas"));
    let open = kiln.project();
    let new = open.documents.iter().find(|(_, document)| document.name() == "New drawing").map(|(id, _)| *id).unwrap();
    assert_eq!((open.boards[&new].canvases.len(), open.boards[&new].nodes.len()), (2, 1));
    assert_eq!(kiln.unsaved(), ["New drawing", "The big canvas"]);
}

#[test]
fn a_file_that_cannot_be_read_says_why_and_the_others_open() {
    let at = tempfile::tempdir().unwrap();
    let moss = project(at.path(), "Moss");
    drawing(&art(&moss, "hero"), 1);
    fs::write(art(&moss, "broken"), "nothing of Kiln").unwrap();
    let mut kiln = start(&at.path().join("kiln"), LARGE);
    kiln.open_project(&moss);
    assert_eq!(kiln.project().documents.len(), 1);
    assert_eq!(kiln.said(), "broken.kdraw could not be read, so it is not on the big canvas. Its file stays as it is");
    assert!(kiln.window().messages.list()[0].details.is_some());
    assert_eq!(fs::read(art(&moss, "broken")).unwrap(), b"nothing of Kiln");
    // One that was whole when the project opened, and is not any more.
    let hero = art(&moss, "hero");
    fs::write(&hero, "nothing of Kiln").unwrap();
    kiln.ask(Request::Open(hero.clone()));
    kiln.until("the message", |kiln| kiln.messages.list().len() > 1);
    let open = kiln.project();
    let failed = open.documents.values().filter(|document| matches!(document.state, State::Failed(_))).count();
    assert!(failed == 1 || open.documents.values().any(|document| !document.is_open()));
}

#[test]
fn a_copy_of_a_file_is_a_document_of_its_own() {
    let at = tempfile::tempdir().unwrap();
    let moss = project(at.path(), "Moss");
    drawing(&art(&moss, "hero"), 1);
    fs::copy(art(&moss, "hero"), art(&moss, "hero copy")).unwrap();
    let mut kiln = start(&at.path().join("kiln"), LARGE);
    kiln.open_project(&moss);
    let (hero, copy) = (kiln.document(&art(&moss, "hero")), kiln.document(&art(&moss, "hero copy")));
    assert_ne!(hero, copy);
    assert!(kiln.unsaved().contains(&"hero copy".to_string()), "its new id is not in its file yet");
    kiln.save();
    kiln.ask(Request::Project(None));
    kiln.open_project(&moss);
    assert_eq!((kiln.document(&art(&moss, "hero")), kiln.document(&art(&moss, "hero copy"))), (hero, copy));
    assert!(kiln.unsaved().is_empty());
}

#[test]
fn a_file_of_another_project_opens_that_one_and_goes_there() {
    let (at, _, mut kiln) = with_drawings(&[("hero", 1)]);
    let fern = project(at.path(), "Fern");
    drawing(&art(&fern, "leaf"), 4);
    kiln.ask(Request::Open(art(&fern, "leaf")));
    kiln.until("the drawing", |kiln| kiln.views[0].board.open().is_some());
    assert_eq!(kiln.project().project.about.name, "Fern");
    kiln.until("all of it", |kiln| kiln.open.as_ref().unwrap().documents.values().all(|document| document.is_open()));
    assert!(kiln.shows("4 lines in this canvas"));
    // One that belongs to no project, and one that no module opens.
    drawing(&at.path().join("alone.kdraw"), 1);
    kiln.ask(Request::Open(at.path().join("alone.kdraw")));
    assert!(kiln.said().starts_with("alone.kdraw is in no project"), "{}", kiln.said());
    kiln.ask(Request::Open(at.path().join("a.xyz")));
    assert_eq!(kiln.said(), "No module opens a.xyz");
}

#[test]
fn the_project_goes_on_behind_home_and_the_screens() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 1)]);
    kiln.go_into(&art(&moss, "hero"));
    kiln.key(NONE, Key::L);
    kiln.ctrl(Key::Comma);
    assert_eq!(kiln.front(), "settings");
    kiln.click("Back to the canvas");
    assert!(kiln.shows("2 lines in this canvas"));
    kiln.ctrl(Key::Comma);
    kiln.ctrl(Key::W);
    assert_eq!(kiln.window().page, Page::Canvas, "closing a screen shows what was there before");
    kiln.key(Modifiers::ALT, Key::Home);
    assert_eq!(kiln.unsaved(), ["hero"]);
}
