use super::*;
#[test]
fn autoload_editing() {
    let t = "config_version=5\n\n[application]\n\nconfig/name=\"X\"\n\n[display]\n\nwindow/size/viewport_width=640\n";
    let a = set_autoloads(t, &[("KilnSave".into(), "res://addons/kiln_save/save.gd".into())], &[]);
    assert!(a.contains("[autoload]\n\nKilnSave=\"*res://addons/kiln_save/save.gd\""), "{a}");
    let b = set_autoloads(
        &a,
        &[
            ("KilnNarration".into(), "res://addons/kiln_narration/narration.gd".into()),
            ("KilnSave".into(), "res://addons/kiln_save/save.gd".into()),
        ],
        &[],
    );
    assert_eq!(b.matches("KilnSave=").count(), 1);
    assert!(b.contains("KilnNarration="));
    let c = set_autoloads(&b, &[], &["KilnNarration".into()]);
    assert!(!c.contains("KilnNarration") && c.contains("KilnSave"));
    assert!(c.contains("[display]") && c.contains("window/size/viewport_width=640"));
}
#[test]
fn install_and_state() {
    let d = std::env::temp_dir().join(format!("kiln-kit-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("game.kgame"), "config_version=5\n\n[application]\n\nconfig/name=\"T\"\n").unwrap();
    let sel: HashSet<&'static str> = ["maps"].into_iter().collect();
    assert!(with_deps(&sel).contains("save") && with_deps(&sel).contains("narration") && with_deps(&sel).contains("events"));
    install_kits(&d, &sel).unwrap();
    assert!(d.join("addons/kiln_maps/maps.gd").is_file() && d.join("addons/kiln_save/save.gd").is_file());
    assert_eq!(kit_state(&d, "maps"), "Installed");
    assert_eq!(kit_state(&d, "gallery"), "Not installed");
    let pg = std::fs::read_to_string(d.join("game.kgame")).unwrap();
    assert!(pg.contains("KilnMaps=\"*res://addons/kiln_maps/maps.gd\"") && pg.contains("KilnEvents="));
    std::fs::write(d.join("addons/kiln_maps/maps.gd"), "x").unwrap();
    forget_kit_states();
    assert_eq!(kit_state(&d, "maps"), "Update available");
    // A newer Kiln's package with one more file.
    let manifest = d.join("addons/kiln_maps/kiln_plugin.json");
    let kept = std::fs::read(&manifest).unwrap();
    std::fs::remove_file(&manifest).unwrap();
    forget_kit_states();
    assert_eq!(kit_state(&d, "maps"), "Update available");
    std::fs::write(&manifest, kept).unwrap();
    remove_kit(&d, "maps").unwrap();
    assert!(!d.join("addons/kiln_maps/maps.gd").exists());
    assert!(!std::fs::read_to_string(d.join("game.kgame")).unwrap().contains("KilnMaps"));
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn ledger_finds_problems() {
    let d = std::env::temp_dir().join(format!("kiln-ledger-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("events")).unwrap();
    std::fs::write(
        d.join("events/a.json"),
        r#"{"pages":[{"commands":[{"c":"if","then":[{"c":"unlock","moment":"cg1"}]},{"c":"unlock","moment":"ghost"}]}]}"#,
    )
    .unwrap();
    let moments = vec![json!({"id": "cg1", "title": "One", "tags": ["x"]}), json!({"id": "cg2", "title": "Two"})];
    let (rows, problems) = build_ledger(&d, &moments);
    assert_eq!(rows[0].3.len(), 1);
    assert!(problems.iter().any(|p| p.contains("ghost")) && problems.iter().any(|p| p.contains("'cg2' is never unlocked")), "{problems:?}");
    // A story passes the id on to the script that unlocks it.
    std::fs::write(d.join("cg.ember"), "void open(string name) => KilnGallery.unlock(name);").unwrap();
    std::fs::write(d.join("story.inkjson"), r#"["ev", "str", "^cg2", "/str", "x()"]"#).unwrap();
    let (rows, problems) = build_ledger(&d, &moments);
    assert_eq!(rows[1].3, ["res://story.inkjson"]);
    assert!(!problems.iter().any(|p| p.contains("'cg2'")), "{problems:?}");
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn patch_is_the_difference() {
    let d = std::env::temp_dir().join(format!("kiln-patch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let (a, b) = (d.join("a"), d.join("b"));
    std::fs::create_dir_all(a.join("x")).unwrap();
    std::fs::create_dir_all(b.join("x")).unwrap();
    std::fs::write(a.join("same.txt"), "1").unwrap();
    std::fs::write(b.join("same.txt"), "1").unwrap();
    std::fs::write(a.join("x/c.png"), "mosaic").unwrap();
    std::fs::write(b.join("x/c.png"), "clear").unwrap();
    std::fs::write(b.join("x/new.png"), "n").unwrap();
    let mut f = patch_files(&a, &b);
    f.sort();
    assert_eq!(f, vec![PathBuf::from("x/c.png"), PathBuf::from("x/new.png")]);
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn steam_numbers_are_checked_before_a_build() {
    assert_eq!(steam_of(&json!({"steam_app": " "})).unwrap(), None);
    let own = steam_of(&json!({"steam_app": " 480 ", "steam_depot": "490"})).unwrap();
    assert_eq!(own, Some(("480".to_string(), "490".to_string())));
    let first = steam_of(&json!({"steam_app": "480"})).unwrap();
    assert_eq!(first, Some(("480".to_string(), "481".to_string())), "the first depot");
    assert!(steam_of(&json!({"steam_app": "my game"})).is_err());
}
#[test]
fn plugin_commands_name_a_real_kit_and_only_show_with_it() {
    for c in ["battle", "shop", "inventory", "quest", "relation", "advance_time", "set_time", "cutscene"] {
        let k = command_kit(c).unwrap();
        assert!(KITS.iter().any(|x| x.0 == k), "{c}");
        assert!(CMDS.iter().any(|x| x.0 == c), "{c}");
    }
    assert!(command_kit("text").is_none());
    let d = std::env::temp_dir().join(format!("kiln-have-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("game.kgame"), "config_version=5\n").unwrap();
    assert!(installed_kits(&d).is_empty());
    let mut sel = HashSet::new();
    sel.insert("cutscene");
    install_kits(&d, &sel).unwrap();
    let have = installed_kits(&d);
    assert!(have.contains(&"cutscene".to_string()) && have.contains(&"save".to_string()) && !have.contains(&"inventory".to_string()));
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn every_kit_script_in_the_assets_is_installed_by_some_kit() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("godot/addons");
    for pkg in std::fs::read_dir(&root).unwrap().flatten().filter(|e| e.path().is_dir()) {
        let dir = pkg.file_name().to_string_lossy().into_owned();
        for entry in std::fs::read_dir(pkg.path()).unwrap().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".gd") {
                assert!(
                    KIT_FILES.iter().any(|f| f.name == name && kit_dir(std::path::Path::new(""), f.kit).ends_with(&dir)),
                    "{dir}/{name} is never installed"
                );
            }
        }
    }
}
#[test]
fn every_kit_file_has_a_kit() {
    for f in KIT_FILES.iter() {
        assert!(KITS.iter().any(|k| k.0 == f.kit), "{}", f.name);
    }
    for (_, _, _, deps, _) in KITS.iter() {
        for d in *deps {
            assert!(KITS.iter().any(|k| k.0 == *d), "{d}");
        }
    }
}

#[test]
fn every_command_the_kit_runs_can_be_added_in_the_editor() {
    let kit = include_str!("../../../../../../../../godot/addons/kiln_events/events.gd");
    let from = kit.find("func _exec(").unwrap();
    let body = &kit[from..];
    let body = &body[..body.find("\nfunc ").unwrap()];
    let mut missing = vec![];
    for line in body.lines() {
        let Some(arm) = line.strip_prefix("\t\t\t\"") else { continue };
        let Some(end) = arm.rfind("\":") else { continue };
        for name in arm[..end].split("\", \"") {
            if !CMDS.iter().any(|c| c.0 == name) {
                missing.push(name.to_string());
            }
        }
    }
    assert!(missing.is_empty(), "the editor cannot add: {missing:?}");
}

#[test]
fn several_conditions_keep_what_was_there() {
    let one = serde_json::json!({"switch": ["door", true]});
    assert_eq!(parts_of(&one), vec![one.clone()]);
    assert_eq!(parts_of(&serde_json::json!({"any": [one.clone(), one.clone()]})).len(), 2);
    assert!(parts_of(&serde_json::Value::Null).is_empty());
}

#[test]
fn a_patch_finds_its_base_profile_and_cannot_loop() {
    let project = std::env::temp_dir().join(format!("kiln-base-profile-{}", std::process::id()));
    std::fs::create_dir_all(project.join("kiln")).unwrap();
    std::fs::write(project.join("kiln/fire.json"), r#"[{"name": "Full", "patch_from": "Full", "version": "1"}]"#).unwrap();
    let base = base_profile(&project, "Full").unwrap();
    assert_eq!((base["version"].as_str(), base.get("patch_from")), (Some("1"), None));
    assert!(format!("{:#}", base_profile(&project, "Gone").unwrap_err()).contains("Gone"));
    let _ = std::fs::remove_dir_all(&project);
}

#[test]
fn installed_kit_nobody_uses_is_flagged_until_a_script_or_event_uses_it() {
    let d = std::env::temp_dir().join(format!("kiln-unused-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("game.kgame"), "config_version=5\n[application]\nconfig/name=\"x\"\n").unwrap();
    let sel: HashSet<&'static str> = HashSet::from(["battle"]);
    install_kits(&d, &with_deps(&sel)).unwrap();
    assert!(unused_kits(&d).contains(&"battle"));
    std::fs::write(d.join("ev.json"), "[{ \"command\": \"battle\", \"troop\": \"a\" }]").unwrap();
    let after = unused_kits(&d);
    assert!(!after.contains(&"battle"));
    assert!(!after.contains(&"save"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_cast_card_becomes_a_character_scene() {
    let d = std::env::temp_dir().join(format!("kiln-charscene-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("art")).unwrap();
    std::fs::write(d.join("game.kgame"), "config_version=5\n[application]\nconfig/name=\"x\"\n").unwrap();
    std::fs::write(d.join("art/mira.png"), b"png").unwrap();
    install_kits(&d, &with_deps(&HashSet::from(["maps", "events"]))).unwrap();
    let card = serde_json::json!({"id": "mira", "name": "Mira", "portraits": {"default": "res://art/mira.png"}});
    let out = character_scene(&d, &card).unwrap();
    let text = std::fs::read_to_string(out).unwrap();
    assert!(
        text.contains("npc.gd")
            && text.contains("res://art/mira.png")
            && text.contains("metadata/kiln_cast = \"mira\"")
            && text.contains("Hello, I am Mira.")
    );
    assert!(character_scene(&d, &serde_json::json!({"id": ""})).is_err());
    let _ = std::fs::remove_dir_all(&d);
}
