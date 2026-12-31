//! The window that sets up a project.
mod common;

use common::window::Kiln;
use common::{SIZE, click, pick, place, start, wait};
use egui::{Event, Key, Modifiers, PointerButton};
use kiln_game::game::Game;
use kiln_game::send::{GameFile, LIST};
use kiln_project::list::{COLOURS, Known, Projects};
use kiln_project::project::{About, Project};
use kiln_settings::folders::Folders;
use kiln_window::Request;
use std::fs;
use std::path::{Path, PathBuf};

/// The settings of the project Moss, opened from Home.
fn asked(at: &Path) -> (Kiln, PathBuf) {
    let (own, folder) = (at.join("kiln"), at.join("Moss"));
    let project = Project::create(&folder, "Moss").unwrap();
    fs::write(folder.join("game.kgame"), "config_version=5\n").unwrap();
    Projects::change(&Folders::inside(&own).state, |list| list.add(&project)).unwrap();
    let mut kiln = start(&own, SIZE);
    wait(&mut kiln, "Moss");
    pick(&mut kiln, "Moss", "Project settings…");
    steps(&mut kiln);
    (kiln, folder)
}

fn steps(kiln: &mut Kiln) {
    (0..6).for_each(|_| kiln.step());
}

fn write(kiln: &mut Kiln, words: &str) {
    kiln.harness.event(Event::Text(words.into()));
    steps(kiln);
}

/// Empties the field that has the keyboard.
fn empty(kiln: &mut Kiln) {
    kiln.key(Modifiers::COMMAND, Key::A);
    kiln.key(Modifiers::NONE, Key::Backspace);
    steps(kiln);
}

fn about(folder: &Path) -> About {
    Project::open(folder).unwrap().about
}

fn known(at: &Path) -> Known {
    Projects::load(&Folders::inside(&at.join("kiln")).state).unwrap().value.known.remove(0)
}

#[test]
fn each_change_is_saved_at_once_where_it_belongs() {
    let at = tempfile::tempdir().unwrap();
    let (mut kiln, folder) = asked(at.path());
    // The name has the keyboard from the start.
    kiln.key(Modifiers::NONE, Key::End);
    (0..4).for_each(|_| kiln.key(Modifiers::NONE, Key::Backspace));
    steps(&mut kiln);
    assert_eq!(about(&folder).name, "Moss", "a project always has a name");
    write(&mut kiln, " Fern ");
    assert_eq!((&*about(&folder).name, &*known(at.path()).name), ("Fern", "Fern"));
    click(&mut kiln, "Jam link");
    write(&mut kiln, "itch.io/jam/moss");
    assert_eq!(about(&folder).jam, "itch.io/jam/moss");
    click(&mut kiln, "Notes");
    write(&mut kiln, "Ask about the music");
    click(&mut kiln, "Pinned");
    steps(&mut kiln);
    let now = known(at.path());
    assert_eq!((&*now.notes, now.pinned, now.colour), ("Ask about the music", true, COLOURS[0]));
    let shared = fs::read_to_string(folder.join("project.kproject")).unwrap();
    assert!(!shared.contains("music"), "teammates do not get the notes");
    click(&mut kiln, "Done");
    steps(&mut kiln);
    assert!(!kiln.shows("Project settings"));
    assert!(place(&kiln, "Fern").is_positive(), "the list has the new name");
}

#[test]
fn only_what_the_user_changed_is_written() {
    let at = tempfile::tempdir().unwrap();
    let (mut kiln, folder) = asked(at.path());
    // A pull brings the change of a teammate.
    Project::open(&folder).unwrap().change(|about| about.jam = "theirs".into()).unwrap();
    write(&mut kiln, " two");
    let now = about(&folder);
    assert_eq!((now.name.contains("two"), &*now.jam), (true, "theirs"));
    // The same for each folder and each kind of their own.
    let theirs = |about: &mut About| {
        about.folders.insert("music".into(), "songs".into());
        about.own_kinds.push(("Maps".into(), "maps".into()));
    };
    Project::open(&folder).unwrap().change(theirs).unwrap();
    click(&mut kiln, "Folders: where each kind of file is saved");
    steps(&mut kiln);
    click(&mut kiln, "Sprites");
    write(&mut kiln, "art");
    scroll_down(&mut kiln);
    click(&mut kiln, "Add a kind");
    scroll_down(&mut kiln);
    click(&mut kiln, "Name of the kind");
    write(&mut kiln, "Cards");
    let now = about(&folder);
    assert_eq!((&*now.folders["sprites"], &*now.folders["music"]), ("art", "songs"));
    assert_eq!(now.own_kinds, [("Maps".to_string(), "maps".to_string()), ("Cards".to_string(), String::new())]);
}

#[test]
fn a_project_without_a_game_has_nothing_to_update() {
    let at = tempfile::tempdir().unwrap();
    let (mut kiln, folder) = asked(at.path());
    click(&mut kiln, "Done");
    fs::remove_file(folder.join("game.kgame")).unwrap();
    pick(&mut kiln, "Moss", "Project settings…");
    steps(&mut kiln);
    click(&mut kiln, "Update on save");
    steps(&mut kiln);
    assert!(about(&folder).update_game_on_save, "it is off");
}

#[test]
fn game_files_in_git_need_the_game_to_be_updated() {
    let at = tempfile::tempdir().unwrap();
    let (mut kiln, folder) = asked(at.path());
    click(&mut kiln, "Update on save");
    steps(&mut kiln);
    assert!(!about(&folder).update_game_on_save);
    click(&mut kiln, "Yes");
    steps(&mut kiln);
    assert!(!about(&folder).game_files_in_git, "it is off");
    click(&mut kiln, "Update on save");
    steps(&mut kiln);
    click(&mut kiln, "Yes");
    steps(&mut kiln);
    let now = about(&folder);
    assert!(now.update_game_on_save && now.game_files_in_git);
}

#[test]
fn git_is_told_at_once_which_files_to_leave_out() {
    let at = tempfile::tempdir().unwrap();
    let (mut kiln, folder) = asked(at.path());
    kiln_git::folder::track(&folder).unwrap();
    fs::write(folder.join("hero.kpaint"), "drawing").unwrap();
    let project = Project::open(&folder).unwrap();
    let file = GameFile { kind: "sprites".into(), name: "hero.png".into(), bytes: b"picture".to_vec() };
    Game::of(&project).unwrap().send(&folder.join("hero.kpaint"), &[file]).unwrap();
    let leaves_out = || fs::read_to_string(folder.join(".gitignore")).unwrap().contains("hero.png");
    assert!(leaves_out() && folder.join(LIST).is_file());
    click(&mut kiln, "Yes");
    kiln.until("git to keep the picture", |_| !leaves_out());
    click(&mut kiln, "No, made on each computer");
    kiln.until("git to leave out the picture", |_| leaves_out());
}

#[test]
fn a_kind_of_file_gets_another_folder_and_the_user_adds_kinds() {
    let at = tempfile::tempdir().unwrap();
    let (mut kiln, folder) = asked(at.path());
    click(&mut kiln, "Folders: where each kind of file is saved");
    steps(&mut kiln);
    click(&mut kiln, "Sprites");
    write(&mut kiln, "/art/sprites/");
    assert_eq!(about(&folder).folders["sprites"], "art/sprites");
    empty(&mut kiln);
    assert!(about(&folder).folders.is_empty(), "empty is the usual folder");
    write(&mut kiln, "../out");
    kiln.harness.event(Event::PointerMoved(place(&kiln, "Sprites").center()));
    wait(&mut kiln, "This has to be a folder inside the project");
    scroll_down(&mut kiln);
    click(&mut kiln, "Use the usual folders again");
    steps(&mut kiln);
    assert!(about(&folder).folders.is_empty());
    click(&mut kiln, "Add a kind");
    scroll_down(&mut kiln);
    click(&mut kiln, "Name of the kind");
    write(&mut kiln, "Maps");
    click(&mut kiln, "Folder of the kind");
    write(&mut kiln, "assets/maps");
    assert_eq!(about(&folder).own_kinds, [("Maps".to_string(), "assets/maps".to_string())]);
    click(&mut kiln, "Remove this kind");
    steps(&mut kiln);
    assert!(about(&folder).own_kinds.is_empty());
}

/// Scrolls the window to its end.
fn scroll_down(kiln: &mut Kiln) {
    let at = kiln.harness.ctx.content_rect().center();
    kiln.harness.event(Event::PointerMoved(at));
    for _ in 0..30 {
        let delta = egui::vec2(0.0, -200.0);
        kiln.harness.event(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Modifiers::NONE,
        });
        kiln.step();
    }
}

#[test]
fn taking_it_off_the_list_asks_first() {
    let at = tempfile::tempdir().unwrap();
    let (mut kiln, folder) = asked(at.path());
    click(&mut kiln, "Take off the list…");
    steps(&mut kiln);
    assert!(kiln.shows("Take Moss off the list?") && !kiln.shows("Project settings"));
    kiln.key(Modifiers::NONE, Key::Escape);
    steps(&mut kiln);
    assert!(kiln.shows("Project settings"), "back to the settings");
    click(&mut kiln, "Take off the list…");
    steps(&mut kiln);
    click(&mut kiln, "Take off the list");
    steps(&mut kiln);
    assert!(!kiln.shows("Project settings"));
    assert!(Projects::load(&Folders::inside(&at.path().join("kiln")).state).unwrap().value.known.is_empty());
    assert!(folder.join("project.kproject").is_file());
}

#[test]
fn the_menu_of_the_list_asks_only_when_notes_would_be_lost() {
    let at = tempfile::tempdir().unwrap();
    let (mut kiln, _) = asked(at.path());
    click(&mut kiln, "Notes");
    write(&mut kiln, "Mine");
    click(&mut kiln, "Done");
    steps(&mut kiln);
    pick(&mut kiln, "Moss", "Take off the list");
    steps(&mut kiln);
    assert!(kiln.shows("Take Moss off the list?"));
    // Its red button is not pressed by Enter.
    kiln.key(Modifiers::NONE, Key::Enter);
    steps(&mut kiln);
    assert_eq!(known(at.path()).notes, "Mine");
}

#[test]
fn a_project_that_is_not_there_keeps_its_notes_and_colour() {
    let at = tempfile::tempdir().unwrap();
    let (mut kiln, folder) = asked(at.path());
    click(&mut kiln, "Done");
    fs::rename(&folder, at.path().join("away")).unwrap();
    // Home looks again when something in the list changes.
    pick(&mut kiln, "Moss", "Pin to the top");
    std::thread::sleep(std::time::Duration::from_millis(100));
    steps(&mut kiln);
    pick(&mut kiln, "Moss", "Project settings…");
    steps(&mut kiln);
    click(&mut kiln, "Name");
    write(&mut kiln, "Fern");
    click(&mut kiln, "Notes");
    write(&mut kiln, "On the other disk");
    let now = known(at.path());
    assert_eq!((&*now.name, &*now.notes, now.pinned), ("Moss", "On the other disk", true));
    assert!(!folder.exists(), "nothing is made there");
}

#[test]
fn a_change_that_cannot_be_saved_says_why_and_is_tried_again() {
    let at = tempfile::tempdir().unwrap();
    let (mut kiln, folder) = asked(at.path());
    let file = folder.join("project.kproject");
    let good = fs::read(&file).unwrap();
    fs::write(&file, "<<<<<<< ours").unwrap();
    write(&mut kiln, " two");
    assert!(kiln.shows_part("This change could not be saved"));
    assert_eq!(fs::read(&file).unwrap(), b"<<<<<<< ours", "the marks of a merge stay");
    fs::write(&file, good).unwrap();
    click(&mut kiln, "Done");
    steps(&mut kiln);
    assert!(about(&folder).name.contains("two") && !kiln.shows("Project settings"));
}

#[test]
fn the_open_project_is_set_up_from_the_top_bar_and_closes_when_it_leaves_the_list() {
    let at = tempfile::tempdir().unwrap();
    let (mut kiln, folder) = asked(at.path());
    click(&mut kiln, "Done");
    steps(&mut kiln);
    click(&mut kiln, "Moss");
    kiln.until("the project", |kiln| kiln.project().is_some());
    steps(&mut kiln);
    from_the_top_bar(&mut kiln, "Moss");
    write(&mut kiln, " two");
    let name = about(&folder).name;
    assert!(name.contains("two"));
    assert_eq!(kiln.window().project().unwrap().about.name, name, "Kiln uses it at once");
    click(&mut kiln, "Take off the list…");
    steps(&mut kiln);
    assert!(kiln.shows_part("The project closes."));
    click(&mut kiln, "Take off the list");
    kiln.until("the project to close", |kiln| kiln.project().is_none());
}

#[test]
fn a_project_stays_in_the_list_when_the_user_stays_in_it() {
    let at = tempfile::tempdir().unwrap();
    let (mut kiln, _) = asked(at.path());
    click(&mut kiln, "Done");
    steps(&mut kiln);
    click(&mut kiln, "Moss");
    kiln.until("the project", |kiln| kiln.project().is_some());
    let ctx = kiln.harness.ctx.clone();
    kiln.window().do_it(Request::Show("draw"), &ctx);
    kiln.step();
    kiln.click("Add one");
    from_the_top_bar(&mut kiln, "Moss");
    click(&mut kiln, "Take off the list…");
    steps(&mut kiln);
    click(&mut kiln, "Take off the list");
    wait(&mut kiln, "before the project closes");
    kiln.key(Modifiers::NONE, Key::Escape);
    steps(&mut kiln);
    assert!(kiln.window().project().is_some() && known(at.path()).name == "Moss");
    // Closing it later is something else.
    from_the_top_bar(&mut kiln, "Moss");
    click(&mut kiln, "Take off the list…");
    steps(&mut kiln);
    click(&mut kiln, "Take off the list");
    wait(&mut kiln, "before the project closes");
    click(&mut kiln, "Don't save");
    kiln.until("the project to close", |kiln| kiln.project().is_none());
    steps(&mut kiln);
    assert!(Projects::load(&Folders::inside(&at.path().join("kiln")).state).unwrap().value.known.is_empty());
}

/// Opens the menu of the project at the top and picks its settings.
fn from_the_top_bar(kiln: &mut Kiln, name: &str) {
    use egui_kittest::kittest::Queryable;
    let all: Vec<_> = kiln.harness.query_all_by_label(name).map(|node| node.rect()).collect();
    let at = all.iter().rfind(|rect| rect.top() < 40.0).expect("it is in the top bar").center();
    common::button(kiln, at, PointerButton::Primary, true);
    common::button(kiln, at, PointerButton::Primary, false);
    steps(kiln);
    kiln.click_button("Project settings…");
    steps(kiln);
}
