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
    assert!(preset_text(0, "Linux", "builds/linux/game.x86_64").contains("include_filter=\"*.inkjson\""));
}
#[test]
fn versions() {
    assert_eq!(template_version("4.7.2.stable.official.abcdef\n").as_deref(), Some("4.7.2.stable"));
    assert_eq!(template_version("4.7.stable.custom_build.5b4e").as_deref(), Some("4.7.stable"));
}
#[test]
fn each_platform_needs_its_pack() {
    assert_eq!(Pack::for_platform("Web"), Pack::Web);
    assert_eq!(Pack::for_platform("Android"), Pack::Android);
    assert_eq!(Pack::for_platform("Linux"), Pack::Desktop);
    assert_eq!(Pack::for_platform("Windows Desktop"), Pack::Desktop);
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
    let found = crate::project::repo::folder::godot_presets(&d);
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

#[test]
fn templates_of_another_engine_are_fetched_again() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("linux_release.x86_64"), "x").unwrap();
    assert!(!super::pack_in(d.path(), super::Pack::Desktop, "new"), "templates from before the id are old");
    std::fs::write(d.path().join("kiln-patches-desktop.txt"), "old\n").unwrap();
    assert!(!super::pack_in(d.path(), super::Pack::Desktop, "new"));
    std::fs::write(d.path().join("kiln-patches-desktop.txt"), "new\n").unwrap();
    assert!(super::pack_in(d.path(), super::Pack::Desktop, "new"));
    assert!(!super::pack_in(d.path(), super::Pack::Web, "new"));
    assert!(super::pack_in(d.path(), super::Pack::Desktop, ""), "a Kiln built outside git takes any");
}

#[test]
fn kiln_templates_unpack_without_writing_through_hard_links() {
    use std::io::Write;
    let d = std::env::temp_dir().join(format!("kiln-tpl-unpack-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("out/4.7.stable")).unwrap();
    std::fs::write(d.join("original"), "old").unwrap();
    std::fs::hard_link(d.join("original"), d.join("out/4.7.stable/version.txt")).unwrap();
    let mut z = zip::ZipWriter::new(std::fs::File::create(d.join("t.zip")).unwrap());
    z.start_file("4.7.stable/version.txt", zip::write::SimpleFileOptions::default()).unwrap();
    z.write_all(b"4.7.stable").unwrap();
    z.finish().unwrap();
    assert_eq!(super::unpack_kiln_templates(&d.join("t.zip"), &d.join("out")).unwrap(), 1);
    assert_eq!(std::fs::read_to_string(d.join("out/4.7.stable/version.txt")).unwrap(), "4.7.stable");
    assert_eq!(std::fs::read_to_string(d.join("original")).unwrap(), "old");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
#[ignore = "needs KILN_NET_DIR"]
fn net_kiln_templates_download_and_export_a_game_that_runs() {
    let d = std::path::PathBuf::from(std::env::var("KILN_NET_DIR").expect("KILN_NET_DIR"));
    let said = super::install_pack(super::Pack::Desktop, &|l| eprintln!("{l}"), &|_| {}).unwrap();
    eprintln!("{said}");
    let proj = d.join("game");
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::write(
        proj.join("game.kgame"),
        "config_version=5\n\n[application]\n\nconfig/name=\"Tpl\"\nrun/main_scene=\"res://main.tscn\"\n",
    )
    .unwrap();
    std::fs::write(proj.join("main.gd"), "extends Node\nfunc _ready():\n\tprint(\"TEMPLATE-RUNS\")\n\tget_tree().quit()\n").unwrap();
    std::fs::write(proj.join("main.tscn"), "[gd_scene load_steps=2 format=3]\n\n[ext_resource type=\"Script\" path=\"res://main.gd\" id=\"1\"]\n\n[node name=\"Main\" type=\"Node\"]\nscript = ExtResource(\"1\")\n").unwrap();
    for platform in ["Linux", "Windows Desktop"] {
        super::add_preset(&proj, platform).unwrap();
        let preset = crate::project::repo::folder::godot_presets(&proj).into_iter().find(|p| p.platform == platform).unwrap();
        let built = super::build(&proj, &preset, &serde_json::json!({}), &|l| eprintln!("{l}")).unwrap();
        eprintln!("BUILT {built:?}");
        if platform == "Linux" {
            let program = if built.is_dir() { built.join("Tpl.x86_64") } else { built };
            let out = std::process::Command::new(program).arg("--headless").output().unwrap();
            assert!(String::from_utf8_lossy(&out.stdout).contains("TEMPLATE-RUNS"), "{out:?}");
        }
    }
}
