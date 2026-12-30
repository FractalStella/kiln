//! Tests of finding a game, its settings and the scene it starts with.

use std::fs;
use std::path::Path;

use kiln_game::game::{FILE, GODOT_FILE, HEADER, adopt, godot_games_in};
use kiln_game::{Error, Game};
use kiln_godot_files::ids::id_text;
use kiln_project::project::Project;
use tempfile::TempDir;

fn write(folder: &Path, file: &str, text: impl AsRef<[u8]>) {
    let path = folder.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}
fn project() -> (TempDir, Project) {
    let at = tempfile::tempdir().unwrap();
    let project = Project::create(at.path(), "Moss").unwrap();
    (at, project)
}

#[test]
fn a_project_has_one_game() {
    let (at, project) = project();
    assert!(Game::of(&project).is_none());
    for folder in [".hidden", "builds/web", "a/b/too deep"] {
        write(at.path(), &format!("{folder}/{FILE}"), "");
    }
    assert!(Game::of(&project).is_none(), "{:?}", Game::of(&project));
    write(at.path(), &format!("a/game/{FILE}"), "");
    assert_eq!(Game::of(&project).unwrap().folder, at.path().join("a/game"));
    write(at.path(), &format!("z/{FILE}"), "");
    assert_eq!(Game::of(&project).unwrap().folder, at.path().join("z"), "the nearest one");
    write(at.path(), FILE, "");
    assert_eq!(Game::of(&project).unwrap().folder, at.path());
}

#[test]
fn settings_change_and_a_damaged_file_stays() {
    let (at, project) = project();
    write(at.path(), &format!("game/{FILE}"), "config_version=5\n\n[application]\n\nconfig/name=\"My game\"\n");
    let game = Game::of(&project).unwrap();
    assert_eq!(game.name(), "My game");
    assert_eq!(game.change_settings(|_| {}), Ok(false));
    assert_eq!(game.change_settings(|settings| settings.set("application/config/name", "Fern")), Ok(true));
    let file = game.folder.join(FILE);
    let text = format!("{HEADER}\n\nconfig_version=5\n\n[application]\n\nconfig/name=\"Fern\"\n");
    assert_eq!(fs::read_to_string(&file).unwrap(), text);
    fs::write(&file, "[a]\n<<<<<<< ours\n").unwrap();
    assert!(matches!(game.change_settings(|settings| settings.set("a/b", 1)), Err(Error::Damaged(_, _))));
    assert_eq!((fs::read_to_string(&file).unwrap().as_str(), game.name().as_str()), ("[a]\n<<<<<<< ours\n", "game"));
}

#[test]
fn a_godot_game_becomes_a_kiln_game() {
    let at = tempfile::tempdir().unwrap();
    write(at.path(), "game/project.godot", "; Engine configuration file.\n; It's best edited using the editor.\n\nconfig_version=5\n");
    let folder = godot_games_in(at.path()).remove(0);
    adopt(&folder).unwrap();
    assert_eq!(fs::read_to_string(folder.join(FILE)).unwrap(), format!("{HEADER}\n\nconfig_version=5\n"));
    assert!(!folder.join(GODOT_FILE).exists());
    write(&folder, GODOT_FILE, "other");
    adopt(&folder).unwrap();
    assert!(folder.join(GODOT_FILE).exists(), "a Kiln game stays as it is");
}

#[test]
fn the_main_scene_is_found_by_path_and_by_id() {
    let (at, project) = project();
    write(at.path(), FILE, "[application]\n\nrun/main_scene=\"res://a.tscn\"\n");
    let game = Game::of(&project).unwrap();
    assert_eq!(game.main_scene(), Ok(Some("res://a.tscn".into())));
    game.change_settings(|settings| settings.set("application/run/main_scene", id_text(77).as_str())).unwrap();
    assert_eq!(game.main_scene(), Ok(None));
    // The engine's own list, for a scene that is saved as bytes.
    write(at.path(), "levels/b.scn", [1]);
    let mut list = vec![0; 4];
    for (number, path) in [(77_u64, "res://gone.scn"), (5, "res://a.scn"), (77, "res://levels/b.scn")] {
        list.extend(number.to_le_bytes());
        list.extend((path.len() as u32).to_le_bytes());
        list.extend(path.as_bytes());
    }
    write(at.path(), ".godot/uid_cache.bin", &list);
    assert_eq!(game.main_scene(), Ok(Some("res://levels/b.scn".into())));
    write(at.path(), "levels/c.tscn", format!("[gd_scene format=3 uid=\"{}\"]\n", id_text(77)));
    assert_eq!(game.main_scene(), Ok(Some("res://levels/c.tscn".into())));
    game.change_settings(|settings| settings.remove("application/run/main_scene")).unwrap();
    assert_eq!(game.main_scene(), Ok(None));
}

#[test]
fn paths_stay_in_the_game() {
    let (at, project) = project();
    write(at.path(), FILE, "");
    let game = Game::of(&project).unwrap();
    for file in ["art/target/a.tscn", "builds/b.tscn", ".godot/c.tscn"] {
        write(at.path(), file, "");
    }
    assert_eq!(game.files(&["tscn"]), [at.path().join("art/target/a.tscn")]);
    assert_eq!(game.res_path(&at.path().join("art").join("hero.png")), "res://art/hero.png");
    assert_eq!(game.file_of("res://art/hero.png"), Some(at.path().join("art/hero.png")));
    for bad in ["res://../out", "art/hero.png", "res:///etc/passwd", "res://C:/x"] {
        assert_eq!(game.file_of(bad), None, "{bad}");
    }
}

#[test]
fn a_game_made_in_stock_godot_has_a_name_too() {
    let at = tempfile::tempdir().unwrap();
    assert_eq!(kiln_game::game::name_in(at.path()), None);
    for (file, name) in [("project.godot", "Stock"), ("game.kgame", "Kiln's")] {
        fs::write(at.path().join(file), format!("[application]\n\nconfig/name=\"{name}\"\n")).unwrap();
        assert_eq!(kiln_game::game::name_in(at.path()).as_deref(), Some(name), "{file} counts before the ones above");
    }
    fs::write(at.path().join("game.kgame"), "[application]\n\nconfig/name=\" \"\n").unwrap();
    assert_eq!(kiln_game::game::name_in(at.path()), None);
}
