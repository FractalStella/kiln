//! Kiln's window, used as a user does.
mod common;

use common::*;
use egui::accesskit::Role;
use egui::{Key, Modifiers, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use kiln_look::sizes::TOP_BAR;
use kiln_settings::favourites::{Favourites, Group};
use kiln_settings::folders::Folders;
use kiln_window::{Level, Request};
use std::fs;

const ALT: Modifiers = Modifiers::ALT;
const CTRL_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::CTRL).plus(Modifiers::SHIFT);
const CTRL: Modifiers = Modifiers::COMMAND.plus(Modifiers::CTRL);

#[test]
fn a_new_drawing_is_saved_and_opened_again() {
    let at = tempfile::tempdir().unwrap();
    let file = at.path().join("hero.kdraw");
    let mut kiln = start(&at.path().join("kiln"), LARGE);
    kiln.go("Draw");
    assert_eq!(kiln.open(), ["New drawing"]);
    kiln.key(Modifiers::NONE, Key::A);
    assert_eq!(kiln.open(), ["New drawing*"]);
    kiln.files.lock().unwrap().push(file.clone());
    kiln.ctrl(Key::S);
    kiln.until("the file", |kiln| !kiln.open.all()[0].is_unsaved());
    assert_eq!((kiln.open(), strokes(&file)), (vec!["hero.kdraw".to_string()], 1));
    // From now on it does not ask.
    kiln.click("Add one");
    kiln.ctrl(Key::S);
    kiln.until("the file again", |kiln| !kiln.open.all()[0].is_unsaved());
    assert_eq!(strokes(&file), 2);
    kiln.ctrl(Key::Z);
    assert_eq!(kiln.open(), ["hero.kdraw*"]);
    kiln.ctrl(Key::Y);
    assert_eq!(kiln.open(), ["hero.kdraw"], "undone and done again is what was saved");
    // The next start brings it back.
    kiln.ask_to_close();
    drop(kiln);
    let mut kiln = start(&at.path().join("kiln"), LARGE);
    assert_eq!((kiln.open(), kiln.front()), (vec!["hero.kdraw".to_string()], "hero.kdraw".into()));
}

#[test]
fn a_file_opens_once_and_takes_the_place_of_an_empty_one() {
    let at = tempfile::tempdir().unwrap();
    let files = ["a.kdraw", "b.kdraw"].map(|name| at.path().join(name));
    files.iter().for_each(|file| drawing(file, 3));
    let mut kiln = start(&at.path().join("kiln"), LARGE);
    kiln.go("Draw");
    *kiln.files.lock().unwrap() = files.to_vec();
    kiln.ctrl(Key::O);
    kiln.until("the files", |kiln| kiln.open.all().len() == 2);
    assert_eq!((kiln.open(), kiln.front()), (vec!["a.kdraw".to_string(), "b.kdraw".into()], "b.kdraw".into()));
    kiln.files.lock().unwrap().push(at.path().join(".").join("a.kdraw"));
    kiln.ctrl(Key::O);
    kiln.until("the first", |kiln| kiln.open.shown().unwrap().name() == "a.kdraw");
    assert_eq!(kiln.open().len(), 2);
    kiln.ctrl(Key::N);
    kiln.ctrl(Key::N);
    assert_eq!(kiln.open(), ["a.kdraw", "b.kdraw", "New drawing"], "an empty one is not made twice");
}

#[test]
fn a_file_that_cannot_be_opened_says_why_and_leaves_no_tab() {
    let at = tempfile::tempdir().unwrap();
    let (broken, strange) = (at.path().join("a.kdraw"), at.path().join("a.xyz"));
    fs::write(&broken, "nothing of Kiln").unwrap();
    fs::write(&strange, "?").unwrap();
    let mut kiln = start(&at.path().join("kiln"), LARGE);
    let ctx = kiln.harness.ctx.clone();
    kiln.window().open_file(&broken, &ctx);
    assert_eq!((kiln.said(), kiln.open().len()), ("a.kdraw could not be opened".into(), 0));
    assert!(kiln.window().messages.list()[0].details.is_some());
    kiln.window().open_file(&strange, &ctx);
    assert_eq!(kiln.said(), "No module opens a.xyz");
}

#[test]
fn a_file_that_two_modules_open_asks_which() {
    let at = tempfile::tempdir().unwrap();
    let file = at.path().join("a.png");
    drawing(&file, 1);
    let mut kiln = start(&at.path().join("kiln"), LARGE);
    let ctx = kiln.harness.ctx.clone();
    kiln.window().open_file(&file, &ctx);
    kiln.step();
    kiln.click_button("Photo");
    assert_eq!(kiln.window().open.shown().unwrap().kind.id, "photo");
    kiln.ctrl(Key::W);
    kiln.go("Draw");
    kiln.window().open_file(&file, &ctx);
    kiln.step();
    assert_eq!(kiln.window().open.shown().unwrap().kind.id, "draw", "the one that shows has it");
}

/// Kiln with a drawing that is not saved, `more` that are, and the folder of them all.
fn with_work(more: usize) -> (tempfile::TempDir, Kiln) {
    let at = tempfile::tempdir().unwrap();
    let mut kiln = start(&at.path().join("kiln"), LARGE);
    let ctx = kiln.harness.ctx.clone();
    for i in 0..=more {
        let file = at.path().join(format!("{i}.kdraw"));
        drawing(&file, 1);
        kiln.window().open_file(&file, &ctx);
    }
    kiln.step();
    kiln.click("Add one");
    (at, kiln)
}

#[test]
fn closing_asks_and_cancel_keeps_everything() {
    let (at, mut kiln) = with_work(0);
    kiln.ctrl(Key::W);
    assert!(kiln.shows("Save 0.kdraw?"));
    kiln.click_button("Cancel");
    assert_eq!((kiln.open(), strokes(&at.path().join("0.kdraw"))), (vec!["0.kdraw*".to_string()], 1));
    kiln.ctrl(Key::W);
    kiln.click_button("Don't save");
    assert_eq!((kiln.open().len(), strokes(&at.path().join("0.kdraw")), kiln.front()), (0, 1, "Home".into()));
}

#[test]
fn saving_before_closing_waits_until_it_is_written() {
    let (at, mut kiln) = with_work(0);
    kiln.ctrl(Key::W);
    kiln.click_button("Save");
    kiln.until("it to close", |kiln| kiln.open.all().is_empty());
    assert_eq!(strokes(&at.path().join("0.kdraw")), 2);
}

#[test]
fn quitting_names_every_file_and_saves_them_all() {
    let (at, mut kiln) = with_work(1);
    kiln.window().open.show(Some(1));
    kiln.step();
    kiln.click("Add one");
    kiln.ask_to_close();
    assert!(!kiln.is_closed());
    kiln.step();
    assert!(kiln.shows("Save 2 files?"));
    kiln.click_button("Save");
    kiln.until("both files", |kiln| kiln.open.all().iter().all(|opened| !opened.is_unsaved()));
    assert_eq!([0, 1].map(|i| strokes(&at.path().join(format!("{i}.kdraw")))), [2, 2]);
    // Nothing is left to ask about.
    drop(kiln);
    let mut kiln = start(&at.path().join("kiln"), LARGE);
    assert!(!kiln.shows("Bring back unsaved work?"));
    assert_eq!(kiln.open(), ["0.kdraw", "1.kdraw"]);
}

#[test]
fn starting_again_asks_first_and_is_forgotten_when_the_user_cancels() {
    let (_at, mut kiln) = with_work(0);
    let ctx = kiln.harness.ctx.clone();
    kiln.window().do_it(Request::Restart, &ctx);
    kiln.step();
    kiln.click_button("Cancel");
    assert!(!kiln.window().restarts() && !kiln.is_closed());
    kiln.window().do_it(Request::Restart, &ctx);
    kiln.step();
    kiln.click_button("Don't save");
    assert!(kiln.window().restarts());
}

#[test]
fn a_save_that_fails_or_is_cancelled_closes_nothing() {
    let (at, mut kiln) = with_work(0);
    fs::remove_file(at.path().join("0.kdraw")).unwrap();
    fs::create_dir(at.path().join("0.kdraw")).unwrap();
    kiln.ctrl(Key::W);
    kiln.click_button("Save");
    kiln.until("the message", |kiln| !kiln.messages.list().is_empty());
    assert_eq!((kiln.said(), kiln.open()), ("0.kdraw was not saved".into(), vec!["0.kdraw*".to_string()]));

    let mut kiln = start(&at.path().join("other"), LARGE);
    kiln.go("Draw");
    kiln.click("Add one");
    kiln.ctrl(Key::W);
    kiln.click_button("Save");
    // The system's window answers with nothing.
    std::thread::sleep(std::time::Duration::from_millis(50));
    kiln.step();
    assert_eq!(kiln.open(), ["New drawing*"]);
}

#[test]
fn after_a_crash_the_work_comes_back_unsaved() {
    let (at, mut kiln) = with_work(0);
    kiln.window().copy_now();
    kiln.step();
    std::thread::sleep(std::time::Duration::from_millis(200));
    kiln.step();
    // Dropped without closing: a crash.
    drop(kiln);
    let mut kiln = start(&at.path().join("kiln"), LARGE);
    assert!(kiln.shows("Bring back unsaved work?") && kiln.shows("0.kdraw"));
    kiln.click_button("Later");
    assert_eq!(kiln.open(), ["0.kdraw"]);
    drop(kiln);
    let mut kiln = start(&at.path().join("kiln"), LARGE);
    kiln.click_button("Bring it back");
    assert_eq!((kiln.open(), strokes(&at.path().join("0.kdraw"))), (vec!["0.kdraw*".to_string()], 1));
    // A second crash right after it loses nothing either.
    std::thread::sleep(std::time::Duration::from_millis(200));
    kiln.step();
    drop(kiln);
    let mut kiln = start(&at.path().join("kiln"), LARGE);
    kiln.click_button("Bring it back");
    kiln.ctrl(Key::S);
    kiln.until("the file", |kiln| !kiln.open.all()[0].is_unsaved());
    assert_eq!(strokes(&at.path().join("0.kdraw")), 2);
}

#[test]
fn a_module_that_breaks_takes_nothing_with_it() {
    let (_at, mut kiln) = with_work(0);
    kiln.go("Board");
    kiln.go("Draw");
    kiln.click("Break");
    assert!(kiln.shows("Draw stopped"));
    assert_eq!(kiln.window().messages.list()[0].level, Level::Error);
    kiln.click_button("Try again");
    assert!(kiln.shows_part("Draw has 2 strokes"));
    assert_eq!(kiln.open(), ["0.kdraw*", "Board"]);
}

#[test]
fn what_another_program_changed_is_read_again_but_never_over_work() {
    let (at, mut kiln) = with_work(0);
    let file = at.path().join("0.kdraw");
    drawing(&file, 9);
    kiln.until("the warning", |kiln| !kiln.messages.list().is_empty());
    assert!(kiln.said().starts_with("Another program changed 0.kdraw"));
    assert!(kiln.shows_part("Draw has 2 strokes"));
    kiln.ctrl(Key::W);
    kiln.click_button("Don't save");
    let ctx = kiln.harness.ctx.clone();
    kiln.window().open_file(&file, &ctx);
    drawing(&file, 5);
    kiln.until("the news", |kiln| kiln.messages.list()[0].level == Level::Info);
    assert!(kiln.shows_part("Draw has 5 strokes"));
    assert_eq!(kiln.open(), ["0.kdraw"]);
    fs::remove_file(&file).unwrap();
    kiln.until("the loss", |kiln| kiln.open.all()[0].is_unsaved());
    // It comes back, as after a change of branch: nothing was done here, so it is read.
    drawing(&file, 7);
    kiln.until("the file again", |kiln| !kiln.open.all()[0].is_unsaved());
    assert!(kiln.shows_part("Draw has 7 strokes"));
}

#[test]
fn every_key_acts_in_both_kinds_of_window() {
    let (at, mut kiln) = with_work(0);
    let file = at.path().join("0.kdraw");
    kiln.key(CTRL_SHIFT, Key::P);
    assert!(kiln.shows("0.kdraw is in its own window"));
    let title = "0.kdraw - Kiln";
    kiln.key_in(title, Modifiers::NONE, Key::A);
    assert_eq!(kiln.window().open.all()[0].module.changes(), 3);
    kiln.key_in(title, CTRL, Key::Z);
    assert_eq!(kiln.window().open.all()[0].module.changes(), 2);
    kiln.key_in(title, CTRL, Key::Y);
    kiln.key_in(title, CTRL, Key::S);
    kiln.until("the file", |kiln| !kiln.open.all()[0].is_unsaved());
    assert_eq!(strokes(&file), 3);
    // In Kiln's window the module does not hear its keys while it is in another.
    kiln.key(Modifiers::NONE, Key::A);
    assert_eq!(kiln.window().open.all()[0].module.changes(), 3);
    // The search opens over the window that asked for it.
    kiln.key_in(title, CTRL, Key::K);
    assert!(!kiln.shows("Search Kiln…") && !kiln.shows_part("Open a file"));
    kiln.key_in(title, CTRL, Key::K);
    kiln.key_in(title, CTRL_SHIFT, Key::P);
    assert!(!kiln.shows("0.kdraw is in its own window") && kiln.shows_part("Draw has 3 strokes"));
}

#[test]
fn closing_the_window_of_a_module_puts_it_back() {
    let (_at, mut kiln) = with_work(0);
    kiln.key(CTRL_SHIFT, Key::P);
    kiln.others.borrow_mut().close = Some("0.kdraw".into());
    kiln.step();
    assert!(kiln.shows_part("Draw has 2 strokes"));
    assert_eq!(kiln.open(), ["0.kdraw*"]);
}

#[test]
fn a_module_in_its_own_window_asks_there() {
    let (_at, mut kiln) = with_work(0);
    kiln.key(CTRL_SHIFT, Key::P);
    kiln.key_in("0.kdraw", CTRL, Key::W);
    assert!(!kiln.shows("Save 0.kdraw?"), "the question is in the other window");
    kiln.key_in("0.kdraw", Modifiers::NONE, Key::Escape);
    kiln.key_in("0.kdraw", Modifiers::NONE, Key::A);
    assert_eq!(kiln.window().open.all()[0].module.changes(), 3, "Esc answered it, so the module hears its keys again");
}

#[test]
fn keys_that_move_between_modules() {
    let at = tempfile::tempdir().unwrap();
    let mut kiln = start(at.path(), LARGE);
    kiln.go("Draw");
    kiln.go("Board");
    kiln.ctrl(Key::Tab);
    assert_eq!(kiln.front(), "Home");
    kiln.ctrl(Key::Tab);
    assert_eq!(kiln.front(), "New drawing");
    kiln.key(CTRL_SHIFT, Key::Tab);
    assert_eq!(kiln.front(), "Home");
    kiln.ctrl(Key::Comma);
    assert_eq!(kiln.front(), "Settings");
    kiln.key(CTRL_SHIFT, Key::M);
    assert!(kiln.shows("No messages yet"));
    kiln.key(Modifiers::NONE, Key::Escape);
    assert!(!kiln.shows("No messages yet"));
    kiln.key(ALT, Key::Home);
    assert_eq!(kiln.front(), "Home");
    kiln.key(Modifiers::NONE, Key::F1);
    assert!(kiln.shows_part("Change keys"));
}

#[test]
fn typing_in_a_field_keeps_undo_and_letters_for_the_field() {
    let (_at, mut kiln) = with_work(0);
    kiln.harness.get_by_label("Title").click();
    kiln.step();
    kiln.key(Modifiers::NONE, Key::A);
    kiln.ctrl(Key::Z);
    assert_eq!(kiln.window().open.all()[0].module.changes(), 2);
}

#[test]
fn the_search_shows_modules_and_runs_their_actions() {
    let at = tempfile::tempdir().unwrap();
    let mut kiln = start(at.path(), LARGE);
    for (typed, front) in [("add a stroke", "New drawing"), ("notes on a wall", "Board")] {
        kiln.ctrl(Key::K);
        kiln.harness.event(egui::Event::Text(typed.into()));
        kiln.step();
        kiln.key(Modifiers::NONE, Key::Enter);
        assert_eq!(kiln.front(), front);
    }
    assert_eq!(kiln.open(), ["New drawing*", "Board"]);
}

#[test]
fn changing_the_project_brings_back_what_was_open_in_it() {
    let at = tempfile::tempdir().unwrap();
    let (moss, fern) = (project(at.path(), "Moss"), project(at.path(), "Fern"));
    let file = moss.join("a.kdraw");
    drawing(&file, 1);
    let mut kiln = start(&at.path().join("kiln"), LARGE);
    let ctx = kiln.harness.ctx.clone();
    kiln.window().do_it(Request::Project(Some(moss.clone())), &ctx);
    kiln.window().open_file(&file, &ctx);
    kiln.step();
    kiln.click("Add one");
    kiln.window().do_it(Request::Project(Some(fern)), &ctx);
    kiln.step();
    kiln.click_button("Save");
    kiln.until("the other project", |kiln| kiln.project().is_some_and(|project| project.about.name == "Fern"));
    assert_eq!((kiln.open().len(), strokes(&file)), (0, 2));
    kiln.window().do_it(Request::Project(Some(at.path().join("gone"))), &ctx);
    assert_eq!(kiln.said(), "gone could not be opened");
    assert!(kiln.window().project().is_some(), "the one that was open stays");
    kiln.window().do_it(Request::Project(Some(moss)), &ctx);
    kiln.step();
    assert_eq!((kiln.open(), kiln.front()), (vec!["a.kdraw".to_string()], "a.kdraw".into()));
}

#[test]
fn nothing_in_the_top_bar_overlaps() {
    for size in [vec2(640.0, 400.0), vec2(800.0, 600.0), vec2(1100.0, 700.0), vec2(1920.0, 1080.0)] {
        let at = tempfile::tempdir().unwrap();
        let place = project(at.path(), "A project with a long name");
        let file = place.join("a drawing with a name that is far too long to fit anywhere.kdraw");
        drawing(&file, 1);
        let mut kiln = start(&at.path().join("kiln"), size);
        let ctx = kiln.harness.ctx.clone();
        kiln.window().do_it(Request::Project(Some(place)), &ctx);
        for kind in ["board", "photo", "team", "settings", "draw"] {
            kiln.window().do_it(Request::Show(kind), &ctx);
        }
        kiln.window().open_file(&file, &ctx);
        kiln.step();
        kiln.click("Add one");
        let rects: Vec<_> = kiln
            .harness
            .query_all(
                egui_kittest::kittest::By::new().predicate(|node| matches!(node.role(), Role::Button | Role::Tab | Role::RadioButton)),
            )
            // The harness leaves 8 points free around Kiln.
            .filter(|node| node.rect().bottom() <= 8.0 + TOP_BAR)
            .map(|node| (node.accesskit_node().label().unwrap_or_default().to_string(), node.rect()))
            .collect();
        assert!(rects.len() > 8, "{size}: {rects:?}");
        for (i, (a, one)) in rects.iter().enumerate() {
            assert!(one.left() >= 8.0 && one.right() <= size.x - 8.0, "{size}: {a} is cut off: {one}");
            for (b, other) in &rects[i + 1..] {
                let both = one.intersect(*other);
                let within = one.contains_rect(*other) || other.contains_rect(*one);
                assert!(within || both.width() < 1.0 || both.height() < 1.0, "{size}: {a} {one} is over {b} {other}");
            }
        }
        let (_, tab) = rects.iter().find(|(name, _)| name == "Draw").unwrap();
        assert!(rects.iter().any(|(name, rect)| name.starts_with("Close it") && tab.contains_rect(*rect)), "{size}: the open tab is cut");
        for name in ["Help", "Settings", "Undo", "Draw", "Export"] {
            assert!(rects.iter().any(|(other, _)| other == name), "{size}: {name} has no place in {rects:?}");
        }
    }
}

#[test]
fn a_copy_as_one_file_leaves_the_work_where_it_is() {
    let at = tempfile::tempdir().unwrap();
    let (moss, sent) = (project(at.path(), "Moss"), at.path().join("sent.kdraw"));
    let file = moss.join("a.kdraw");
    drawing(&file, 1);
    let mut kiln = start(&at.path().join("kiln"), LARGE);
    let ctx = kiln.harness.ctx.clone();
    kiln.window().do_it(Request::Project(Some(moss)), &ctx);
    kiln.window().open_file(&file, &ctx);
    kiln.step();
    kiln.click("Add one");
    kiln.files.lock().unwrap().push(sent.clone());
    kiln.window().do_it(Request::SaveSingle, &ctx);
    kiln.until("the copy", |kiln| !kiln.messages.list().is_empty());
    assert_eq!((strokes(&sent), strokes(&file), kiln.open()), (2, 1, vec!["a.kdraw*".to_string()]));
}

#[test]
fn a_file_is_renamed_but_never_over_another() {
    let (at, mut kiln) = with_work(1);
    let ctx = kiln.harness.ctx.clone();
    for (name, is_there) in [("0", "1.kdraw*"), ("a/b", "1.kdraw*"), ("tree", "tree.kdraw*")] {
        kiln.window().do_it(Request::Rename, &ctx);
        kiln.step();
        kiln.harness.event(egui::Event::Text(name.into()));
        kiln.step();
        kiln.key(Modifiers::NONE, Key::Enter);
        assert_eq!(kiln.open()[1], is_there, "{}", kiln.said());
    }
    assert!(at.path().join("tree.kdraw").exists() && !at.path().join("1.kdraw").exists());
}

#[test]
fn an_example_opens_in_a_tab_of_its_own() {
    let (_at, mut kiln) = with_work(0);
    let ctx = kiln.harness.ctx.clone();
    kiln.window().do_it(Request::Example("draw"), &ctx);
    kiln.step();
    assert!(kiln.shows_part("Draw has 5 strokes"));
    assert_eq!(kiln.open().len(), 2);
}

#[test]
fn what_was_saved_is_not_brought_back_after_a_crash() {
    let (at, mut kiln) = with_work(0);
    kiln.window().copy_now();
    kiln.step();
    wait(&mut kiln);
    kiln.ctrl(Key::S);
    kiln.until("the file", |kiln| !kiln.open.all()[0].is_unsaved());
    wait(&mut kiln);
    drop(kiln);
    let kiln = start(&at.path().join("kiln"), LARGE);
    assert!(!kiln.shows("Bring back unsaved work?"));
}

#[test]
fn work_of_a_project_that_is_not_there_stays_for_later() {
    let at = tempfile::tempdir().unwrap();
    let moss = project(at.path(), "Moss");
    let mut kiln = start(&at.path().join("kiln"), LARGE);
    let ctx = kiln.harness.ctx.clone();
    kiln.window().do_it(Request::Project(Some(moss.clone())), &ctx);
    kiln.go("Draw");
    kiln.click("Add one");
    kiln.window().copy_now();
    wait(&mut kiln);
    drop(kiln);
    fs::rename(&moss, at.path().join("away")).unwrap();
    let mut kiln = start(&at.path().join("kiln"), LARGE);
    kiln.click_button("Bring it back");
    assert!(kiln.open().iter().all(|name| !name.ends_with('*')), "{:?}", kiln.open());
    drop(kiln);
    fs::rename(at.path().join("away"), &moss).unwrap();
    let mut kiln = start(&at.path().join("kiln"), LARGE);
    kiln.click_button("Bring it back");
    assert_eq!(kiln.open(), ["New drawing*"]);
}

/// A photo that is being written: the module is slow at that.
fn slow_photo(at: &std::path::Path) -> (std::path::PathBuf, Kiln) {
    let moss = project(at, "Moss");
    let mut kiln = start(&at.join("kiln"), LARGE);
    let ctx = kiln.harness.ctx.clone();
    kiln.go("Photo");
    kiln.click("Add one");
    kiln.files.lock().unwrap().push(moss.join("a.kphoto"));
    kiln.ctrl(Key::S);
    kiln.until("the photo", |kiln| !kiln.open.all()[0].is_unsaved());
    kiln.window().do_it(Request::Project(Some(moss.clone())), &ctx);
    kiln.window().open_file(&moss.join("a.kphoto"), &ctx);
    kiln.step();
    (moss, kiln)
}

#[test]
fn saving_elsewhere_while_it_is_written_ends_elsewhere() {
    let at = tempfile::tempdir().unwrap();
    let moss = project(at.path(), "Moss");
    let mut kiln = start(&at.path().join("kiln"), LARGE);
    let ctx = kiln.harness.ctx.clone();
    kiln.go("Photo");
    for name in ["a.kphoto", "b.kphoto"] {
        kiln.click("Add one");
        kiln.files.lock().unwrap().push(moss.join(name));
        kiln.window().do_it(Request::SaveAs, &ctx);
        kiln.step();
    }
    let b = moss.join("b.kphoto");
    kiln.until("the second", |kiln| kiln.open.all()[0].file.as_ref() == Some(&b) && !kiln.open.all()[0].is_unsaved());
    assert_eq!((strokes(&moss.join("a.kphoto")), strokes(&b)), (1, 2));
}

#[test]
fn quitting_waits_for_a_copy_that_is_written() {
    let at = tempfile::tempdir().unwrap();
    let (_, mut kiln) = slow_photo(at.path());
    let (ctx, sent) = (kiln.harness.ctx.clone(), at.path().join("sent.kphoto"));
    kiln.files.lock().unwrap().push(sent.clone());
    kiln.window().do_it(Request::SaveSingle, &ctx);
    kiln.step();
    kiln.ask_to_close();
    assert!(!kiln.is_closed() && !sent.exists());
    let since = std::time::Instant::now();
    while !kiln.is_closed() {
        assert!(since.elapsed().as_secs() < 10, "it never closed");
        kiln.harness.step();
    }
    assert_eq!(strokes(&sent), 1);
}

#[cfg(unix)]
#[test]
fn a_link_is_never_renamed_over_its_own_file() {
    let (at, mut kiln) = with_work(1);
    let ctx = kiln.harness.ctx.clone();
    let (real, link) = (at.path().join("Tree.kdraw"), at.path().join("tree.kdraw"));
    drawing(&real, 4);
    std::os::unix::fs::symlink(&real, &link).unwrap();
    kiln.window().open_file(&link, &ctx);
    kiln.window().do_it(Request::Rename, &ctx);
    kiln.step();
    kiln.harness.event(egui::Event::Text("Tree".into()));
    kiln.step();
    kiln.key(Modifiers::NONE, Key::Enter);
    assert_eq!(kiln.said(), "There is already a Tree.kdraw");
    assert!(!real.is_symlink() && strokes(&real) == 4);
}

#[test]
fn nothing_under_the_page_with_messages_can_be_reached() {
    let (_at, mut kiln) = with_work(0);
    kiln.key(CTRL_SHIFT, Key::M);
    assert!(kiln.shows("Copy all"));
    for _ in 0..12 {
        kiln.key(Modifiers::NONE, Key::Tab);
        let focus = kiln.harness.query_all(egui_kittest::kittest::By::new().predicate(|node| node.is_focused())).next();
        let name = focus.and_then(|node| node.accesskit_node().label()).unwrap_or_default().to_string();
        assert!(!["Export", "Add one", "Menu", "Help"].contains(&&*name), "{name} has the keyboard");
    }
    kiln.key(CTRL_SHIFT, Key::M);
    assert!(!kiln.shows("Copy all"));
}

#[test]
fn the_menu_of_a_tab_opens_with_the_keyboard() {
    let (_at, mut kiln) = with_work(0);
    kiln.harness.get_by_label("Draw").focus();
    kiln.step();
    kiln.key(Modifiers::SHIFT, Key::F10);
    assert!(kiln.shows("Put in a new group"));
    kiln.key(Modifiers::NONE, Key::Escape);
    assert!(!kiln.shows("Put in a new group"));
}

/// Gives the threads time, and Kiln a frame to hear of them.
fn wait(kiln: &mut Kiln) {
    kiln.step();
    std::thread::sleep(std::time::Duration::from_millis(200));
    kiln.step();
}

#[test]
fn ctrl_page_down_goes_through_the_files_of_a_module() {
    let (_at, mut kiln) = with_work(2);
    let files: Vec<_> = kiln.window().open.all().iter().map(|opened| opened.id).collect();
    kiln.window().open.show(Some(files[2]));
    let shown = |kiln: &mut Kiln| kiln.window().open.shown().map(|opened| opened.id);
    kiln.ctrl(Key::PageDown);
    assert_eq!(shown(&mut kiln), Some(files[0]), "after the last comes the first");
    kiln.ctrl(Key::PageUp);
    kiln.ctrl(Key::PageUp);
    assert_eq!(shown(&mut kiln), Some(files[1]));
}

#[test]
fn the_interface_grows_and_shrinks_within_reason() {
    let at = tempfile::tempdir().unwrap();
    let mut kiln = start(at.path(), LARGE);
    let zoom = |kiln: &Kiln| (kiln.harness.ctx.zoom_factor() * 10.0).round();
    kiln.key(CTRL | ALT, Key::Equals);
    assert_eq!(zoom(&kiln), 11.0);
    (0..9).for_each(|_| kiln.key(CTRL | ALT, Key::Plus));
    assert_eq!(zoom(&kiln), 15.0);
    (0..9).for_each(|_| kiln.key(CTRL | ALT, Key::Minus));
    assert_eq!(zoom(&kiln), 9.0);
    kiln.ctrl(Key::Plus);
    assert_eq!(zoom(&kiln), 9.0, "a module has that key");
}

#[test]
fn save_all_saves_every_file_and_closes_none() {
    let (at, mut kiln) = with_work(1);
    kiln.ctrl(Key::PageUp);
    kiln.click("Add one");
    assert_eq!(kiln.open(), ["0.kdraw*", "1.kdraw*"]);
    kiln.key(CTRL | ALT, Key::S);
    kiln.until("both to be saved", |kiln| kiln.open.all().iter().all(|opened| !opened.is_unsaved()));
    assert_eq!([0, 1].map(|i| strokes(&at.path().join(format!("{i}.kdraw")))), [2, 2]);
    assert_eq!(kiln.open(), ["0.kdraw", "1.kdraw"]);
    kiln.key(CTRL | ALT, Key::S);
    kiln.ctrl(Key::W);
    assert_eq!(kiln.open(), ["1.kdraw"], "nothing waits any more");
}

#[test]
fn a_message_is_seen_while_the_user_is_in_another_program() {
    let (_at, mut kiln) = with_work(0);
    kiln.harness.input_mut().viewports.entry(egui::ViewportId::ROOT).or_default().focused = Some(false);
    kiln.window().say(Level::Warning, "That is no picture");
    kiln.step();
    assert!(kiln.shows("That is no picture"));
    // One about a panel in a window of its own is seen there, and here once that window is closed.
    let panel = egui::ViewportId::from_hash_of("panel");
    kiln.harness.input_mut().viewports.entry(panel).or_default().focused = Some(false);
    kiln.window().warn_in(panel, "Nor is that", None);
    kiln.step();
    assert!(!kiln.shows("Nor is that") && !kiln.shows("That is no picture"));
    kiln.harness.input_mut().viewports.remove(&panel);
    kiln.step();
    assert!(kiln.shows("Nor is that"));
}

#[test]
fn favourites_that_were_imported_are_used_at_once() {
    let at = tempfile::tempdir().unwrap();
    let mut kiln = start(at.path(), LARGE);
    let favourites = Favourites::open(&Folders::inside(at.path()), "kiln").unwrap().value;
    favourites.set(Group { kind: "module", project: None }, "draw", true).unwrap();
    kiln.ctrl(Key::K);
    assert!(!kiln.shows("Remove from favourites"));
    kiln.key(Modifiers::NONE, Key::Escape);
    let ctx = kiln.harness.ctx.clone();
    kiln.window().do_it(Request::LookAgain, &ctx);
    kiln.ctrl(Key::K);
    assert!(kiln.shows("Remove from favourites"));
}

#[test]
fn a_wallpaper_shows_only_in_the_windows_that_have_one() {
    let at = tempfile::tempdir().unwrap();
    let mut kiln = start(at.path(), LARGE);
    let see_through = |kiln: &mut Kiln| {
        kiln.step();
        kiln.others.borrow_mut().see_through.clear();
        kiln.harness.run_steps(1);
        kiln.others.borrow().see_through.clone()
    };
    assert!(see_through(&mut kiln).is_empty());
    kiln.wallpapers.lock().unwrap().of = vec![None];
    assert_eq!(see_through(&mut kiln), [""]);
    kiln.go("Draw");
    assert!(see_through(&mut kiln).is_empty(), "the drawing has none");
    kiln.key(CTRL_SHIFT, Key::P);
    kiln.key(ALT, Key::Home);
    assert_eq!(see_through(&mut kiln), [""], "Home has one, the drawing beside it has none");
    kiln.wallpapers.lock().unwrap().of = vec![Some("draw")];
    let seen = see_through(&mut kiln);
    assert!(seen.len() == 1 && seen[0].starts_with("New drawing"), "{seen:?}");
}

#[test]
fn the_program_hears_when_the_last_file_of_a_module_closes() {
    let (_at, mut kiln) = with_work(1);
    let closed = |kiln: &Kiln| kiln.wallpapers.lock().unwrap().closed.clone();
    kiln.ctrl(Key::W);
    kiln.click_button("Don't save");
    assert_eq!((kiln.open().len(), closed(&kiln)), (1, vec![]));
    kiln.ctrl(Key::W);
    assert_eq!((kiln.open().len(), closed(&kiln)), (0, vec!["draw"]));
}
