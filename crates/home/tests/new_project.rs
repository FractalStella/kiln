//! Making a project from Home.
mod common;

use common::window::{Kiln, project};
use common::{SIZE, click, place, start};
use egui::{Event, Key, Modifiers};
use kiln_project::list::Projects;
use kiln_settings::folders::Folders;
use kiln_window::Request;
use std::fs;
use std::path::Path;

/// Home with the window open. New projects go in `games`.
fn asked(at: &Path) -> Kiln {
    let own = at.join("kiln");
    Projects::change(&Folders::inside(&own).state, |list| list.home = Some(at.join("games"))).unwrap();
    let mut kiln = start(&own, SIZE);
    click(&mut kiln, "New project…");
    (0..5).for_each(|_| kiln.step());
    kiln
}

fn write(kiln: &mut Kiln, words: &str) {
    kiln.harness.event(Event::Text(words.into()));
    kiln.step();
    kiln.step();
}

#[test]
fn a_project_is_made_in_a_folder_of_its_own_and_opens() {
    let at = tempfile::tempdir().unwrap();
    let mut kiln = asked(at.path());
    // The name has the keyboard from the start.
    write(&mut kiln, "Boss: one");
    let folder = at.path().join("games/Boss_ one");
    assert!(kiln.shows(&folder.display().to_string()), "it says where the project goes");
    kiln.key(Modifiers::NONE, Key::Enter);
    kiln.until("the project", |kiln| kiln.project().is_some());
    let project = kiln.window().project().unwrap().clone();
    assert_eq!((&*project.about.name, &project.folder), ("Boss: one", &folder));
    assert!(folder.join(".git").is_dir());
    assert!(fs::read_to_string(folder.join(".gitignore")).unwrap().contains("/.kiln/"));
    assert!(!kiln.shows("New project"), "the window is gone");
    assert!(place(&kiln, "Boss: one").is_positive(), "it is in the list");
}

#[test]
fn another_place_can_be_chosen_and_a_folder_with_files_is_refused() {
    let at = tempfile::tempdir().unwrap();
    let other = at.path().join("other");
    fs::create_dir_all(other.join("Moss")).unwrap();
    fs::write(other.join("Moss/notes.txt"), "mine").unwrap();
    let mut kiln = asked(at.path());
    write(&mut kiln, "Moss");
    kiln.files.lock().unwrap().push(other.clone());
    click(&mut kiln, "Change…");
    common::wait(&mut kiln, &other.join("Moss").display().to_string());
    click(&mut kiln, "Create");
    common::wait(&mut kiln, "already holds files");
    assert!(kiln.window().project().is_none() && !other.join("Moss/project.kproject").exists());
    // The choice is for this project only.
    kiln.key(Modifiers::NONE, Key::Escape);
    click(&mut kiln, "New project…");
    common::wait(&mut kiln, &at.path().join("games/Project").display().to_string());
}

#[test]
fn cancel_and_an_empty_name_make_nothing() {
    let at = tempfile::tempdir().unwrap();
    let mut kiln = asked(at.path());
    kiln.key(Modifiers::NONE, Key::Enter);
    (0..5).for_each(|_| kiln.step());
    assert!(kiln.shows("New project") && !at.path().join("games").exists());
    let mut kiln = asked(at.path());
    write(&mut kiln, "Moss");
    kiln.key(Modifiers::NONE, Key::Escape);
    kiln.step();
    assert!(!kiln.shows("New project") && !at.path().join("games").exists());
}

#[test]
fn a_project_is_in_the_list_also_when_the_user_stays_to_save_something() {
    let at = tempfile::tempdir().unwrap();
    let own = at.path().join("kiln");
    Projects::change(&Folders::inside(&own).state, |list| list.home = Some(at.path().join("games"))).unwrap();
    let mut kiln = start(&own, SIZE);
    let fern = project(at.path(), "Fern");
    kiln.open_project(&fern);
    kiln.ask(Request::New("draw"));
    kiln.key(Modifiers::ALT, Key::Home);
    click(&mut kiln, "New project…");
    (0..5).for_each(|_| kiln.step());
    write(&mut kiln, "Moss");
    kiln.key(Modifiers::NONE, Key::Enter);
    common::wait(&mut kiln, "before it closes");
    kiln.key(Modifiers::NONE, Key::Escape);
    kiln.step();
    assert_eq!(kiln.project().project.folder, fern);
    assert!(place(&kiln, "Moss").is_positive());
    // The same name again says what to do.
    click(&mut kiln, "New project…");
    (0..5).for_each(|_| kiln.step());
    write(&mut kiln, "Moss");
    kiln.key(Modifiers::NONE, Key::Enter);
    common::wait(&mut kiln, "There is a project in this folder");
}

#[test]
fn a_module_without_a_project_offers_to_make_one_and_opens_in_it() {
    let at = tempfile::tempdir().unwrap();
    let own = at.path().join("kiln");
    Projects::change(&Folders::inside(&own).state, |list| list.home = Some(at.path().join("games"))).unwrap();
    let mut kiln = start(&own, SIZE);
    click(&mut kiln, "Draw");
    (0..5).for_each(|_| kiln.step());
    assert!(kiln.shows("What is new in Draw goes in a project: one folder for a game and all its files."));
    write(&mut kiln, "Moss");
    kiln.key(Modifiers::NONE, Key::Enter);
    kiln.until("the project", |kiln| kiln.open.is_some());
    assert_eq!(kiln.front(), "canvas, draw");
}
