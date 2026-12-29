//! Tests of renames: files, functions and variables.

use std::fs;
use std::path::{Path, PathBuf};

use kiln_game::Game;
use kiln_game::game::FILE;
use kiln_game::moves::Named;
use kiln_project::project::Project;
use tempfile::TempDir;

fn game(files: &[(&str, &str)]) -> (TempDir, Project) {
    let at = tempfile::tempdir().unwrap();
    let project = Project::create(at.path(), "Moss").unwrap();
    for (file, text) in files.iter().chain(&[(FILE, "")]) {
        fs::create_dir_all(at.path().join(file).parent().unwrap()).unwrap();
        fs::write(at.path().join(file), text).unwrap();
    }
    (at, project)
}
fn read(at: &TempDir, file: &str) -> String {
    fs::read_to_string(at.path().join(file)).unwrap()
}
fn names(at: &TempDir, files: &[PathBuf]) -> Vec<String> {
    files.iter().map(|file| file.strip_prefix(at.path()).unwrap().to_string_lossy().replace('\\', "/")).collect()
}
fn rename(at: &TempDir, old: &str, new: &str) -> (PathBuf, PathBuf) {
    let (old, new) = (at.path().join(old), at.path().join(new));
    fs::rename(&old, &new).unwrap();
    (old, new)
}

#[test]
fn paths_follow_a_file() {
    let scene = "a=\"res://hero.png\"\nb=\"res://hero.png2\"\nc=\"res://my hero.png\"\nd='res://hero.png'";
    let (at, project) = game(&[
        ("a.tscn", scene),
        ("b.gd", "load(\"res://other.png\")"),
        ("hero.png", ""),
        ("hero.png.import", "source=\"res://hero.png\""),
        ("hero.png.uid", "x"),
    ]);
    let game = Game::of(&project).unwrap();
    assert_eq!(names(&at, &game.users_of(&at.path().join("hero.png"))), ["a.tscn"]);
    let (old, new) = rename(&at, "hero.png", "fox.png");
    let changes = game.moved(&old, &new);
    assert_eq!((names(&at, &changes.changed), changes.failed.len()), (vec!["a.tscn".into(), "fox.png.import".into()], 0));
    assert_eq!(read(&at, "a.tscn"), "a=\"res://fox.png\"\nb=\"res://hero.png2\"\nc=\"res://my hero.png\"\nd='res://fox.png'");
    assert_eq!((read(&at, "fox.png.import").as_str(), read(&at, "fox.png.uid").as_str()), ("source=\"res://fox.png\"", "x"));
}

#[test]
fn paths_follow_a_folder_and_not_its_namesakes() {
    let scene = |name: &str| format!("\"res://{name}/arm.png\"\n\"res://player.gd\"\n\"res://player 2/arm.png\"\n\"res://{name}\"\n");
    let (at, project) = game(&[("a.tscn", &scene("player")), ("player/arm.png", ""), ("player/own.tscn", "\"res://player/arm.png\"")]);
    let game = Game::of(&project).unwrap();
    assert_eq!(names(&at, &game.users_of(&at.path().join("player"))), ["a.tscn"]);
    let (old, new) = rename(&at, "player", "hero");
    assert_eq!(names(&at, &game.moved(&old, &new).changed), ["a.tscn", "hero/own.tscn"]);
    assert_eq!(read(&at, "a.tscn"), scene("hero"));
}

#[test]
fn a_file_that_cannot_be_changed_is_named() {
    let (at, project) = game(&[("a.tscn", "\"res://b.gd\""), ("locked.tscn", "\"res://b.gd\""), ("b.gd", "")]);
    fs::write(at.path().join("latin.txt"), b"\xe9 res://b.gd").unwrap();
    let locked = at.path().join("locked.tscn");
    let mut permissions = fs::metadata(&locked).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&locked, permissions.clone()).unwrap();
    let (old, new) = rename(&at, "b.gd", "c.gd");
    let changes = Game::of(&project).unwrap().moved(&old, &new);
    assert_eq!(names(&at, &changes.changed), ["a.tscn"]);
    let failed: Vec<PathBuf> = changes.failed.iter().map(|(file, _)| file.clone()).collect();
    assert_eq!(names(&at, &failed), ["latin.txt", "locked.tscn"]);
    assert_eq!(fs::read(at.path().join("latin.txt")).unwrap(), b"\xe9 res://b.gd");
    #[allow(clippy::permissions_set_readonly_false)] // Windows does not delete a file that is locked.
    permissions.set_readonly(false);
    fs::set_permissions(&locked, permissions).unwrap();
}

const HERO: &str = "[gd_scene format=3]\n\n[ext_resource type=\"Script\" path=\"res://hero.gd\" id=\"1\"]\n\n[node name=\"Hero\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\nspeed = 5.0\nnote = \"\nspeed = 1\n\"\n\n[node name=\"Arm\" type=\"Node2D\" parent=\".\"]\nspeed = 1.0\n";

/// A scene with the one of `HERO` placed in it twice, once with another script.
const LEVEL: &str = "[gd_scene format=3]\n\n[ext_resource type=\"PackedScene\" path=\"res://hero.tscn\" id=\"1\"]\n[ext_resource type=\"Script\" path=\"res://chest.gd\" id=\"2\"]\n\n[node name=\"Level\" type=\"Node\"]\n\n[node name=\"Hero\" parent=\".\" instance=ExtResource(\"1\")]\nspeed = 9.0\n\n[node name=\"Arm\" parent=\"Hero\" index=\"0\"]\nspeed = 2.0\n\n[node name=\"Chest\" parent=\".\" instance=ExtResource(\"1\")]\nscript = ExtResource(\"2\")\nspeed = 3.0\n\n[connection signal=\"hit\" from=\"Hero\" to=\"Hero\" method=\"_on_hit\"]\n[connection signal=\"hit\" from=\"Chest\" to=\"Chest\" method=\"_on_hit\"]\n";
/// A scene that begins as the one of `LEVEL`.
const NEXT: &str = "[gd_scene format=3]\n\n[ext_resource type=\"PackedScene\" path=\"res://level.tscn\" id=\"1\"]\n\n[node name=\"Next\" instance=ExtResource(\"1\")]\n\n[node name=\"Hero\" parent=\".\" index=\"0\"]\nspeed = 7.0\n";

#[test]
fn a_variable_is_renamed_where_its_script_is_also_in_placed_scenes() {
    let (at, project) = game(&[("hero.tscn", HERO), ("level.tscn", LEVEL), ("next.tscn", NEXT)]);
    let changes = Game::of(&project).unwrap().renamed(Named::Variable, &["res://hero.gd".into()], "speed", "pace");
    assert_eq!(
        (names(&at, &changes.changed), changes.failed.len()),
        (vec!["hero.tscn".into(), "level.tscn".into(), "next.tscn".into()], 0)
    );
    assert_eq!(read(&at, "hero.tscn"), HERO.replace("speed = 5.0", "pace = 5.0"));
    assert_eq!(read(&at, "level.tscn"), LEVEL.replace("speed = 9.0", "pace = 9.0"));
    assert_eq!(read(&at, "next.tscn"), NEXT.replace("speed", "pace"));
}

#[test]
fn a_function_is_renamed_in_the_calls_of_its_script() {
    let (at, project) = game(&[("hero.tscn", HERO), ("level.tscn", LEVEL)]);
    let game = Game::of(&project).unwrap();
    let changes = game.renamed(Named::Function, &["res://hero.gd".into()], "_on_hit", "_hurt");
    assert_eq!(names(&at, &changes.changed), ["level.tscn"]);
    assert_eq!(read(&at, "level.tscn"), LEVEL.replace("to=\"Hero\" method=\"_on_hit\"", "to=\"Hero\" method=\"_hurt\""));
    game.renamed_everywhere("_on_hit", "_open");
    assert!(read(&at, "level.tscn").contains("to=\"Chest\" method=\"_open\"") && read(&at, "level.tscn").contains("method=\"_hurt\""));
}

#[test]
fn scenes_placed_in_each_other_do_not_loop_and_damaged_ones_are_named() {
    let around = |other: &str| {
        format!(
            "[gd_scene format=3]\n\n[ext_resource type=\"PackedScene\" path=\"res://{other}.tscn\" id=\"1\"]\n\n[node name=\"A\" instance=ExtResource(\"1\")]\nspeed = 1.0\n"
        )
    };
    let (at, project) = game(&[("a.tscn", &around("b")), ("b.tscn", &around("a")), ("c.tscn", "[gd_scene]\n<<<<<<< ours\n")]);
    let changes = Game::of(&project).unwrap().renamed(Named::Variable, &["res://hero.gd".into()], "speed", "pace");
    assert_eq!((changes.changed.len(), changes.failed[0].0.as_path()), (0, at.path().join("c.tscn").as_path()));
    assert!(Path::new(&changes.failed[0].0).is_file());
}
