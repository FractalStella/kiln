//! A file that is in no project: it opens as one canvas and nothing else, and is saved where it is.
mod common;

use common::*;
use egui::{Key, Modifiers};
use kiln_project::project::Project;
use kiln_window::{Page, Request};
use kiln_work::board::Thing;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tempfile::TempDir;

const NONE: Modifiers = Modifiers::NONE;

/// Kiln with the project Moss and a drawing beside it of two lines, `alone.kdraw`, which is open.
fn alone() -> (TempDir, PathBuf, PathBuf, Kiln) {
    let (at, moss, mut kiln) = with_drawings(&[("hero", 1)]);
    kiln.save();
    let file = at.path().join("pictures/alone.kdraw");
    drawing(&file, 2);
    open(&mut kiln, &file);
    (at, moss, file, kiln)
}

/// Opens a file without a project, and waits until all of it is read.
fn open(kiln: &mut Kiln, file: &Path) {
    kiln.ask(Request::Open(file.into()));
    is_open(kiln, file);
}

fn is_open(kiln: &mut Kiln, file: &Path) {
    kiln.until("the file", |kiln| {
        let open = kiln.open.as_ref().filter(|open| open.alone.as_deref() == Some(file));
        open.is_some_and(|open| !open.documents.is_empty() && open.documents.values().all(|document| document.is_open()))
    });
}

/// The names of what is in a folder.
fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

/// Copies what is not saved, and drops Kiln without closing it: a crash.
fn crash(mut kiln: Kiln) {
    kiln.window().copy_now();
    for _ in 0..2 {
        kiln.step();
        std::thread::sleep(Duration::from_millis(200));
        kiln.step();
    }
    drop(kiln);
}

#[test]
fn it_shows_one_canvas_and_nothing_else() {
    let (_at, _, file, mut kiln) = alone();
    assert!(kiln.shows("2 lines in this canvas") && kiln.shows("alone"));
    assert!(kiln.window().project().is_none(), "Home and the screens hear of no project");
    for name in ["Add", "Leave full screen", "Big canvas"] {
        assert!(!kiln.shows(name), "{name} leads to a big canvas");
    }
    kiln.key(Modifiers::SHIFT, Key::A);
    kiln.key(Modifiers::SHIFT, Key::Escape);
    kiln.ask(Request::Add);
    let canvas = kiln.window().views[0].board.full_screen();
    assert!(canvas.is_some() && !kiln.shows("Modules"));
    assert!(kiln.unsaved().is_empty(), "opening it changes nothing");
    assert_eq!(names(file.parent().unwrap()), ["alone.kdraw"], "nothing of Kiln's is beside it");
}

#[test]
fn it_is_saved_where_it_is_with_all_that_is_in_it() {
    let (at, moss, file, mut kiln) = alone();
    kiln.key(NONE, Key::L);
    assert_eq!(kiln.unsaved(), ["alone"]);
    kiln.save();
    assert_eq!(lines(&file), 3);
    assert_eq!(names(file.parent().unwrap()), ["alone.kdraw", "alone.kdraw.bak"]);
    kiln.ctrl(Key::Z);
    assert!(kiln.shows("2 lines in this canvas"));
    assert_eq!(kiln.unsaved(), ["alone"], "undo is there as in a project");
    kiln.save();
    // Everything is in the one file: it opens from anywhere.
    let other = at.path().join("other.kdraw");
    fs::rename(&file, &other).unwrap();
    assert_eq!(lines(&other), 2);
    assert_eq!(names(&moss.join("source/art")), ["hero.kdraw"]);
}

#[test]
fn another_view_shows_the_same_canvas_alone() {
    let (_at, _, _, mut kiln) = alone();
    kiln.ask(Request::NewView);
    kiln.key_in("alone, view 2", NONE, Key::L);
    assert!(kiln.shows("3 lines in this canvas"));
    let views = &kiln.window().views;
    assert!(views.len() == 2 && views[0].board.full_screen() == views[1].board.full_screen());
}

#[test]
fn closing_it_asks_about_work_and_leads_home() {
    let (_at, _, file, mut kiln) = alone();
    kiln.key(NONE, Key::L);
    kiln.ctrl(Key::W);
    assert!(kiln.shows("Save alone?"));
    kiln.click_button("Cancel");
    assert!(kiln.window().open.is_some());
    kiln.ctrl(Key::W);
    kiln.click_button("Save");
    kiln.until("it to close", |kiln| kiln.open.is_none());
    assert_eq!((kiln.front().as_str(), lines(&file)), ("Home", 3));
}

#[test]
fn its_work_stays_when_another_file_cannot_be_opened() {
    let (at, _, _, mut kiln) = alone();
    kiln.key(NONE, Key::L);
    let bad = at.path().join("bad.kdraw");
    fs::write(&bad, "nothing of Kiln").unwrap();
    kiln.ask(Request::Open(bad));
    kiln.click_button("Don't save");
    assert!(kiln.said().starts_with("bad.kdraw could not be opened") && kiln.shows("3 lines in this canvas"));
    assert_eq!(kiln.unsaved(), ["alone"]);
}

#[test]
fn what_kiln_notes_about_it_is_no_project() {
    let (_at, moss, _, mut kiln) = alone();
    let folder = kiln.project().project.folder.clone();
    kiln.key(NONE, Key::L);
    kiln.save();
    assert!(folder != moss && Project::open(&folder).is_err());
}

#[test]
fn what_is_new_goes_to_the_last_project() {
    let (_at, moss, _, mut kiln) = alone();
    kiln.ask(Request::New("draw"));
    kiln.until("the project", |kiln| kiln.project().is_some() && kiln.open.as_ref().is_some_and(|open| open.documents.len() == 2));
    assert_eq!(kiln.project().project.folder, moss);
    assert!(!kiln.window().views[0].board.alone && kiln.shows("Add"));
}

#[test]
fn its_module_leads_back_to_it_from_home() {
    let (_at, _, _, mut kiln) = alone();
    kiln.key(Modifiers::ALT, Key::Home);
    kiln.ask(Request::Show("draw"));
    assert!(kiln.window().page == Page::Canvas && kiln.window().project().is_none());
}

#[test]
fn a_file_of_a_project_closes_it_and_the_other_way_round() {
    let (_at, moss, file, mut kiln) = alone();
    kiln.go_into(&art(&moss, "hero"));
    assert_eq!(kiln.project().project.folder, moss);
    kiln.key(NONE, Key::L);
    kiln.ask(Request::Open(file.clone()));
    assert!(kiln.shows("Save Moss?"), "the work of the project is not lost");
    kiln.click_button("Save");
    is_open(&mut kiln, &file);
    assert_eq!(lines(&art(&moss, "hero")), 2);
}

#[test]
fn after_a_crash_its_work_comes_back() {
    let (at, _, file, mut kiln) = alone();
    kiln.key(NONE, Key::L);
    crash(kiln);
    let folder = at.path().join("kiln");
    let mut kiln = start(&folder, LARGE);
    kiln.click_button("Bring it back");
    is_open(&mut kiln, &file);
    assert!(kiln.shows("3 lines in this canvas"));
    assert_eq!((kiln.unsaved(), lines(&file)), (vec!["alone".to_string()], 2));
    crash(kiln);
    // Also when the file itself is gone by then.
    fs::remove_file(&file).unwrap();
    let mut kiln = start(&folder, LARGE);
    kiln.click_button("Bring it back");
    is_open(&mut kiln, &file);
    kiln.save();
    assert_eq!(lines(&file), 3);
}

#[test]
fn one_that_cannot_be_opened_says_why() {
    let (at, _, mut kiln) = with_drawings(&[]);
    kiln.ask(Request::Open(at.path().join("gone.kdraw")));
    assert_eq!(kiln.said(), "gone.kdraw is not there");
    assert!(kiln.window().project().is_some(), "the project stays open");
    let bad = at.path().join("bad.kdraw");
    fs::write(&bad, "nothing of Kiln").unwrap();
    kiln.ask(Request::Open(bad.clone()));
    assert_eq!(kiln.said(), "bad.kdraw could not be opened");
    assert!(kiln.window().project().is_some(), "the project stays open");
    assert_eq!(fs::read(&bad).unwrap(), b"nothing of Kiln");
}

#[test]
fn one_with_several_canvases_says_so_and_the_search_leads_to_the_others() {
    let (at, moss, mut kiln) = with_drawings(&[("hero", 1)]);
    kiln.go_into(&art(&moss, "hero"));

    kiln.ask(Request::Part("canvas"));
    let sent = at.path().join("sent.kdraw");
    kiln.files.lock().unwrap().push(sent.clone());
    kiln.ask(Request::SaveSingle);
    kiln.until("the copy", |kiln| sent.exists() && !kiln.messages.list().is_empty());
    kiln.save();
    open(&mut kiln, &sent);
    assert!(kiln.said().contains("2 canvases"), "{}", kiln.said());
    let first = kiln.window().views[0].board.full_screen().unwrap();
    let id = kiln.document(&sent);
    let other = kiln.project().boards[&id].canvases.keys().map(|canvas| kiln_nodes::board::Place::canvas(id, *canvas));
    let other = other.into_iter().find(|canvas| *canvas != first).unwrap();
    kiln.ask(Request::Go(Thing::Item(other)));
    assert_eq!(kiln.window().views[0].board.full_screen(), Some(other));
    kiln.ask(Request::NewView);
    assert_eq!(kiln.window().views[1].board.full_screen(), Some(other), "a new view shows what this one does");
}
