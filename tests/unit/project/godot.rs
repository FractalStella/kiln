use super::*;

#[test]
fn switch_a_plugin_on() {
    let game = tempfile::tempdir().unwrap();
    let g = game.path();
    std::fs::write(g.join("project.godot"), "[application]\n\nconfig/name=\"Test\"\n").unwrap();
    assert!(!plugin_is_off(g, "kiln_dialogue"), "a plugin that is not in the game is not \"off\"");
    std::fs::create_dir_all(g.join("addons/kiln_dialogue")).unwrap();
    std::fs::write(g.join("addons/kiln_dialogue/plugin.cfg"), "[plugin]\n").unwrap();
    assert!(plugin_is_off(g, "kiln_dialogue"));
    assert!(enable_plugin(g, "kiln_dialogue"));
    assert!(!plugin_is_off(g, "kiln_dialogue"));
    let text = std::fs::read_to_string(g.join("project.godot")).unwrap();
    assert!(text.contains("[editor_plugins]") && text.contains("res://addons/kiln_dialogue/plugin.cfg"));
    assert!(enable_plugin(g, "kiln_dialogue"), "switching on twice is fine");
    assert_eq!(std::fs::read_to_string(g.join("project.godot")).unwrap(), text);
}
