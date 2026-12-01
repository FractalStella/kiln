use super::*;
#[test]
fn close_template_sets_are_reused() {
    let d = std::env::temp_dir().join(format!("kiln-tpl-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("4.7.2.stable")).unwrap();
    std::fs::write(d.join("4.7.2.stable/linux_release.x86_64"), b"x").unwrap();
    assert!(!adopt_in(&d, "4.8.stable"));
    assert!(adopt_in(&d, "4.7.stable"));
    assert!(has_templates(&d.join("4.7.stable")));
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn template_folders_can_be_linked_without_symlinks() {
    let d = std::env::temp_dir().join(format!("kiln-link-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("a/sub")).unwrap();
    std::fs::write(d.join("a/linux_release.x86_64"), b"x").unwrap();
    std::fs::write(d.join("a/sub/f"), b"y").unwrap();
    link_tree(&d.join("a"), &d.join("b")).unwrap();
    assert!(has_templates(&d.join("b")) && d.join("b/sub/f").is_file());
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn debug_and_pack_modes_pick_the_godot_flag() {
    assert_eq!(export_args(false, ""), "--export-release");
    assert_eq!(export_args(true, ""), "--export-debug");
    assert_eq!(export_args(true, "pck"), "--export-pack");
    assert_eq!(export_args(false, "zip"), "--export-pack");
}
#[test]
fn presets_pack_dialogue_files() {
    assert!(preset_text(0, "Linux", "builds/linux/game.x86_64").contains("include_filter=\"*.kdlg\""));
}
#[test]
fn versions_and_urls() {
    assert_eq!(template_version("4.7.2.stable.official.abcdef\n").as_deref(), Some("4.7.2.stable"));
    assert_eq!(template_version("4.7.stable.custom_build.5b4e").as_deref(), Some("4.7.stable"));
    assert_eq!(
        template_url("4.7.2.stable").unwrap(),
        "https://github.com/godotengine/godot-builds/releases/download/4.7.2-stable/Godot_v4.7.2-stable_export_templates.tpz"
    );
    assert_eq!(
        template_url("4.7.stable").unwrap(),
        "https://github.com/godotengine/godot-builds/releases/download/4.7-stable/Godot_v4.7-stable_export_templates.tpz"
    );
}
#[test]
fn presets_are_added_once_and_numbered() {
    let d = std::env::temp_dir().join(format!("kiln-exp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    add_preset(&d, "Linux").unwrap();
    add_preset(&d, "Web").unwrap();
    assert!(add_preset(&d, "Web").is_err());
    let t = std::fs::read_to_string(d.join("export_presets.cfg")).unwrap();
    assert!(t.contains("[preset.0]") && t.contains("[preset.1]") && t.contains("[preset.1.options]") && t.contains("platform=\"Web\""));
    let found = crate::tabs::projects::core::godot_presets(&d);
    assert_eq!(found.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), vec!["Linux", "Web"]);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn bundled_templates_are_linked_into_the_godot_templates_folder() {
    let d = std::env::temp_dir().join(format!("kiln-bundled-tpl-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let bundled = d.join("engine/templates/4.8.beta");
    std::fs::create_dir_all(&bundled).unwrap();
    std::fs::write(bundled.join("version.txt"), "4.8.beta").unwrap();
    std::fs::write(bundled.join("linux_release.x86_64"), "x").unwrap();
    let want = d.join("godot/export_templates/4.8.beta");
    assert!(adopt_bundled(&bundled, &want));
    assert!(want.join("linux_release.x86_64").is_file());
    assert!(adopt_bundled(&bundled, &want));
    let _ = std::fs::remove_dir_all(&d);
}
