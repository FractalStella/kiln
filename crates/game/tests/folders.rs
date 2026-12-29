//! Tests of where each kind of file goes in a project.

use std::fs;
use std::path::{Path, PathBuf};

use kiln_game::folders::{KINDS, Kind, Places, kind};
use kiln_project::project::{About, Project};
use tempfile::TempDir;

fn project() -> (TempDir, Project) {
    let at = tempfile::tempdir().unwrap();
    let project = Project::create(at.path(), "Moss").unwrap();
    (at, project)
}

/// Makes a folder of the project, or the project itself, a game.
fn game_in(project: &Project, folder: &str) {
    fs::create_dir_all(project.folder.join(folder)).unwrap();
    fs::write(project.folder.join(folder).join("game.kgame"), "config_version=5\n").unwrap();
}

fn of(key: &str) -> &'static Kind {
    kind(key).unwrap()
}

#[test]
fn every_kind_has_its_own_key_name_and_folder() {
    for (i, kind) in KINDS.iter().enumerate() {
        for other in &KINDS[i + 1..] {
            assert!(kind.key != other.key && kind.label != other.label && kind.folder != other.folder, "{kind:?} {other:?}");
        }
    }
}

#[test]
fn a_kind_goes_to_its_folder_and_into_the_game_when_the_game_needs_it() {
    let (_at, project) = project();
    assert_eq!(Places::of(&project).folder(of("sfx")), "assets/audio/sfx");
    game_in(&project, "Game");
    let places = Places::of(&project);
    assert_eq!(places.folder(of("sfx")), "Game/assets/audio/sfx");
    assert_eq!(places.folder(of("source_art")), "source/art");
    assert_eq!(places.folder(of("docs")), "docs");
}

#[test]
fn folders_that_exist_keep_their_spelling() {
    let (at, project) = project();
    fs::create_dir_all(at.path().join("Assets/Sprites")).unwrap();
    assert_eq!(Places::of(&project).folder(of("sprites")), "Assets/Sprites");
    assert_eq!(Places::of(&project).folder(of("meshes")), "Assets/meshes");
    // A file with that name is no folder.
    fs::write(at.path().join("DOCS"), "").unwrap();
    assert_eq!(Places::of(&project).folder(of("docs")), "docs");
}

#[test]
fn folders_that_the_user_chose_win_when_they_are_in_the_project() {
    let (_at, mut project) = project();
    project
        .change(|about: &mut About| {
            for (key, folder) in [("sprites", " art/characters/ "), ("meshes", "../outside"), ("fonts", "  ")] {
                about.folders.insert(key.into(), folder.into());
            }
            about.own_kinds = [("Maps ", "/maps"), ("Out", "a/../../b"), ("", "x"), ("Nowhere", "")]
                .map(|(name, folder)| (name.into(), folder.into()))
                .to_vec();
        })
        .unwrap();
    let places = Places::of(&project);
    assert_eq!(places.folder(of("sprites")), "art/characters");
    assert_eq!(places.folder(of("meshes")), "assets/meshes");
    assert_eq!(places.folder(of("fonts")), "assets/fonts");
    assert_eq!(places.own_kinds().collect::<Vec<_>>(), [("Maps", "maps")]);
}

#[test]
fn names_of_folders_stay_in_the_project() {
    let (at, project) = project();
    let places = Places::of(&project);
    for out in ["../out", "a/../../out", "/etc", "C:/Windows", "a\\..\\..\\b"] {
        assert_eq!(places.inside(out), None, "{out}");
    }
    assert_eq!(places.inside(" art\\x/ "), Some(at.path().join("art/x")));
    assert_eq!(places.inside(""), Some(at.path().to_path_buf()));
    assert_eq!(places.name_of(&at.path().join("art").join("x")).as_deref(), Some("art/x"));
    assert_eq!(places.name_of(at.path()).as_deref(), Some(""));
    assert_eq!(places.name_of(Path::new("/somewhere/else")), None);
    assert_eq!(places.name_of(&at.path().join("../else")), None);
}

#[test]
fn only_what_the_engine_reads_is_in_the_game() {
    let (at, project) = project();
    let is_in = |project: &Project, folder: &str| Places::of(project).is_in_game(&at.path().join(folder));
    assert!(!is_in(&project, "assets"), "no game at all");
    game_in(&project, "Game");
    fs::create_dir_all(at.path().join("Game/hidden")).unwrap();
    fs::write(at.path().join("Game/hidden/.gdignore"), "").unwrap();
    assert!(is_in(&project, "Game/assets/sprites") && is_in(&project, "Game"));
    for outside in ["source/art", "", "Game/hidden/art", "Game/.cache"] {
        assert!(!is_in(&project, outside), "{outside}");
    }
}

#[test]
fn sources_are_hidden_from_a_game_that_is_the_whole_project() {
    let (at, project) = project();
    game_in(&project, "");
    let places = Places::of(&project);
    let folder = |name: &str| -> PathBuf { at.path().join(name) };
    assert!(places.is_in_game(&folder("assets/sprites")));
    assert!(!places.is_in_game(&folder("source/art")), "also before it is there");
    places.make(&folder("source/art")).unwrap();
    assert!(folder("source/art").is_dir() && folder("source/.gdignore").is_file());
    assert!(!places.is_in_game(&folder("source/art")));
    places.make(&folder("assets/ui")).unwrap();
    assert!(!folder("assets/.gdignore").exists());
    // One that was there may be meant for the game.
    fs::create_dir(folder("docs")).unwrap();
    places.make(&folder("docs/x")).unwrap();
    assert!(!folder("docs/.gdignore").exists());
}

#[test]
fn sources_beside_the_game_need_no_hiding() {
    let (at, project) = project();
    game_in(&project, "Game");
    Places::of(&project).make(&at.path().join("source/art")).unwrap();
    assert!(!at.path().join("source/.gdignore").exists());
}
