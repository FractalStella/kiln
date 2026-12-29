//! Asking where in the project a file goes, used as a user does.
mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use common::*;
use egui::accesskit::Role;
use egui::{Key, Modifiers, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use kiln_project::project::Project;
use kiln_saving::choose::{Choose, answer_with};
use kiln_saving::{Answer, SaveInto};

/// The question, and its answer.
type Asking = (SaveInto, Option<Answer>);

fn asking(ask: SaveInto) -> Harness<'static, Asking> {
    harness(vec2(900.0, 600.0), (ask, None), |ui, (ask, answer): &mut Asking| {
        if answer.is_none() {
            *answer = ask.show(ui.ctx());
        }
    })
}

fn picture(project: &Project) -> SaveInto {
    SaveInto::file(Some(project), "paint", "Export the picture", "art").types("Pictures", &["png", "jpg"]).kinds(&["sprites", "ui"])
}

fn click(harness: &mut Harness<'_, Asking>, name: &str) {
    harness.get_by_label(name).click();
    harness.run_steps(4);
}

/// Types something else in a field.
fn fill(harness: &mut Harness<'_, Asking>, field: &str, text: &str) {
    harness.get_by_role_and_label(Role::TextInput, field).focus();
    harness.run_steps(2);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.key_press(Key::Backspace);
    harness.run_steps(2);
    if !text.is_empty() {
        harness.get_by_role_and_label(Role::TextInput, field).type_text(text);
    }
    harness.run_steps(3);
}

fn has(harness: &Harness<'_, Asking>, name: &str) -> bool {
    harness.query_all_by_label(name).next().is_some()
}

fn saved(harness: &Harness<'_, Asking>) -> PathBuf {
    match &harness.state().1 {
        Some(Answer::Save(path)) => path.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn it_suggests_the_folder_for_the_kind_and_makes_it() {
    let (_at, project) = project();
    let mut harness = asking(picture(&project));
    assert!(has(&harness, "Export the picture") && has(&harness, "Moss/assets/sprites/art.png"), "the full place is shown");
    click(&mut harness, "Save");
    assert_eq!(saved(&harness), project.folder.join("assets/sprites/art.png"));
    assert!(project.folder.join("assets/sprites").is_dir());
}

#[test]
fn enter_saves_and_esc_cancels() {
    let (_at, project) = project();
    for (key, saves) in [(Key::Enter, true), (Key::Escape, false)] {
        let mut harness = asking(picture(&project));
        harness.key_press(key);
        harness.run_steps(3);
        assert_eq!(matches!(harness.state().1, Some(Answer::Save(_))), saves);
        assert!(harness.state().1.is_some());
    }
}

#[test]
fn a_file_that_is_there_is_only_replaced_when_the_user_says_so() {
    let (_at, project) = project();
    let there = project.folder.join("assets/sprites/art.png");
    fs::create_dir_all(there.parent().unwrap()).unwrap();
    fs::write(&there, "first").unwrap();
    for (button, name) in [("Keep both", "art_2.png"), ("Replace", "art.png")] {
        let mut harness = asking(picture(&project));
        assert!(!has(&harness, "Save") && has(&harness, "A file with this name is already there."));
        click(&mut harness, button);
        assert_eq!(saved(&harness), there.with_file_name(name));
    }
    assert_eq!(fs::read_to_string(&there).unwrap(), "first", "the question itself writes nothing");
}

#[test]
fn a_row_of_folders_and_the_one_used_last() {
    let (_at, project) = project();
    let mut harness = asking(picture(&project));
    click(&mut harness, "UI");
    click(&mut harness, "Save");
    assert_eq!(saved(&harness), project.folder.join("assets/ui/art.png"));
    // The next one begins there, but not another type of file or another module.
    assert!(has(&asking(picture(&project)), "Moss/assets/ui/art.png"));
    let sound = SaveInto::file(Some(&project), "paint", "Export", "art").types("Sound", &["wav"]).kinds(&["sprites", "ui"]);
    assert!(has(&asking(sound), "Moss/assets/sprites/art.wav"));
    // It is the kind that is kept: it moves along with the settings of the project.
    let mut project = project;
    project.change(|about| _ = about.folders.insert("ui".into(), "buttons".into())).unwrap();
    assert!(has(&asking(picture(&project)), "Moss/buttons/art.png"));
}

#[test]
fn a_folder_that_was_typed_is_kept_too() {
    let (_at, project) = project();
    let mut harness = asking(picture(&project));
    fill(&mut harness, "Folder", "art\\new");
    assert!(has(&harness, "Moss/art/new/art.png"));
    click(&mut harness, "Save");
    assert!(project.folder.join("art/new").is_dir());
    let mut harness = asking(picture(&project));
    assert!(has(&harness, "Moss/art/new/art.png"));
    // It can be chosen again after another one.
    click(&mut harness, "UI");
    assert!(has(&harness, "Moss/assets/ui/art.png"));
    click(&mut harness, "art/new");
    assert!(has(&harness, "Moss/art/new/art.png"));
}

#[test]
fn names_and_folders_that_cannot_be_used_say_why() {
    let (_at, project) = project();
    for (field, text, why) in [
        ("Folder", "../out", "Type a folder inside the project"),
        ("Folder", "/etc", "Type a folder inside the project"),
        ("Name", "", "Type a name first"),
        ("Name", "a/b", "This name does not work on every computer. Use letters, digits, spaces, - and _"),
        ("Name", "what?", "This name does not work on every computer. Use letters, digits, spaces, - and _"),
    ] {
        let mut harness = asking(picture(&project));
        fill(&mut harness, field, text);
        assert!(has(&harness, why), "{text}");
        harness.key_press(Key::Enter);
        harness.run_steps(3);
        assert_eq!(harness.state().1, None, "{text}");
    }
}

#[test]
fn a_folder_that_cannot_be_made_says_why_and_the_question_stays() {
    let (_at, project) = project();
    fs::write(project.folder.join("assets"), "a file, no folder").unwrap();
    let mut harness = asking(picture(&project));
    click(&mut harness, "Save");
    assert_eq!(harness.state().1, None);
    let trouble = |harness: &Harness<'_, Asking>| harness.query_all_by_label_contains("Could not make the folder").next().is_some();
    assert!(trouble(&harness));
    fill(&mut harness, "Folder", "art");
    assert!(!trouble(&harness), "it is about the other folder");
    click(&mut harness, "Save");
    assert_eq!(saved(&harness), project.folder.join("art/art.png"));
}

#[test]
fn what_the_game_sees_is_added_to_the_game() {
    let (_at, project) = project();
    fs::write(project.folder.join("game.kgame"), "config_version=5\n").unwrap();
    let mut harness = asking(picture(&project));
    assert!(has(&harness, "Add to game"));
    fill(&mut harness, "Folder", "source/art");
    assert!(has(&harness, "Save") && !has(&harness, "Add to game"));
    click(&mut harness, "Save");
    assert!(project.folder.join("source/.gdignore").is_file(), "the engine would import all of it");
}

#[test]
fn a_modules_own_file_stays_beside_the_one_that_is_open() {
    let (_at, project) = project();
    let own = |folder: &Path| {
        let ask = SaveInto::file(Some(&project), "paint", "Save the drawing", "hero").types("Drawings", &["kpaint"]);
        ask.own_file().kinds(&["source_art"]).starts_in(folder)
    };
    let harness = asking(own(&project.folder.join("art/mine")));
    assert!(has(&harness, "Save the drawing") && has(&harness, "Moss/art/mine/hero.kpaint") && has(&harness, "Save to computer…"));
    for nowhere in [project.folder.as_path(), Path::new("/somewhere/else")] {
        assert!(has(&asking(own(nowhere)), "Moss/source/art/hero.kpaint"), "{nowhere:?}");
    }
}

#[test]
fn a_folder_for_several_files() {
    let (_at, project) = project();
    let ask = || SaveInto::folder(Some(&project), "rig", "Export every frame").kinds(&["animations"]);
    let mut harness = asking(ask());
    assert!(!has(&harness, "Name") && has(&harness, "Moss/assets/animations"));
    click(&mut harness, "Project folder");
    assert!(has(&harness, "This folder has files. Those with the same names are replaced."));
    click(&mut harness, "Save here");
    assert_eq!(saved(&harness), project.folder);
    assert!(has(&asking(ask()), "Moss"), "and the next one begins there");
}

/// The same with the system's window, which `instead` answers for.
fn elsewhere(ask: SaveInto, instead: impl Fn(&Choose) -> Vec<PathBuf> + Send + Sync + 'static) -> Harness<'static, Asking> {
    let mut instead = Some(instead);
    harness(vec2(900.0, 600.0), (ask, None), move |ui, (ask, answer): &mut Asking| {
        if let Some(instead) = instead.take() {
            answer_with(ui.ctx(), instead);
        }
        if answer.is_none() {
            *answer = ask.show(ui.ctx());
        }
    })
}

#[test]
fn anywhere_on_the_computer() {
    let (at, project) = project();
    let desktop = at.path().join("desktop");
    let folder = project.folder.clone();
    let mut harness = elsewhere(picture(&project), move |choose| {
        assert_eq!((choose.name.as_str(), choose.folder.as_ref()), ("art", Some(&folder)));
        vec![desktop.join("mine")]
    });
    click(&mut harness, "Export to computer…");
    until(&mut harness, |(_, answer)| answer.is_some());
    assert_eq!(saved(&harness), at.path().join("desktop/mine.png"));
}

#[test]
fn cancelling_the_system_window_goes_back_to_the_question() {
    let (_at, project) = project();
    let asks = Arc::new(AtomicUsize::new(0));
    let count = asks.clone();
    let mut harness = elsewhere(picture(&project), move |_| {
        count.fetch_add(1, Ordering::SeqCst);
        vec![]
    });
    fill(&mut harness, "Name", "other");
    click(&mut harness, "Export to computer…");
    for _ in 0..200 {
        if has(&harness, "Moss/assets/sprites/other.png") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        harness.run_steps(1);
    }
    harness.run_steps(4);
    assert_eq!(asks.load(Ordering::SeqCst), 1);
    click(&mut harness, "Save");
    assert_eq!(saved(&harness), project.folder.join("assets/sprites/other.png"));
}

#[test]
fn without_a_project_only_the_system_window_asks() {
    for (chosen, answer) in [(vec![PathBuf::from("/x/a.png")], Answer::Save("/x/a.png".into())), (vec![], Answer::Cancel)] {
        let ask = SaveInto::file(None, "paint", "Export", "a").types("Pictures", &["png"]);
        let mut harness = elsewhere(ask, move |_| chosen.clone());
        until(&mut harness, |(_, answer)| answer.is_some());
        assert_eq!(harness.state().1, Some(answer));
    }
}
