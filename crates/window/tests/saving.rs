//! Saving the open project, leaving it, and what is there after a crash, used as a user does.
mod common;

use common::*;
use egui::{Key, Modifiers};
use kiln_nodes::board::Place;
use kiln_nodes::{grid, save};
use kiln_window::{Level, Request};
use kiln_work::board::Thing;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

const NONE: Modifiers = Modifiers::NONE;

/// Gives the threads time, and Kiln a frame to hear of them.
fn wait(kiln: &mut Kiln) {
    kiln.step();
    std::thread::sleep(Duration::from_millis(200));
    kiln.step();
}

#[test]
fn a_saved_project_opens_as_it_was() {
    let (at, moss, mut kiln) = with_drawings(&[("hero", 1)]);
    kiln.ask(Request::Show("shapes"));
    kiln.ask(Request::New("draw"));
    kiln.key(NONE, Key::L);
    assert_eq!(kiln.unsaved(), ["New drawing", "The big canvas"]);
    kiln.save();
    let new = art(&moss, "New drawing");
    assert_eq!((lines(&new), lines(&art(&moss, "hero"))), (1, 1));
    let whole = |kiln: &mut Kiln| {
        let open = kiln.project();
        open.boards.iter().map(|(id, board)| (*id, save::write(board))).collect::<Vec<_>>()
    };
    let before = whole(&mut kiln);
    kiln.ask_to_close();
    assert!(kiln.is_closed(), "nothing is left to ask about");
    drop(kiln);
    // The next start opens the last project by itself.
    let mut kiln = start(&at.path().join("kiln"), LARGE);
    kiln.until("the project", |kiln| kiln.open.is_some());
    assert_eq!(whole(&mut kiln), before);
    assert!(kiln.unsaved().is_empty() && kiln.window().messages.list().is_empty());
}

#[test]
fn only_what_changed_is_written() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 1), ("tree", 1)]);
    kiln.save();
    let when = |name: &str| fs::metadata(art(&moss, name)).unwrap().modified().unwrap();
    let before = (when("hero"), when("tree"));
    kiln.go_into(&art(&moss, "hero"));
    kiln.key(NONE, Key::L);
    std::thread::sleep(Duration::from_millis(20));
    kiln.save();
    assert!(when("hero") > before.0 && when("tree") == before.1);
    kiln.ctrl(Key::Z);
    assert_eq!(kiln.unsaved(), ["hero"]);
    kiln.ctrl(Key::Y);
    assert!(kiln.unsaved().is_empty(), "undone and done again is what was saved");
}

#[test]
fn the_user_works_on_while_it_is_saved() {
    let (_at, moss, mut kiln) = with_drawings(&[]);
    // Shapes takes its time to write.
    kiln.ask(Request::New("shapes"));
    kiln.ctrl(Key::S);
    assert!(kiln.project().is_saving() && kiln.shows("Saving…"));
    kiln.ask(Request::Run("shapes", "pretend_shapes", "add"));
    kiln.until("the first", |kiln| !kiln.open.as_ref().unwrap().is_saving());
    let file = moss.join("source/shapes/New set of shapes.kshapes");
    assert_eq!((lines(&file), kiln.unsaved()), (1, vec!["New set of shapes".to_string()]));
    kiln.save();
    assert_eq!(lines(&file), 2);
}

#[test]
fn closing_asks_once_for_the_whole_project() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 1), ("tree", 1)]);
    kiln.save();
    for name in ["hero", "tree"] {
        kiln.go_into(&art(&moss, name));
        kiln.key(NONE, Key::L);
    }
    kiln.ask_to_close();
    kiln.step();
    assert!(!kiln.is_closed() && kiln.shows("Save Moss?") && kiln.shows("hero") && kiln.shows("tree"));
    kiln.click_button("Cancel");
    assert_eq!(kiln.unsaved(), ["hero", "tree"]);
    kiln.ask_to_close();
    kiln.step();
    kiln.click_button("Save");
    let since = Instant::now();
    while !kiln.is_closed() {
        assert!(since.elapsed().as_secs() < 10, "it never closed");
        kiln.harness.step();
    }
    assert_eq!(["hero", "tree"].map(|name| lines(&art(&moss, name))), [2, 2]);
}

#[test]
fn changing_the_project_can_throw_work_away_but_only_when_the_user_says_so() {
    let (at, moss, mut kiln) = with_drawings(&[("hero", 1)]);
    kiln.save();
    let fern = project(at.path(), "Fern");
    kiln.go_into(&art(&moss, "hero"));
    kiln.key(NONE, Key::L);
    kiln.ask(Request::Project(Some(at.path().join("gone"))));
    kiln.click_button("Don't save");
    assert_eq!(kiln.said(), "gone could not be opened");
    assert_eq!((kiln.project().project.about.name.clone(), kiln.unsaved()), ("Moss".into(), vec!["hero".to_string()]), "it stays open");
    kiln.ask(Request::Project(Some(fern.clone())));
    kiln.click_button("Don't save");
    kiln.until("the other project", |kiln| kiln.open.as_ref().is_some_and(|open| open.project.folder == fern));
    assert_eq!(lines(&art(&moss, "hero")), 1);
    assert_eq!(kiln.wallpapers.lock().unwrap().closed, ["draw"], "the program hears which modules closed");
}

#[test]
fn starting_again_asks_first_and_is_forgotten_when_the_user_cancels() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 1)]);
    kiln.go_into(&art(&moss, "hero"));
    kiln.key(NONE, Key::L);
    kiln.ask(Request::Restart);
    kiln.click_button("Cancel");
    assert!(!kiln.window().restarts() && !kiln.is_closed());
    kiln.ask(Request::Restart);
    kiln.click_button("Don't save");
    assert!(kiln.window().restarts());
}

#[test]
fn a_save_that_fails_closes_nothing() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 1)]);
    let hero = art(&moss, "hero");
    kiln.save();
    kiln.go_into(&hero);
    kiln.key(NONE, Key::L);
    fs::remove_file(&hero).unwrap();
    fs::create_dir(&hero).unwrap();
    kiln.ask_to_close();
    kiln.step();
    kiln.click_button("Save");
    kiln.until("the message", |kiln| kiln.messages.list().iter().any(|message| message.level == Level::Error));
    assert!(!kiln.is_closed());
    assert_eq!(kiln.unsaved(), ["hero"]);
}

/// Copies what is not saved, and drops Kiln without closing it: a crash.
fn crash(mut kiln: Kiln) {
    kiln.window().copy_now();
    wait(&mut kiln);
    wait(&mut kiln);
    drop(kiln);
}

#[test]
fn after_a_crash_the_work_comes_back_unsaved() {
    let (at, moss, mut kiln) = with_drawings(&[("hero", 1)]);
    kiln.save();
    kiln.go_into(&art(&moss, "hero"));
    kiln.key(NONE, Key::L);
    kiln.ask(Request::New("draw"));
    crash(kiln);
    let folder = at.path().join("kiln");
    let mut kiln = start(&folder, LARGE);
    assert!(kiln.shows("Bring back unsaved work?") && kiln.shows("hero") && kiln.shows("New drawing"));
    kiln.click_button("Later");
    drop(kiln);
    for _ in 0..2 {
        // A second crash right after it came back loses nothing either.
        let mut kiln = start(&folder, LARGE);
        kiln.click_button("Bring it back");
        kiln.until("the work", |kiln| kiln.open.as_ref().is_some_and(|open| open.unsaved_names().len() == 3));
        assert_eq!(kiln.unsaved(), ["New drawing", "The big canvas", "hero"]);
        assert_eq!(lines(&art(&moss, "hero")), 1, "the file stays until the user saves");
        crash(kiln);
    }
    let mut kiln = start(&folder, LARGE);
    kiln.click_button("Bring it back");
    kiln.until("the work", |kiln| kiln.open.as_ref().is_some_and(|open| open.has_unsaved()));
    kiln.save();
    assert_eq!((lines(&art(&moss, "hero")), lines(&art(&moss, "New drawing"))), (2, 0));
    wait(&mut kiln);
    crash(kiln);
    assert!(!start(&folder, LARGE).shows("Bring back unsaved work?"), "what was saved is not brought back");
}

#[test]
fn work_of_a_project_that_is_not_there_stays_for_later() {
    let (at, moss, mut kiln) = with_drawings(&[("hero", 1)]);
    kiln.go_into(&art(&moss, "hero"));
    kiln.key(NONE, Key::L);
    crash(kiln);
    let folder = at.path().join("kiln");
    fs::rename(&moss, at.path().join("away")).unwrap();
    let mut kiln = start(&folder, LARGE);
    kiln.click_button("Bring it back");
    assert!(kiln.window().open.is_none());
    drop(kiln);
    fs::rename(at.path().join("away"), &moss).unwrap();
    let mut kiln = start(&folder, LARGE);
    kiln.click_button("Bring it back");
    kiln.until("the work", |kiln| kiln.open.as_ref().is_some_and(|open| open.unsaved_names().contains(&"hero".into())));
}

/// Reads what the file of the big canvas says, changes it and writes it.
fn damage(moss: &Path, change: impl FnOnce(&mut serde_json::Value)) {
    let file = moss.join(grid::FILE);
    let mut text = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    change(&mut text);
    fs::write(&file, serde_json::to_vec(&text).unwrap()).unwrap();
}

#[test]
fn a_damaged_big_canvas_opens_as_far_as_it_can_be_read() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 1)]);
    kiln.ask(Request::Show("shapes"));
    kiln.save();
    kiln.ask(Request::Project(None));
    damage(&moss, |text| text["groups"][0]["name"] = 12.into());
    kiln.open_project(&moss);
    assert!(kiln.said().starts_with("Parts of the big canvas could not be read"), "{}", kiln.said());
    let details = kiln.window().messages.list()[0].details.clone().unwrap();
    assert!(details.contains("name"), "it says what was wrong: {details}");
    assert_eq!((kiln.project().documents.len(), kiln.project().boards.len()), (1, 2));
    // Nothing at all can be read: the drawings are still there.
    kiln.ask(Request::Project(None));
    fs::write(moss.join(grid::FILE), "{ broken").unwrap();
    kiln.open_project(&moss);
    kiln.document(&art(&moss, "hero"));
    kiln.save();
    let kept = moss.join(".kiln/backups");
    assert!(fs::read_dir(&kept).unwrap().next().is_some(), "the old file is kept");
    kiln.ask(Request::Project(None));
    damage(&moss, |text| text["format"] = 999.into());
    kiln.ask(Request::Project(Some(moss.clone())));
    kiln.until("the message", |kiln| kiln.messages.list()[0].level == Level::Error);
    assert!(kiln.window().open.is_none(), "one of a newer Kiln is not opened, so it is never saved over");
}

#[test]
fn what_another_program_changed_is_read_again_but_never_over_work() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 1)]);
    kiln.save();
    let hero = art(&moss, "hero");
    kiln.go_into(&hero);
    let id = kiln.document(&hero);
    kiln.key(NONE, Key::L);
    kiln.save();
    // The same drawing with more in it, from a teammate.
    let older = fs::read(&hero).unwrap();
    kiln.key(NONE, Key::L);
    kiln.save();
    assert!(kiln.shows("3 lines in this canvas"));
    std::thread::sleep(Duration::from_millis(20));
    fs::write(&hero, &older).unwrap();
    kiln.until("the file", |kiln| kiln.messages.list().iter().any(|message| message.level == Level::Info));
    kiln.go_into(&hero);
    assert!(kiln.shows("2 lines in this canvas"));
    assert_eq!(kiln.document(&hero), id);
    kiln.key(NONE, Key::L);
    std::thread::sleep(Duration::from_millis(20));
    fs::write(&hero, &older).unwrap();
    kiln.until("the warning", |kiln| kiln.messages.list()[0].level == Level::Warning);
    assert!(kiln.shows("3 lines in this canvas"));
    assert_eq!(kiln.unsaved(), ["hero"]);
}

#[test]
fn a_drawing_that_comes_into_the_folder_appears() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 1)]);
    drawing(&art(&moss, "tree"), 2);
    kiln.ask(Request::LookAgain);
    kiln.until("the new one", |kiln| kiln.open.as_ref().unwrap().documents.len() == 2);
    kiln.go_into(&art(&moss, "tree"));
    assert!(kiln.shows("2 lines in this canvas"));
}

#[test]
fn a_copy_as_one_file_leaves_the_work_where_it_is() {
    let (at, moss, mut kiln) = with_drawings(&[("hero", 1)]);
    let sent = at.path().join("sent.kdraw");
    kiln.go_into(&art(&moss, "hero"));
    kiln.key(NONE, Key::L);
    kiln.files.lock().unwrap().push(sent.clone());
    kiln.ask(Request::SaveSingle);
    kiln.until("the copy", |_| sent.exists());
    wait(&mut kiln);
    assert_eq!((lines(&sent), lines(&art(&moss, "hero"))), (2, 1));
    assert!(kiln.unsaved().contains(&"hero".to_string()));
}

#[test]
fn quitting_waits_for_a_copy_that_is_written() {
    let (at, _, mut kiln) = with_drawings(&[]);
    kiln.ask(Request::New("shapes"));
    kiln.save();
    let sent = at.path().join("sent.kshapes");
    kiln.files.lock().unwrap().push(sent.clone());
    kiln.ask(Request::SaveSingle);
    kiln.ask_to_close();
    assert!(!kiln.is_closed() && !sent.exists());
    let since = Instant::now();
    while !kiln.is_closed() {
        assert!(since.elapsed().as_secs() < 10, "it never closed");
        kiln.harness.step();
    }
    assert_eq!(lines(&sent), 1);
}

/// Deletes the drawing that is in this file, on the big canvas.
fn delete(kiln: &mut Kiln, file: &Path) {
    let id = kiln.document(file);
    let canvas = *kiln.project().boards[&id].canvases.keys().next().unwrap();
    let view = &mut kiln.window().views[0].board;
    view.go_into(None);
    view.picked = [Thing::Item(Place::canvas(id, canvas))].into();
    kiln.ask(Request::Run("big_canvas", "big_canvas", "delete"));
    assert!(!kiln.project().boards.contains_key(&id));
}

#[test]
fn a_deleted_drawing_comes_back_by_undo_or_with_its_file() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 2), ("tree", 1)]);
    let hero = art(&moss, "hero");
    kiln.save();
    let bytes = fs::read(&hero).unwrap();
    // Nobody went into it, so only its file has all of it.
    delete(&mut kiln, &hero);
    kiln.save();
    assert!(!hero.exists());
    kiln.ctrl(Key::Z);
    kiln.save();
    assert_eq!(lines(&hero), 2);
    // The other way: git or the user puts the file back.
    let id = kiln.document(&hero);
    delete(&mut kiln, &hero);
    kiln.save();
    fs::write(&hero, bytes).unwrap();
    kiln.ask(Request::LookAgain);
    kiln.until("the drawing", |kiln| kiln.open.as_ref().unwrap().boards.contains_key(&id));
    assert_eq!(kiln.document(&hero), id, "it is the same one, and no copy");
    kiln.save();
    assert_eq!(lines(&hero), 2, "a save leaves it alone");
}

#[test]
fn work_that_never_was_saved_comes_back_beside_what_has_its_name_now() {
    let (at, moss, mut kiln) = with_drawings(&[]);
    kiln.ask(Request::New("draw"));
    kiln.key(NONE, Key::L);
    crash(kiln);
    let new = art(&moss, "New drawing");
    drawing(&new, 5);
    let mut kiln = start(&at.path().join("kiln"), LARGE);
    kiln.click_button("Bring it back");
    kiln.until("the work", |kiln| kiln.open.as_ref().is_some_and(|open| open.has_unsaved() && open.documents.len() == 2));
    kiln.save();
    assert_eq!((lines(&new), lines(&art(&moss, "New drawing 2"))), (5, 1));
}

#[test]
fn a_file_that_breaks_its_module_does_not_keep_the_others_away() {
    let at = tempfile::tempdir().unwrap();
    let moss = project(at.path(), "Moss");
    drawing(&art(&moss, "hero"), 1);
    pretend::bad_drawing(&art(&moss, "bad"));
    let mut kiln = start(&at.path().join("kiln"), LARGE);
    kiln.open_project(&moss);
    assert_eq!(kiln.project().documents.len(), 1);
    assert!(kiln.said().contains("could not be read"), "{}", kiln.said());
    kiln.go_into(&art(&moss, "hero"));
    kiln.key(NONE, Key::L);
    kiln.save();
    assert_eq!(lines(&art(&moss, "hero")), 2);
}

#[test]
fn a_file_that_was_just_put_in_the_project_opens_at_once() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 1)]);
    let tree = art(&moss, "tree");
    drawing(&tree, 2);
    kiln.ask(Request::Open(tree.clone()));
    kiln.until("all of it", |kiln| kiln.views[0].board.open().is_some());
    assert_eq!(kiln.document(&tree), kiln.window().views[0].board.open().unwrap().document);
}

/// Gives a drawing another name, as the user does on the big canvas.
fn rename(kiln: &mut Kiln, file: &Path, name: &str) {
    let id = kiln.document(file);
    let canvas = *kiln.project().boards[&id].canvases.keys().next().unwrap();
    let view = &mut kiln.window().views[0].board;
    view.go_into(None);
    view.picked = [Thing::Item(Place::canvas(id, canvas))].into();
    kiln.ask(Request::Run("big_canvas", "big_canvas", "rename"));
    kiln.ctrl(Key::A);
    kiln.harness.event(egui::Event::Text(name.into()));
    kiln.key(NONE, Key::Enter);
}

#[test]
fn a_drawing_with_another_name_gets_its_file_renamed_by_a_save() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 2)]);
    let (hero, knight) = (art(&moss, "hero"), art(&moss, "knight"));
    kiln.save();
    rename(&mut kiln, &hero, "knight");
    assert_eq!((kiln.unsaved(), hero.exists()), (vec!["knight".to_string()], true));
    kiln.save();
    assert!(!hero.exists());
    assert_eq!(lines(&knight), 2, "nobody went into it, and it has all its lines");
    kiln.ctrl(Key::Z);
    kiln.save();
    assert!(!knight.exists());
    assert_eq!(lines(&hero), 2);
}

#[test]
fn a_name_that_is_taken_gets_a_number() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 2), ("tree", 1)]);
    let hero = art(&moss, "hero");
    kiln.save();
    let id = kiln.document(&hero);
    rename(&mut kiln, &hero, "tree");
    kiln.save();
    assert_eq!((lines(&art(&moss, "tree")), lines(&art(&moss, "tree 2"))), (1, 2));
    assert_eq!(kiln.project().boards[&id].name, "tree 2", "the big canvas says what the file is called");
    assert!(kiln.unsaved().is_empty());
}

#[test]
fn a_name_that_a_file_cannot_have_is_made_into_one_that_it_can() {
    let (_at, moss, mut kiln) = with_drawings(&[("hero", 2)]);
    let hero = art(&moss, "hero");
    kiln.save();
    kiln.go_into(&hero);
    rename(&mut kiln, &hero, "a/b: c?");
    kiln.save();
    let names: Vec<_> = fs::read_dir(moss.join("source/art")).unwrap().map(|file| file.unwrap().file_name()).collect();
    assert_eq!(names.len(), 1, "{names:?}");
    assert_eq!(lines(&moss.join("source/art").join(&names[0])), 2);
}

#[cfg(unix)]
#[test]
fn a_file_that_another_program_named_keeps_its_name() {
    let (_at, moss, mut kiln) = with_drawings(&[("what?", 1)]);
    let file = art(&moss, "what?");
    kiln.save();
    kiln.go_into(&file);
    kiln.key(NONE, Key::L);
    kiln.save();
    assert_eq!(lines(&file), 2, "Windows would refuse it, but nobody renamed it");
}

#[test]
fn work_with_a_name_that_is_no_file_name_comes_back_inside_the_project() {
    let (at, moss, mut kiln) = with_drawings(&[]);
    kiln.ask(Request::New("draw"));
    kiln.key(NONE, Key::L);
    rename(&mut kiln, &art(&moss, "New drawing"), "../../out/side");
    crash(kiln);
    let mut kiln = start(&at.path().join("kiln"), LARGE);
    kiln.click_button("Bring it back");
    kiln.until("the work", |kiln| kiln.open.as_ref().is_some_and(|open| open.has_unsaved() && open.documents.len() == 1));
    let folder = kiln.project().documents.values().next().unwrap().file.parent().unwrap().to_owned();
    assert_eq!(folder, moss.join("source/art"));
    kiln.save();
    assert_eq!(fs::read_dir(folder).unwrap().count(), 1);
}
