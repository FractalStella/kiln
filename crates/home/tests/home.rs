//! Home in Kiln's window, used as a user does.
#[path = "../../window/tests/common/mod.rs"]
mod common;

use common::pretend::{self, DrawHome, Pretended};
use common::{Kiln, drawing, project};
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, Vec2, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use kiln_home::Home;
use kiln_home::arranged::Arranged;
use kiln_project::list::Projects;
use kiln_project::project::Project;
use kiln_settings::folders::Folders;
use kiln_window::Request;
use semver::Version;
use std::fs;
use std::path::Path;
use std::time::Duration;

const SIZE: Vec2 = vec2(1366.0, 768.0);
const CTRL: Modifiers = Modifiers::COMMAND.plus(Modifiers::CTRL);

/// Kiln 1.0.0 with the real Home.
fn start(folder: &Path, size: Vec2) -> Kiln {
    let folders = Folders::inside(folder);
    let mut kiln = common::start_with(folder, size, move |wallpapers| {
        let (mut home, trouble) = Home::open(folders.clone(), Version::new(1, 0, 0));
        assert!(trouble.is_none());
        let home: DrawHome = Box::new(move |ui, kinds, kiln| home.show(ui, kinds, |_| {}, kiln));
        Pretended { wallpapers, home: Some(home) }
    });
    kiln.step();
    kiln
}

/// Draws until these words are there: what the disk says comes from a thread.
fn wait(kiln: &mut Kiln, words: &str) {
    for _ in 0..500 {
        kiln.step();
        if kiln.shows_part(words) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("it never came: {words}");
}

/// The place of the tile, the row or the button with this name on Home, which is under the top bar.
fn place(kiln: &Kiln, name: &str) -> Rect {
    let all = kiln.harness.query_all_by_label(name).filter(|node| node.accesskit_node().role() != Role::Label);
    let mut all: Vec<_> = all.map(|node| node.rect()).filter(|rect| rect.top() > 40.0).collect();
    assert_eq!(all.len(), 1, "{name}: {all:?}");
    all.remove(0)
}

fn button(kiln: &mut Kiln, pos: Pos2, button: PointerButton, pressed: bool) {
    kiln.harness.event(Event::PointerMoved(pos));
    kiln.harness.event(Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE });
    kiln.step();
}

/// Clicks it with the right button and picks this from its menu.
fn pick(kiln: &mut Kiln, name: &str, item: &str) {
    let at = place(kiln, name).center();
    button(kiln, at, PointerButton::Secondary, true);
    button(kiln, at, PointerButton::Secondary, false);
    kiln.click_button(item);
    kiln.step();
}

fn arranged(folder: &Path) -> Arranged {
    (*Home::open(Folders::inside(folder), Version::new(1, 0, 0)).0.arranged()).clone()
}

#[test]
fn a_module_opens_with_a_click_and_a_pinned_one_with_its_number() {
    let at = tempfile::tempdir().unwrap();
    let mut kiln = start(at.path(), SIZE);
    assert!(kiln.shows("Modules") && !kiln.shows("Pinned"));
    pick(&mut kiln, "Photo", "Pin");
    pick(&mut kiln, "Team", "Pin");
    assert!(kiln.shows("Pinned") && kiln.shows("More modules"));
    assert!(place(&kiln, "Photo").top() < place(&kiln, "Draw").top());
    assert_eq!(arranged(at.path()).pins.unwrap(), ["photo", "team"]);
    kiln.key(CTRL, Key::Num2);
    assert_eq!(kiln.window().open.shown().unwrap().kind.id, "team");
    kiln.key(Modifiers::ALT, Key::Home);
    let draw = place(&kiln, "Draw").center();
    button(&mut kiln, draw, PointerButton::Primary, true);
    button(&mut kiln, draw, PointerButton::Primary, false);
    assert_eq!(kiln.window().open.shown().unwrap().kind.id, "draw");
}

#[test]
fn a_module_is_dragged_to_its_place() {
    let at = tempfile::tempdir().unwrap();
    let mut kiln = start(at.path(), SIZE);
    pick(&mut kiln, "Photo", "Pin");
    for (module, to, pins) in [("Draw", "Photo", &["draw", "photo"][..]), ("Photo", "Draw", &["photo", "draw"])] {
        let (from, to) = (place(&kiln, module).center(), place(&kiln, to).center());
        button(&mut kiln, from, PointerButton::Primary, true);
        kiln.harness.event(Event::PointerMoved(to));
        kiln.step();
        button(&mut kiln, to, PointerButton::Primary, false);
        assert_eq!(arranged(at.path()).pins.unwrap(), pins);
    }
    // Let go somewhere else it stays where it was.
    let (from, to) = (place(&kiln, "Photo").center(), place(&kiln, "Photo").center() + vec2(0.0, 400.0));
    button(&mut kiln, from, PointerButton::Primary, true);
    kiln.harness.event(Event::PointerMoved(to));
    kiln.step();
    button(&mut kiln, to, PointerButton::Primary, false);
    assert_eq!(arranged(at.path()).pins.unwrap(), ["photo", "draw"]);
    assert!(kiln.window().open.all().is_empty(), "a drag opens nothing");
}

#[test]
fn a_hidden_module_is_found_by_the_search_and_comes_back_with_a_click() {
    let at = tempfile::tempdir().unwrap();
    let mut kiln = start(at.path(), SIZE);
    pick(&mut kiln, "Board", "Hide from Home");
    assert_eq!(arranged(at.path()).hidden, ["board"]);
    // Letters on Home begin a search.
    kiln.harness.event(Event::Text("boa".into()));
    kiln.step();
    kiln.key(Modifiers::NONE, Key::Enter);
    assert_eq!(kiln.window().open.shown().unwrap().kind.id, "board");
    kiln.key(Modifiers::ALT, Key::Home);
    kiln.click("Hidden modules (1)");
    kiln.step();
    let board = place(&kiln, "Board").center();
    button(&mut kiln, board, PointerButton::Primary, true);
    button(&mut kiln, board, PointerButton::Primary, false);
    assert!(arranged(at.path()).hidden.is_empty() && !kiln.shows_part("Hidden modules"));
}

#[test]
fn signs_and_keys_on_home_begin_no_search() {
    let at = tempfile::tempdir().unwrap();
    let mut kiln = start(at.path(), SIZE);
    for text in ["?", " "] {
        kiln.harness.event(Event::Text(text.into()));
        kiln.step();
        assert!(!kiln.shows("Find a file, tool or command"), "{text:?}");
    }
    let ctx = kiln.harness.ctx.clone();
    kiln.window().do_it(Request::Show("draw"), &ctx);
    kiln.step();
    kiln.harness.event(Event::Text("boa".into()));
    kiln.step();
    assert!(!kiln.shows("Find a file, tool or command"), "a module has its letters");
}

#[test]
fn a_project_opens_with_its_files_and_goes_off_the_list() {
    let at = tempfile::tempdir().unwrap();
    let own = at.path().join("kiln");
    let [moss, fern] = ["Moss", "Fern"].map(|name| project(at.path(), name));
    drawing(&moss.join("hero.kdraw"), 1);
    Projects::change(&Folders::inside(&own).state, |list| {
        list.add(&Project::open(&moss).unwrap());
        list.add(&Project::open(&fern).unwrap());
        list.find(&moss).unwrap().notes = "A quiet forest\nand more".into();
    })
    .unwrap();
    let mut kiln = start(&own, SIZE);
    wait(&mut kiln, "Moss");
    assert!(!kiln.shows("Recent files"));
    let row = place(&kiln, "Moss").center();
    button(&mut kiln, row, PointerButton::Primary, true);
    button(&mut kiln, row, PointerButton::Primary, false);
    wait(&mut kiln, "Recent files");
    assert_eq!(kiln.window().project().unwrap().folder, moss);
    assert!(kiln.shows("A quiet forest"));
    // What is open cannot go off the list.
    pick(&mut kiln, "Moss", "Take off the list");
    kiln.key(Modifiers::NONE, Key::Escape);
    pick(&mut kiln, "Fern", "Take off the list");
    assert!(kiln.said().contains("Fern is off the list") && fern.is_dir());
    let names: Vec<_> = Projects::load(&Folders::inside(&own).state).unwrap().value.known.into_iter().map(|one| one.name).collect();
    assert_eq!(names, ["Moss"]);
    let file = place(&kiln, "hero").center();
    button(&mut kiln, file, PointerButton::Primary, true);
    button(&mut kiln, file, PointerButton::Primary, false);
    kiln.until("the file", |kiln| kiln.open.shown().is_some_and(|opened| opened.name() == "hero.kdraw"));
}

#[test]
fn a_folder_becomes_a_project_and_one_inside_a_project_opens_that() {
    let at = tempfile::tempdir().unwrap();
    let folder = at.path().join("My game");
    fs::create_dir_all(folder.join("art")).unwrap();
    let mut kiln = start(&at.path().join("kiln"), SIZE);
    for chosen in [folder.clone(), folder.join("art")] {
        let ctx = kiln.harness.ctx.clone();
        kiln.window().do_it(Request::Project(None), &ctx);
        kiln.files.lock().unwrap().push(chosen);
        kiln.click("Open a folder…");
        kiln.until("the project", |kiln| kiln.project().is_some());
        assert_eq!(kiln.window().project().unwrap().about.name, "My game");
    }
    assert!(!folder.join("art/project.kproject").exists());
}

#[test]
fn a_project_of_another_kiln_says_its_version() {
    let at = tempfile::tempdir().unwrap();
    let own = at.path().join("kiln");
    for (name, version) in [("Old", 0), ("Same", 1), ("New", 2)] {
        let mut made = Project::create(&at.path().join(name), name).unwrap();
        made.saved_with(&Version::new(version, 0, 0)).unwrap();
        Projects::change(&Folders::inside(&own).state, |list| list.add(&made)).unwrap();
    }
    let mut kiln = start(&own, SIZE);
    wait(&mut kiln, "0.0.0");
    assert!(kiln.shows("2.0.0") && !kiln.shows("1.0.0"));
}

#[test]
fn everything_is_in_sight_in_a_small_window() {
    let at = tempfile::tempdir().unwrap();
    for size in [SIZE, vec2(1024.0, 700.0), vec2(600.0, 900.0)] {
        let kiln = start(&at.path().join("kiln"), size);
        let window = Rect::from_min_size(Pos2::ZERO, size);
        for name in ["Draw", "Photo", "Board", "Team", "Open a folder…", "No project"] {
            assert!(window.contains_rect(place(&kiln, name)), "{name} at {size}");
        }
    }
    // The projects are beside the modules, or below them where that is too narrow.
    let beside = start(&at.path().join("kiln"), SIZE);
    assert!(place(&beside, "No project").right() < place(&beside, "Draw").left());
    let below = start(&at.path().join("kiln"), vec2(600.0, 900.0));
    assert!(place(&below, "No project").top() > place(&below, "Team").bottom());
}

#[test]
fn a_choice_that_cannot_be_saved_does_not_change() {
    let at = tempfile::tempdir().unwrap();
    let mut kiln = start(at.path(), SIZE);
    // A folder in the place of the file.
    fs::create_dir_all(at.path().join("settings/home.json/full")).unwrap();
    pick(&mut kiln, "Photo", "Pin");
    assert!(kiln.said().contains("could not be saved") && !kiln.shows("Pinned"));
}

#[test]
fn a_damaged_file_is_kept_and_said() {
    let at = tempfile::tempdir().unwrap();
    fs::create_dir_all(at.path().join("settings")).unwrap();
    fs::write(at.path().join("settings/home.json"), "{ broken").unwrap();
    let (home, trouble) = Home::open(Folders::inside(at.path()), Version::new(1, 0, 0));
    assert_eq!(*home.arranged(), Arranged::default());
    assert_eq!(fs::read_to_string(trouble.unwrap().1).unwrap(), "{ broken");
    _ = pretend::BOARD.id;
}
