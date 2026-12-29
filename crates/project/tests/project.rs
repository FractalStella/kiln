//! Tests of a project's own file.

use std::fs;

use kiln_project::project::{Error, FILE, Project};
use semver::Version;

fn text(project: &Project) -> String {
    fs::read_to_string(project.folder.join(FILE)).unwrap()
}

#[test]
fn a_new_project_is_a_folder_named_after_it() {
    let at = tempfile::tempdir().unwrap();
    let game = Project::create_in(at.path(), " Boss: part 1 ").unwrap();
    assert_eq!((game.folder.clone(), game.about.name.as_str()), (at.path().join("Boss_ part 1"), "Boss: part 1"));
    assert!(game.about.id.len() == 32 && game.about.update_game_on_save && !game.about.game_files_in_git);
    assert_eq!(Project::open(&game.folder), Ok(game.clone()));
    assert!(text(&game).starts_with("{\n  \"kiln\": \"kiln/project\""), "it says what it is first");
    assert_ne!(Project::create_in(at.path(), "Other").unwrap().about.id, game.about.id);
}

#[test]
fn a_folder_with_work_in_it_becomes_a_project_once() {
    let at = tempfile::tempdir().unwrap();
    fs::write(at.path().join("hero.png"), "work").unwrap();
    assert_eq!(Project::open(at.path()), Err(Error::NotAProject));
    Project::create(at.path(), "Game").unwrap();
    assert_eq!(Project::create(at.path(), "Again"), Err(Error::AlreadyAProject));
    assert_eq!(fs::read_to_string(at.path().join("hero.png")).unwrap(), "work");
    fs::create_dir_all(at.path().join("Other/art")).unwrap();
    assert!(matches!(Project::create_in(at.path(), "Other"), Err(Error::Failed(why)) if why.contains("already holds files")));
    assert!(matches!(Project::open(&at.path().join("gone")), Err(Error::Failed(why)) if why.ends_with("is not there")));
}

#[test]
fn a_file_finds_its_project() {
    let at = tempfile::tempdir().unwrap();
    let game = Project::create_in(at.path(), "Game").unwrap().folder;
    for inside in ["", FILE, "art/hero.kpaint"] {
        assert_eq!(Project::folder_of(&game.join(inside)), Some(game.as_path()), "{inside}");
    }
    assert_eq!(Project::folder_of(at.path()), None);
}

#[test]
fn a_change_keeps_what_others_wrote() {
    let at = tempfile::tempdir().unwrap();
    let mut mine = Project::create(at.path(), "Game").unwrap();
    Project::open(at.path()).unwrap().change(|about| about.jam = "https://itch.io/jam/x".into()).unwrap();
    let newer = text(&mine).replacen('{', "{\n  \"from_a_newer_kiln\": 7,", 1);
    fs::write(at.path().join(FILE), newer).unwrap();
    mine.change(|about| about.name = "Better game".into()).unwrap();
    assert_eq!((mine.about.name.as_str(), mine.about.jam.as_str()), ("Better game", "https://itch.io/jam/x"));
    assert!(text(&mine).contains("\"from_a_newer_kiln\": 7"));
    assert_eq!(Project::open(at.path()), Ok(mine));
}

#[test]
fn two_kilns_can_change_a_project_at_once() {
    let at = tempfile::tempdir().unwrap();
    let game = Project::create(at.path(), "Game").unwrap();
    std::thread::scope(|threads| {
        for n in 0..8 {
            let mut game = game.clone();
            threads.spawn(move || game.change(|about| about.own_kinds.push((n.to_string(), String::new()))).unwrap());
        }
    });
    assert_eq!(Project::open(at.path()).unwrap().about.own_kinds.len(), 8);
}

#[test]
fn a_damaged_file_is_never_written_over() {
    let at = tempfile::tempdir().unwrap();
    let mut game = Project::create(at.path(), "Game").unwrap();
    let marks = "<<<<<<< HEAD\n{}";
    fs::write(at.path().join(FILE), marks).unwrap();
    assert!(matches!(Project::open(at.path()), Err(Error::Damaged(file, _)) if file == at.path().join(FILE)));
    assert!(matches!(game.change(|about| about.name = "New".into()), Err(Error::Damaged(..))));
    assert_eq!((text(&game).as_str(), game.about.name.as_str()), (marks, "Game"));
}

#[test]
fn a_project_knows_the_newest_kiln_that_saved_in_it() {
    let at = tempfile::tempdir().unwrap();
    let mut game = Project::create(at.path(), "Game").unwrap();
    let mut teammate = game.clone();
    let version = |text: &str| Version::parse(text).unwrap();
    game.saved_with(&version("0.33.0-beta.10")).unwrap();
    teammate.saved_with(&version("0.33.0-beta.9")).unwrap();
    assert_eq!(teammate.about.kiln_version, Some(version("0.33.0-beta.10")), "an older Kiln does not take it back");
    game.saved_with(&version("0.33.0")).unwrap();
    assert_eq!(Project::open(at.path()).unwrap().about.kiln_version, Some(version("0.33.0")));
}

#[test]
fn what_kiln_makes_stays_out_of_git() {
    let at = tempfile::tempdir().unwrap();
    let game = Project::create(at.path(), "Game").unwrap();
    let ignore = at.path().join(".gitignore");
    fs::write(&ignore, "*.psd\n/.kiln/").unwrap();
    assert_eq!(game.keep_out_of_git(None), Ok(false));
    for folder in ["", "my [game]"] {
        let folder = at.path().join(folder);
        assert_eq!([game.keep_out_of_git(Some(&folder)), game.keep_out_of_git(Some(&folder))], [Ok(true), Ok(false)]);
    }
    assert!(fs::read_to_string(&ignore).unwrap().starts_with("*.psd\n/.kiln/\n# "));

    // git itself says what the lines leave out, for a game in the project's folder and for one below it.
    let git = |arguments: &[&str]| std::process::Command::new("git").arg("-C").arg(at.path()).args(arguments).output().unwrap();
    git(&["init"]);
    let ignored = |path: &str| git(&["check-ignore", "-q", path]).status.success();
    assert!(ignored(".kiln/state/x"));
    for game in ["", "my [game]/"] {
        for out in [".godot/x", "builds/x", "kiln_samples/x", "addons/kiln_kit/x", "kiln/web/x"] {
            assert!(ignored(&format!("{game}{out}")), "{game}{out}");
        }
        for kept in ["addons/dialogue/x", "assets/builds/x", "kiln/thumbs/x", "kiln/moments.json", "kiln-store/x"] {
            assert!(!ignored(&format!("{game}{kept}")), "{game}{kept}");
        }
    }
    assert!(!ignored(FILE));
}
