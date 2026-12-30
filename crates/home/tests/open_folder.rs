//! Opening a folder that has a game made in Godot.
mod common;

use common::window::Kiln;
use common::{SIZE, click, start, wait};
use egui::{Event, Key, Modifiers, PointerButton};
use kiln_window::Request;
use std::fs;
use std::path::Path;
use std::time::Duration;

/// A game made in Godot.
fn godot_game(folder: &Path) {
    fs::create_dir_all(folder).unwrap();
    fs::write(folder.join("project.godot"), "; Engine configuration file.\n\nconfig_version=5\n\n[application]\n\nconfig/name=\"Moss\"\n")
        .unwrap();
}

/// Home after this folder was chosen.
fn chosen(at: &Path, folder: &Path) -> Kiln {
    let mut kiln = start(&at.join("kiln"), SIZE);
    kiln.files.lock().unwrap().push(folder.into());
    click(&mut kiln, "Open a folder…");
    kiln
}

/// Draws until Kiln said this.
fn said(kiln: &mut Kiln, words: &str) {
    for _ in 0..2000 {
        kiln.step();
        if kiln.said().contains(words) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("never said: {words}");
}

#[test]
fn a_godot_game_becomes_a_game_of_kiln_when_the_user_wants_it() {
    let at = tempfile::tempdir().unwrap();
    let folder = at.path().join("game");
    godot_game(&folder);
    let mut kiln = chosen(at.path(), &folder);
    wait(&mut kiln, "Make Moss a Kiln game?");
    assert!(folder.join("project.godot").is_file() && !folder.join("project.kproject").exists(), "nothing before the answer");
    assert!(!kiln.shows_part("git history"));
    click(&mut kiln, "Make it a Kiln game");
    kiln.until("the project", |kiln| kiln.project().is_some());
    let project = kiln.window().project().unwrap().clone();
    assert_eq!((&*project.about.name, &project.folder), ("Moss", &folder));
    assert!(folder.join("game.kgame").is_file() && !folder.join("project.godot").exists());
}

#[test]
fn it_can_stay_a_godot_game_and_is_asked_about_again() {
    let at = tempfile::tempdir().unwrap();
    let folder = at.path().join("game");
    godot_game(&folder);
    let mut kiln = chosen(at.path(), &folder);
    wait(&mut kiln, "Make Moss a Kiln game?");
    click(&mut kiln, "Open as it is");
    kiln.until("the project", |kiln| kiln.project().is_some());
    assert!(folder.join("project.godot").is_file() && !folder.join("game.kgame").exists());
    // From a folder inside it, too: the question is about the project.
    fs::create_dir(folder.join("art")).unwrap();
    kiln.files.lock().unwrap().push(folder.join("art"));
    click(&mut kiln, "Open a folder…");
    wait(&mut kiln, "Make Moss a Kiln game?");
    click(&mut kiln, "Make it a Kiln game");
    for _ in 0..400 {
        kiln.step();
        std::thread::sleep(Duration::from_millis(5));
        if folder.join("game.kgame").is_file() {
            return;
        }
    }
    panic!("it never became one");
}

#[test]
fn cancel_changes_nothing() {
    let at = tempfile::tempdir().unwrap();
    let folder = at.path().join("game");
    godot_game(&folder);
    let mut kiln = chosen(at.path(), &folder);
    wait(&mut kiln, "Make Moss a Kiln game?");
    kiln.key(Modifiers::NONE, Key::Escape);
    (0..5).for_each(|_| kiln.step());
    assert!(!kiln.shows_part("a Kiln game?") && kiln.window().project().is_none());
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
}

#[test]
fn a_history_inside_is_asked_about() {
    for (answer, is_kept) in [("Keep history", true), ("Start fresh history", false)] {
        let at = tempfile::tempdir().unwrap();
        let folder = at.path().join("all");
        let game = folder.join("game");
        godot_game(&game);
        fs::create_dir(game.join(".git")).unwrap();
        fs::write(game.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        let mut kiln = chosen(at.path(), &folder);
        wait(&mut kiln, "The folder game has a game made in Godot.");
        assert!(kiln.shows_part("With a git history of its own: game."));
        click(&mut kiln, answer);
        click(&mut kiln, "Make it a Kiln game");
        kiln.until("the project", |kiln| kiln.project().is_some());
        assert_eq!(kiln.window().project().unwrap().folder, folder, "the folder that was chosen is the project");
        assert!(game.join("game.kgame").is_file());
        assert_eq!((game.join(".git").exists(), game.join(".git-before-kiln").exists()), (is_kept, !is_kept));
        let left_out = fs::read_to_string(folder.join(".gitignore")).unwrap_or_default();
        assert_eq!(left_out.contains("/game/"), is_kept);
    }
}

#[test]
fn a_game_of_kiln_is_not_asked_about() {
    let at = tempfile::tempdir().unwrap();
    let folder = at.path().join("game");
    godot_game(&folder);
    fs::rename(folder.join("project.godot"), folder.join("game.kgame")).unwrap();
    // Godot made its own file again.
    fs::write(folder.join("project.godot"), "config_version=5\n").unwrap();
    let mut kiln = chosen(at.path(), &folder);
    kiln.until("the project", |kiln| kiln.project().is_some());
    assert_eq!(kiln.window().project().unwrap().about.name, "Moss");
}

#[test]
fn a_history_in_a_game_of_kiln_is_asked_about_once() {
    let at = tempfile::tempdir().unwrap();
    let folder = at.path().join("all");
    let game = folder.join("game");
    fs::create_dir_all(game.join(".git")).unwrap();
    fs::write(game.join("game.kgame"), "").unwrap();
    // A demo beside it is not the game of the project.
    godot_game(&folder.join("demo"));
    let mut kiln = chosen(at.path(), &folder);
    wait(&mut kiln, "Keep the old git history?");
    click(&mut kiln, "Open the project");
    kiln.until("the project", |kiln| kiln.project().is_some());
    assert!(fs::read_to_string(folder.join(".gitignore")).unwrap().contains("/game/"));
    assert!(folder.join("demo/project.godot").is_file());
    let ctx = kiln.harness.ctx.clone();
    kiln.window().do_it(Request::Project(None), &ctx);
    kiln.files.lock().unwrap().push(folder);
    click(&mut kiln, "Open a folder…");
    kiln.until("the project", |kiln| kiln.project().is_some());
}

#[test]
fn a_folder_with_several_godot_games_is_refused() {
    let at = tempfile::tempdir().unwrap();
    let folder = at.path().join("all");
    ["one", "two"].iter().for_each(|name| godot_game(&folder.join(name)));
    let mut kiln = chosen(at.path(), &folder);
    said(&mut kiln, "has 2 games made in Godot");
    assert!(kiln.window().project().is_none() && !folder.join("project.kproject").exists());
}

#[test]
fn the_question_waits_for_another_one() {
    let at = tempfile::tempdir().unwrap();
    let folder = at.path().join("game");
    godot_game(&folder);
    let mut kiln = start(&at.path().join("kiln"), SIZE);
    let ctx = kiln.harness.ctx.clone();
    kiln.window().do_it(Request::Show("draw"), &ctx);
    kiln.step();
    kiln.click("Add one");
    kiln.key(Modifiers::ALT, Key::Home);
    kiln.files.lock().unwrap().push(folder);
    // The button is let go in the frame in which the window is to close.
    let pos = common::place(&kiln, "Open a folder…").center();
    common::button(&mut kiln, pos, PointerButton::Primary, true);
    kiln.harness.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    kiln.ask_to_close();
    wait(&mut kiln, "before Kiln closes");
    for _ in 0..40 {
        kiln.step();
        std::thread::sleep(Duration::from_millis(5));
        assert!(!kiln.shows_part("a Kiln game?"));
    }
    kiln.key(Modifiers::NONE, Key::Escape);
    wait(&mut kiln, "Make Moss a Kiln game?");
}

#[test]
fn a_question_in_a_module_and_a_damaged_project_leaves_its_game_alone() {
    for answer in ["Open as it is", "Make it a Kiln game"] {
        let at = tempfile::tempdir().unwrap();
        let folder = at.path().join("game");
        godot_game(&folder);
        let mut kiln = chosen(at.path(), &folder);
        let ctx = kiln.harness.ctx.clone();
        kiln.window().do_it(Request::Show("team"), &ctx);
        wait(&mut kiln, "Make Moss a Kiln game?");
        fs::write(folder.join("project.kproject"), "{ broken").unwrap();
        click(&mut kiln, answer);
        said(&mut kiln, "could not be opened as a project");
        assert!(kiln.window().project().is_none() && folder.join("project.godot").is_file());
    }
}
