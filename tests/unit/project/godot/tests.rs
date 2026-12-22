use super::*;

#[test]
fn switch_a_plugin_on() {
    let game = tempfile::tempdir().unwrap();
    let g = game.path();
    std::fs::write(g.join("game.kgame"), "[application]\n\nconfig/name=\"Test\"\n").unwrap();
    assert!(!plugin_is_off(g, "kiln_dialogue"), "a plugin that is not in the game is not \"off\"");
    std::fs::create_dir_all(g.join("addons/kiln_dialogue")).unwrap();
    std::fs::write(g.join("addons/kiln_dialogue/plugin.cfg"), "[plugin]\n").unwrap();
    assert!(plugin_is_off(g, "kiln_dialogue"));
    assert!(enable_plugin(g, "kiln_dialogue"));
    assert!(!plugin_is_off(g, "kiln_dialogue"));
    let text = std::fs::read_to_string(g.join("game.kgame")).unwrap();
    assert!(text.contains("[editor_plugins]") && text.contains("res://addons/kiln_dialogue/plugin.cfg"));
    assert!(enable_plugin(g, "kiln_dialogue"), "switching on twice is fine");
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
