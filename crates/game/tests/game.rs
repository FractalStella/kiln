//! Tests of finding a game, its settings, its scenes and new resources.

use std::fs;
use std::path::Path;

use kiln_game::game::{FILE, GODOT_FILE, HEADER, adopt, godot_game_in};
use kiln_game::ids::id_text;
use kiln_game::resource::Resource;
use kiln_game::scene::{NodeScript, Scene};
use kiln_game::text::Text;
use kiln_game::value::Value;
use kiln_game::{Error, Game};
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
    let folder = godot_game_in(at.path()).unwrap();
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
fn a_scene_gives_its_nodes_and_calls() {
    let text = "[gd_scene format=3]\n\n[ext_resource type=\"Script\" path=\"res://hero.gd\" id=\"1\"]\n[ext_resource type=\"PackedScene\" path=\"res://arm.tscn\" id=\"2\"]\n\n[node name=\"Hero\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\nnote = \"\n[node name=\\\"Fake\\\"]\n\"\n\n[node name=\"Arm\" parent=\".\" instance=ExtResource(\"2\")]\nunique_name_in_owner = true\n\n[node name=\"Hand\" type=\"Node\" parent=\"Arm\"]\nscript = null\n\n[connection signal=\"hit\" from=\"Arm\" to=\".\" method=\"_on_hit\"]\n";
    let scene = Scene::of(&Text::read(text).unwrap());
    let paths: Vec<&str> = scene.nodes.iter().map(|node| node.path.as_str()).collect();
    assert_eq!(paths, [".", "Arm", "Arm/Hand"]);
    assert_eq!((scene.nodes[0].class.as_str(), &scene.nodes[0].script), ("Node2D", &NodeScript::File("res://hero.gd".into())));
    assert_eq!((scene.nodes[1].scene.as_deref(), scene.nodes[1].is_unique), (Some("res://arm.tscn"), true));
    assert_eq!((&scene.nodes[1].script, &scene.nodes[2].script), (&NodeScript::NotSaid, &NodeScript::NoFile));
    assert_eq!((scene.connections[0].to.as_str(), scene.connections[0].method.as_str()), (".", "_on_hit"));
}

#[test]
fn a_new_resource_opens_again() {
    let mut resource = Resource::new("res://addons/kiln_scenes");
    let picture = resource.file("Texture2D", "res://a \"b\".png");
    assert_eq!((resource.file("Texture2D", "res://a \"b\".png"), resource.file("Texture2D", "").0.as_str()), (picture.clone(), "null"));
    let one = resource.part("step", "step.gd", &[("picture", picture), ("time", 1.0.into())]);
    let two = resource.part("step", "step.gd", &[("says", "hi\n\"you\"".into())]);
    assert_ne!(one, two);
    let steps = resource.list("step.gd", &[one, two]);
    let text = resource.finish("SceneList", "list.gd", &[("steps", steps), ("tint", Value::of("Color", &[1.0, 0.0, 0.5, 1.0]))]);
    let read = Text::read(&text).unwrap();
    assert!(
        text.starts_with("[gd_resource type=\"Resource\" script_class=\"SceneList\" load_steps=6 format=3]\n\n[ext_resource "),
        "{text}"
    );
    let names: Vec<&str> = read.sections.iter().map(|section| section.name.as_str()).collect();
    assert_eq!(names[1..], ["gd_resource", "ext_resource", "ext_resource", "ext_resource", "sub_resource", "sub_resource", "resource"]);
    assert_eq!(read.sections[6].get("says").unwrap().text().unwrap(), "hi\n\"you\"");
    assert_eq!(read.sections[7].get("steps").unwrap().0, "Array[ExtResource(\"e2\")]([SubResource(\"step\"), SubResource(\"step_2\")])");
    assert_eq!(read.sections[7].get("tint").unwrap().0, "Color(1.0, 0.0, 0.5, 1.0)");
}
