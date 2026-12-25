use super::*;
fn project(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kiln-plug-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("game.kgame"), "config_version=5\n[application]\nconfig/name=\"x\"\n").unwrap();
    d
}
#[test]
fn ids_are_checked() {
    assert!(
        valid_id("my_plugin2")
            && !valid_id("My")
            && !valid_id("2x")
            && !valid_id("")
            && !valid_id("a-b")
            && !valid_id("kiln_save")
            && !valid_id("kiln_mine")
            && !valid_id("save")
    );
    assert_eq!(class_of("my_plugin"), "MyPlugin");
}
#[test]
fn a_new_plugin_starts_off_and_switches_on_and_off() {
    let d = project("flow");
    let class = scaffold(&d, "sparkle", "Sparkle").unwrap();
    assert_eq!(class, "PluginSparkle");
    assert!(d.join("addons/sparkle/sparkle.gd").is_file());
    assert!(scaffold(&d, "sparkle", "x").is_err());
    let p = scan(&d);
    assert_eq!(p.len(), 1);
    assert!(!p[0].enabled && p[0].name == "Sparkle");
    set_enabled(&d, "sparkle", true).unwrap();
    assert!(scan(&d)[0].enabled);
    let t = std::fs::read_to_string(d.join("game.kgame")).unwrap();
    assert!(t.contains("PluginSparkle=\"*res://addons/sparkle/sparkle.gd\""));
    set_enabled(&d, "sparkle", false).unwrap();
    assert!(!scan(&d)[0].enabled);
    assert!(!std::fs::read_to_string(d.join("game.kgame")).unwrap().contains("PluginSparkle"));
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn a_plugin_that_needs_a_kit_brings_it() {
    let d = project("req");
    std::fs::create_dir_all(d.join("addons/shopper")).unwrap();
    std::fs::write(d.join("addons/shopper/kiln_plugin.json"), r#"{"id":"shopper","requires":["inventory"],"autoload":{"Shopper":"s.gd"}}"#)
        .unwrap();
    std::fs::write(d.join("addons/shopper/s.gd"), "extends Node\n").unwrap();
    set_enabled(&d, "shopper", true).unwrap();
    // Inventory saves through KilnSave only when it is there, so it does not bring Save along.
    assert!(d.join("addons/kiln_inventory/inventory.gd").is_file());
    let _ = std::fs::remove_dir_all(&d);
}
