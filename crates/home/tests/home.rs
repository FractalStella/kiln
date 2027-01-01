//! Home in Kiln's window, used as a user does.
mod common;

use common::window::{art, drawing, project};
use common::{SIZE, button, pick, place, start, wait};
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, vec2};
use egui_kittest::kittest::Queryable;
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

const CTRL: Modifiers = Modifiers::COMMAND.plus(Modifiers::CTRL);

fn arranged(folder: &Path) -> Arranged {
    (*Home::open(Folders::inside(folder), Version::new(1, 0, 0)).0.arranged()).clone()
}

#[test]
fn a_module_opens_with_a_click_and_a_pinned_one_with_its_number() {
    let at = tempfile::tempdir().unwrap();
    let moss = project(at.path(), "Moss");
    let mut kiln = start(at.path(), SIZE);
    kiln.open_project(&moss);
    kiln.key(Modifiers::ALT, Key::Home);
    assert!(kiln.shows("Modules") && !kiln.shows("Pinned"));
    pick(&mut kiln, "Photo", "Pin");
    pick(&mut kiln, "Shapes", "Pin");
    assert!(kiln.shows("Pinned") && kiln.shows("More modules"));
    assert!(place(&kiln, "Photo").top() < place(&kiln, "Draw").top());
    assert_eq!(arranged(at.path()).pins.unwrap(), ["photo", "shapes"]);
    kiln.key(CTRL, Key::Num2);
    assert_eq!(kiln.front(), "canvas, shapes");
    kiln.key(Modifiers::ALT, Key::Home);
    let draw = place(&kiln, "Draw").center();
    button(&mut kiln, draw, PointerButton::Primary, true);
    button(&mut kiln, draw, PointerButton::Primary, false);
    assert_eq!(kiln.front(), "canvas, draw");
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
    // Escape ends a drag.
    let (from, to) = (place(&kiln, "Board").center(), place(&kiln, "Photo").center());
    button(&mut kiln, from, PointerButton::Primary, true);
    kiln.harness.event(Event::PointerMoved(to));
    kiln.step();
    kiln.key(Modifiers::NONE, Key::Escape);
    button(&mut kiln, to, PointerButton::Primary, false);
    assert_eq!(arranged(at.path()).pins.unwrap(), ["photo", "draw"]);
    assert_eq!(kiln.front(), "Home", "a drag opens nothing");
    // The menu does the same as a drag.
    pick(&mut kiln, "Photo", "Move right");
    assert_eq!(arranged(at.path()).pins.unwrap(), ["draw", "photo"]);
    pick(&mut kiln, "Photo", "Move left");
    assert_eq!(arranged(at.path()).pins.unwrap(), ["photo", "draw"]);
}

#[test]
fn a_hidden_module_is_found_by_the_search_and_comes_back_with_a_click() {
    let at = tempfile::tempdir().unwrap();
    let moss = project(at.path(), "Moss");
    let mut kiln = start(at.path(), SIZE);
    kiln.open_project(&moss);
    kiln.key(Modifiers::ALT, Key::Home);
    pick(&mut kiln, "Shapes", "Hide from Home");
    assert_eq!(arranged(at.path()).hidden, ["shapes"]);
    // Letters on Home begin a search.
    kiln.harness.event(Event::Text("sha".into()));
    kiln.step();
    kiln.key(Modifiers::NONE, Key::Enter);
    assert_eq!(kiln.front(), "canvas, shapes");
    kiln.key(Modifiers::ALT, Key::Home);
    kiln.click("Hidden modules (1)");
    kiln.step();
    let shapes = place(&kiln, "Shapes").center();
    button(&mut kiln, shapes, PointerButton::Primary, true);
    button(&mut kiln, shapes, PointerButton::Primary, false);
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
    kiln.window().do_it(Request::Show("team"), &ctx);
    kiln.step();
    kiln.harness.event(Event::Text("sha".into()));
    kiln.step();
    assert!(!kiln.shows("Find a file, tool or command"), "only Home does that");
}

#[test]
fn a_project_opens_with_its_files_and_goes_off_the_list() {
    let at = tempfile::tempdir().unwrap();
    let own = at.path().join("kiln");
    let [moss, fern] = ["Moss", "Fern"].map(|name| project(at.path(), name));
    drawing(&art(&moss, "hero"), 1);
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
    kiln.until("the project", |kiln| kiln.open.is_some());
    assert_eq!(kiln.front(), "canvas", "a project opens on its big canvas");
    kiln.key(Modifiers::ALT, Key::Home);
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
    kiln.until("the file", |kiln| kiln.views[0].board.open().is_some());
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
        for name in ["Draw", "Photo", "Board", "Shapes", "Open a folder…", "No project"] {
            assert!(window.contains_rect(place(&kiln, name)), "{name} at {size}");
        }
    }
    // The projects are beside the modules, or below them where that is too narrow.
    let beside = start(&at.path().join("kiln"), SIZE);
    assert!(place(&beside, "No project").right() < place(&beside, "Draw").left());
    let below = start(&at.path().join("kiln"), vec2(600.0, 900.0));
    assert!(place(&below, "No project").top() > place(&below, "Shapes").bottom());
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
}

#[test]
fn a_folder_chosen_after_going_to_a_module_still_opens() {
    let at = tempfile::tempdir().unwrap();
    let folder = at.path().join("Late");
    fs::create_dir_all(&folder).unwrap();
    let mut kiln = start(&at.path().join("kiln"), SIZE);
    kiln.files.lock().unwrap().push(folder.clone());
    kiln.click("Open a folder…");
    let ctx = kiln.harness.ctx.clone();
    kiln.window().do_it(Request::Show("team"), &ctx);
    kiln.until("the project", |kiln| kiln.project().is_some());
    assert_eq!(kiln.window().project().unwrap().folder, folder);
}

#[test]
fn files_opened_last_are_there_without_a_project_and_in_the_menu() {
    let at = tempfile::tempdir().unwrap();
    let file = art(&project(at.path(), "Moss"), "hero");
    drawing(&file, 1);
    let mut kiln = start(&at.path().join("kiln"), SIZE);
    assert!(!kiln.shows("Recent files"));
    kiln.ask(Request::Open(file));
    kiln.until("the file", |kiln| kiln.views[0].board.open().is_some());
    kiln.ask(Request::Project(None));
    wait(&mut kiln, "Recent files");
    let (module, tile) = (place(&kiln, "Draw").center(), place(&kiln, "hero"));
    button(&mut kiln, module, PointerButton::Secondary, true);
    button(&mut kiln, module, PointerButton::Secondary, false);
    let in_menu = kiln.harness.query_all_by_role_and_label(Role::Button, "hero").map(|node| node.rect()).find(|rect| *rect != tile);
    let in_menu = in_menu.unwrap().center();
    button(&mut kiln, in_menu, PointerButton::Primary, true);
    button(&mut kiln, in_menu, PointerButton::Primary, false);
    kiln.until("the file", |kiln| kiln.views[0].board.open().is_some());
}

#[test]
fn files_made_by_others_are_counted_when_kiln_is_in_front_again() {
    let at = tempfile::tempdir().unwrap();
    let moss = project(at.path(), "Moss");
    let mut kiln = start(&at.path().join("kiln"), SIZE);
    let ctx = kiln.harness.ctx.clone();
    kiln.window().do_it(Request::Project(Some(moss.clone())), &ctx);
    kiln.until("the project", |kiln| kiln.open.is_some());
    kiln.key(Modifiers::ALT, Key::Home);
    // Time to count that there are none.
    for _ in 0..40 {
        kiln.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!kiln.shows("Recent files"));
    drawing(&art(&moss, "hero"), 1);
    for is_in_front in [false, true] {
        kiln.harness.input_mut().focused = is_in_front;
        kiln.step();
    }
    wait(&mut kiln, "hero");
}

#[test]
fn a_file_damaged_while_kiln_runs_is_kept_and_said() {
    let at = tempfile::tempdir().unwrap();
    let mut kiln = start(at.path(), SIZE);
    pick(&mut kiln, "Photo", "Pin");
    let ctx = kiln.harness.ctx.clone();
    kiln.window().do_it(Request::Show("team"), &ctx);
    kiln.step();
    fs::write(at.path().join("settings/home.json"), "{ broken by an import").unwrap();
    kiln.key(Modifiers::ALT, Key::Home);
    kiln.step();
    assert!(kiln.said().contains("The old file is kept") && !kiln.shows("Pinned"));
}

#[test]
fn a_list_of_projects_that_cannot_be_read_can_be_read_again() {
    let at = tempfile::tempdir().unwrap();
    let state = Folders::inside(at.path()).state;
    let moss = Project::create(&at.path().join("Moss"), "Moss").unwrap();
    Projects::change(&state, |list| list.add(&moss)).unwrap();
    let list = fs::read_dir(&state).unwrap().flatten().find(|file| file.file_name().to_string_lossy().contains("projects"));
    let (list, away) = (list.unwrap().path(), at.path().join("away"));
    fs::rename(&list, &away).unwrap();
    fs::create_dir(&list).unwrap();
    let mut kiln = start(at.path(), SIZE);
    assert!(kiln.shows("The list of projects could not be read"));
    fs::remove_dir(&list).unwrap();
    fs::rename(&away, &list).unwrap();
    kiln.click("Try again");
    wait(&mut kiln, "Moss");
}

#[test]
fn home_with_every_module_hidden_says_how_to_go_on() {
    let at = tempfile::tempdir().unwrap();
    let mut kiln = start(at.path(), SIZE);
    for name in ["Draw", "Photo", "Board", "Shapes"] {
        pick(&mut kiln, name, "Hide from Home");
    }
    assert!(kiln.shows_part("Every module is hidden") && !kiln.shows("Modules"));
}
