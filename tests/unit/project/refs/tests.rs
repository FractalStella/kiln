use super::*;

#[test]
fn paths_are_rewritten_on_whole_names_only() {
    let text: &str = "path=\"res://art/hero.png\"\nother=\"res://art/hero.png.import\"\nlike=\"res://art/hero.png2\"";
    let out: String = replace_path_in_text(text, "res://art/hero.png", "res://chars/hero.png", false);
    assert!(out.contains("path=\"res://chars/hero.png\""));
    assert!(out.contains("res://art/hero.png2"));
    assert!(out.contains("res://chars/hero.png.import"));
}

#[test]
fn a_folder_that_moves_leaves_its_namesakes_alone() {
    let dir: PathBuf = std::env::temp_dir().join(format!("kiln-refs-folder-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("player")).unwrap();
    std::fs::write(
        dir.join("a.tscn"),
        "\"res://player/arm.png\"\n\"res://player.gd\"\n\"res://player.tscn\"\n\"res://player 2/arm.png\"\n\"res://player\"\n",
    )
    .unwrap();
    std::fs::rename(dir.join("player"), dir.join("hero")).unwrap();
    assert_eq!(follow_move(&dir, &dir.join("player"), &dir.join("hero")).changed, 1);
    assert_eq!(
        std::fs::read_to_string(dir.join("a.tscn")).unwrap(),
        "\"res://hero/arm.png\"\n\"res://player.gd\"\n\"res://player.tscn\"\n\"res://player 2/arm.png\"\n\"res://hero\"\n"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn project_files_follow_a_rename_on_disk() {
    let dir: PathBuf = std::env::temp_dir().join(format!("kiln-refs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("scenes")).unwrap();
    std::fs::write(dir.join("scenes/a.tscn"), "[ext_resource path=\"res://old.gd\"]\n[connection signal=\"x\" method=\"on_hit\"]\n")
        .unwrap();
    assert_eq!(move_references(&dir, "res://old.gd", "res://new.gd", false), 1);
    assert_eq!(rename_method_in_scenes(&dir, "on_hit", "on_damage"), 1);
    let text: String = std::fs::read_to_string(dir.join("scenes/a.tscn")).unwrap();
    assert!(text.contains("res://new.gd") && text.contains("method=\"on_damage\""));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ini_values_are_read_and_written() {
    let text: &str = "config_version=5\n\n[application]\n\nconfig/name=\"X\"\n\n[rendering]\n\ntextures/streaming/enabled=false\n";
    assert_eq!(ini_get(text, "rendering", "textures/streaming/enabled").as_deref(), Some("false"));
    let changed: String = ini_set(text, "rendering", "textures/streaming/enabled", "true");
    assert_eq!(ini_get(&changed, "rendering", "textures/streaming/enabled").as_deref(), Some("true"));
    let added: String = ini_set(text, "rendering", "lights_and_shadows/contact_shadow/enabled", "true");
    assert!(ini_get(&added, "rendering", "lights_and_shadows/contact_shadow/enabled").is_some());
    let fresh: String = ini_set("config_version=5\n", "display", "window/size/viewport_width", "1920");
    assert_eq!(ini_get(&fresh, "display", "window/size/viewport_width").as_deref(), Some("1920"));
}

#[test]
fn renaming_an_export_rewrites_saved_values_only_on_nodes_with_that_script() {
    assert!(exports_var("@export var speed := 3.0\n", "speed"));
    assert!(exports_var("@export_range(0, 10)\nvar speed := 3\n", "speed"));
    assert!(!exports_var("var speed := 3\n", "speed"));
    assert!(!exports_var("@export var speedy := 3\n", "speed"));
    let d = std::env::temp_dir().join(format!("kiln-exprename-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(
        d.join("a.tscn"),
        "[gd_scene format=3]\n\n[ext_resource type=\"Script\" path=\"res://hero.gd\" id=\"1_a\"]\n\n[node name=\"Hero\" type=\"Node2D\"]\nscript = ExtResource(\"1_a\")\nspeed = 5.0\n\n[node name=\"Other\" type=\"Node2D\" parent=\".\"]\nspeed = 1.0\n",
    )
    .unwrap();
    assert_eq!(rename_property_in_scenes(&d, &["res://hero.gd".into()], "speed", "pace"), 1);
    let text = std::fs::read_to_string(d.join("a.tscn")).unwrap();
    assert!(text.contains("pace = 5.0") && text.contains("speed = 1.0"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn renaming_a_method_in_one_script_updates_only_its_own_connections() {
    let dir = std::env::temp_dir().join(format!("kiln-rename-method-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let scene = "[gd_scene format=3]\n\n[ext_resource type=\"Script\" path=\"res://door.gd\" id=\"1\"]\n[ext_resource type=\"Script\" path=\"res://chest.gd\" id=\"2\"]\n\n[node name=\"Level\" type=\"Node2D\"]\n\n[node name=\"Door\" type=\"Area2D\" parent=\".\"]\nscript = ExtResource(\"1\")\n\n[node name=\"Chest\" type=\"Area2D\" parent=\".\"]\nscript = ExtResource(\"2\")\n\n[connection signal=\"body_entered\" from=\"Door\" to=\"Door\" method=\"_on_body_entered\"]\n[connection signal=\"body_entered\" from=\"Chest\" to=\"Chest\" method=\"_on_body_entered\"]\n";
    std::fs::write(dir.join("level.tscn"), scene).unwrap();
    assert_eq!(rename_method_for_script(&dir, "res://door.gd", "_on_body_entered", "_on_door_entered"), 1);
    let after = std::fs::read_to_string(dir.join("level.tscn")).unwrap();
    assert!(after.contains("to=\"Door\" method=\"_on_door_entered\""), "{after}");
    assert!(after.contains("to=\"Chest\" method=\"_on_body_entered\""), "{after}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_moved_ember_script_takes_its_gdscript_ids_and_references_along() {
    let dir = std::env::temp_dir().join(format!("kiln-follow-move-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("hero.kn"), "").unwrap();
    std::fs::write(dir.join("door.gd"), "extends Node\n# kiln-generated-from: door.kn\n").unwrap();
    std::fs::write(dir.join("door.gd.uid"), "uid://a").unwrap();
    std::fs::write(dir.join("level.tscn"), "path=\"res://door.gd\"\n").unwrap();
    let done = follow_move(&dir, &dir.join("door.kn"), &dir.join("hero.kn"));
    assert_eq!(done, Followed { changed: 1, generated: Some((dir.join("door.gd"), dir.join("hero.gd"))) });
    assert!(std::fs::read_to_string(dir.join("hero.gd")).unwrap().ends_with("from: hero.kn\n"));
    assert!(dir.join("hero.gd.uid").is_file());
    assert_eq!(std::fs::read_to_string(dir.join("level.tscn")).unwrap(), "path=\"res://hero.gd\"\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_renamed_twice_in_a_row_is_followed_in_that_order() {
    let dir = std::env::temp_dir().join(format!("kiln-follow-later-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.gd"), "extends Node\n").unwrap();
    std::fs::write(dir.join("level.tscn"), "path=\"res://a.gd\"\n").unwrap();
    for (from, to) in [("a.gd", "b.gd"), ("b.gd", "c.gd")] {
        std::fs::rename(dir.join(from), dir.join(to)).unwrap();
        assert_eq!(follow_move_later(&dir, &dir.join(from), &dir.join(to)), None);
    }
    crate::auto_export::wait();
    assert_eq!(std::fs::read_to_string(dir.join("level.tscn")).unwrap(), "path=\"res://c.gd\"\n");
    let _ = std::fs::remove_dir_all(&dir);
}
