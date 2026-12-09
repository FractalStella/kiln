use super::*;
fn project(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kiln-lean-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
#[test]
fn globs_match_like_the_exporter() {
    assert!(crate::util::text::wildcard("builds/*", "builds/linux/game.x86_64"));
    assert!(crate::util::text::wildcard("*.kn", "scripts/a.kn"));
    assert!(!crate::util::text::wildcard("*.kn", "scripts/a.gd"));
    assert!(crate::util::text::wildcard("*_optimised/*", "cg_optimised/a.png"));
    assert!(crate::util::text::wildcard("kiln/i18n/*.csv", "kiln/i18n/es.csv"));
    assert!(!crate::util::text::wildcard("kiln/i18n/*.csv", "kiln/i18n/es.po"));
}
#[test]
fn editor_files_are_left_out_and_game_files_stay() {
    let p: Vec<String> = EDITOR_ONLY.iter().map(|s| s.to_string()).collect();
    for f in ["kiln/stage.json", "notes.md", "scripts/a.kn", "scripts/a.gd.bak", "kiln/i18n/es.csv", "kiln/i18n/_notes.json"] {
        assert!(left_out(&p, f), "{f}");
    }
    for f in ["scenes/main.tscn", "scripts/a.gd", "kiln/i18n/es.po", "kiln/items.json", "addons/kiln_save/save.gd"] {
        assert!(!left_out(&p, f), "{f}");
    }
}
#[test]
fn presets_get_the_filter_and_user_entries_survive_twice() {
    let d = project("apply");
    std::fs::write(
        d.join("export_presets.cfg"),
        "[preset.0]\n\nname=\"Linux\"\nexclude_filter=\"builds/*, secret/*\"\nexport_path=\"x\"\n",
    )
    .unwrap();
    assert_eq!(apply(&d).unwrap(), 1);
    let t = std::fs::read_to_string(d.join("export_presets.cfg")).unwrap();
    assert!(t.contains("secret/*") && t.contains("*.kn") && t.contains("kiln/stage.json") && t.contains("export_path=\"x\""));
    assert_eq!(t.matches("builds/*").count(), 1);
    assert_eq!(apply(&d).unwrap(), 0);
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn disabled_plugins_are_left_out_of_the_export() {
    let d = project("plug");
    std::fs::create_dir_all(d.join("addons/mine")).unwrap();
    std::fs::write(d.join("addons/mine/kiln_plugin.json"), r#"{"id":"mine","name":"Mine","autoload":{"Mine":"mine.gd"}}"#).unwrap();
    std::fs::write(d.join("addons/mine/mine.gd"), "extends Node\n").unwrap();
    std::fs::write(d.join("project.godot"), "config_version=5\n").unwrap();
    std::fs::write(d.join("export_presets.cfg"), "[preset.0]\nexclude_filter=\"\"\n").unwrap();
    apply(&d).unwrap();
    assert!(std::fs::read_to_string(d.join("export_presets.cfg")).unwrap().contains("addons/mine/*"));
    super::super::plugins::set_enabled(&d, "mine", true).unwrap();
    apply(&d).unwrap();
    assert!(!std::fs::read_to_string(d.join("export_presets.cfg")).unwrap().contains("addons/mine/*"));
    let r = report(&d);
    assert!(r.plugins.iter().any(|p| p.0 == "Mine" && p.1));
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn a_new_project_exports_almost_nothing() {
    let d = project("blank");
    std::fs::write(d.join("project.godot"), "config_version=5\n[application]\nconfig/name=\"x\"\n").unwrap();
    std::fs::create_dir_all(d.join("scenes")).unwrap();
    std::fs::write(d.join("scenes/main.tscn"), "[gd_scene format=3]\n[node name=\"Main\" type=\"Node2D\"]\n").unwrap();
    std::fs::create_dir_all(d.join("kiln")).unwrap();
    std::fs::write(d.join("kiln/stage.json"), "{}".repeat(5000)).unwrap();
    std::fs::write(d.join("notes.md"), "hello").unwrap();
    let r = report(&d);
    assert!(r.kept < 400 && r.left > 9000, "{r:?}");
    assert!(r.plugins.is_empty());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn exports_always_include_plain_data_files() {
    let dir = std::env::temp_dir().join(format!("kiln-lean-include-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("export_presets.cfg"), "[preset.0]\n\nname=\"Linux\"\ninclude_filter=\"levels/*.dat\"\nexclude_filter=\"\"\n")
        .unwrap();
    apply(&dir).unwrap();
    let text = std::fs::read_to_string(dir.join("export_presets.cfg")).unwrap();
    assert!(text.contains("include_filter=\"levels/*.dat, *.json, *.txt, *.kdlg\""), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}
