use super::*;

#[test]
fn a_package_that_was_a_plugin_is_switched_off() {
    let game = tempfile::tempdir().unwrap();
    let g = game.path();
    let with = |list: &str| format!("[application]\n\nconfig/name=\"Test\"\n\n[editor_plugins]\n\nenabled=PackedStringArray({list})\n");
    std::fs::write(g.join("game.kgame"), with("\"res://addons/kiln_dialogue/plugin.cfg\", \"res://addons/mine/plugin.cfg\"")).unwrap();
    for dir in ["kiln_dialogue", "mine"] {
        std::fs::create_dir_all(g.join("addons").join(dir)).unwrap();
        std::fs::write(g.join("addons").join(dir).join("plugin.cfg"), "[plugin]\n").unwrap();
    }
    retire_plugin(g, "kiln_dialogue").unwrap();
    assert!(!g.join("addons/kiln_dialogue/plugin.cfg").exists() && g.join("addons/mine/plugin.cfg").exists());
    let text = std::fs::read_to_string(g.join("game.kgame")).unwrap();
    assert_eq!(text, with("\"res://addons/mine/plugin.cfg\""), "the game's own plugins stay on");
    retire_plugin(g, "kiln_dialogue").unwrap();
    assert_eq!(std::fs::read_to_string(g.join("game.kgame")).unwrap(), text);
}

#[test]
fn the_godot_version_gives_its_minor_and_numbers() {
    assert_eq!(minor_of("4.8"), "4.8");
    assert_eq!(minor_of("4.8.1"), "4.8");
    assert_eq!(minor_of("4.10.2"), "4.10");
    assert_eq!(numbers_of("4.10"), (4, 10));
    assert_eq!(templates_name(), format!("{VERSION}.stable"));
    assert!(VERSION.starts_with(minor()));
}

/// A game with these [application] settings and these files.
fn game_with(settings: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    let game = tempfile::tempdir().unwrap();
    std::fs::write(
        game.path().join(GAME_FILE),
        format!("config_version=5\n[application]\n{settings}\n[display]\nwindow/size/viewport_width=1280\n"),
    )
    .unwrap();
    for (name, text) in files {
        let file = game.path().join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    game
}

#[test]
fn the_main_scene_comes_from_the_settings_file() {
    let game = game_with("run/main_scene=\"res://scenes/main.tscn\"", &[]);
    assert_eq!(main_scene(game.path()).as_deref(), Some("res://scenes/main.tscn"));
}

#[test]
fn a_game_without_a_main_scene_gives_none() {
    for settings in ["", "run/main_scene=\"\"", "run/main_scene=\"uid://gone\""] {
        assert_eq!(main_scene(game_with(settings, &[]).path()), None, "{settings}");
    }
    assert_eq!(main_scene(Path::new("/no/such/game")), None);
}

#[test]
fn a_main_scene_written_as_a_uid_is_found_also_after_it_moves() {
    let menu = "[gd_scene format=3 uid=\"uid://menu1\"]\n\n[node name=\"Menu\" type=\"Control\"]\n";
    let user = "[gd_scene format=3 uid=\"uid://other\"]\n\n[ext_resource type=\"PackedScene\" uid=\"uid://menu1\" path=\"res://menus/menu.tscn\" id=\"1\"]\n";
    let game = game_with("run/main_scene=\"uid://menu1\"", &[("a.tscn", user), ("menus/menu.tscn", menu)]);
    assert_eq!(main_scene(game.path()).as_deref(), Some("res://menus/menu.tscn"));
    std::fs::rename(game.path().join("menus/menu.tscn"), game.path().join("menu.tscn")).unwrap();
    assert_eq!(main_scene(game.path()).as_deref(), Some("res://menu.tscn"));
}

#[test]
fn a_binary_main_scene_is_found_in_the_engines_list() {
    let id = 81_985_529_216_486_895u64;
    let game = game_with(&format!("run/main_scene=\"{}\"", uid_text(id)), &[("old.scn", "RSCC"), ("menus/menu.scn", "RSCC")]);
    let mut list = 2u32.to_le_bytes().to_vec();
    for path in ["res://old.scn", "res://menus/menu.scn"] {
        list.extend(id.to_le_bytes());
        list.extend((path.len() as u32).to_le_bytes());
        list.extend(path.as_bytes());
    }
    std::fs::create_dir(game.path().join(".godot")).unwrap();
    std::fs::write(game.path().join(".godot/uid_cache.bin"), &list).unwrap();
    assert_eq!(main_scene(game.path()).as_deref(), Some("res://menus/menu.scn"), "the last place counts");
}
