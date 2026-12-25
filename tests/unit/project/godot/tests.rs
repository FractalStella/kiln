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
