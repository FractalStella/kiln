use super::*;
fn tmp(n: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kiln-pe-{n}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
#[test]
fn presets_roundtrip_keeping_unknown_keys_and_other_sections() {
    let mut l = vec![];
    for p in ["Windows Desktop", "Web"] {
        let n = new_preset(&l, p).unwrap();
        l.push(n);
    }
    l[0].options.push(("custom/thing".into(), "5".into()));
    l[0].extra.push(("script_export_mode".into(), "2".into()));
    let t = write("[misc]\n\nx=1\n", &l);
    assert!(t.starts_with("[misc]\n\nx=1"));
    let back = read(&t);
    assert_eq!(back, l);
    let t2 = write(&t, &back);
    assert_eq!(t2, t);
}
#[test]
fn create_rename_duplicate_delete_with_unique_names() {
    let mut l = vec![];
    let a = new_preset(&l, "Linux").unwrap();
    l.push(a);
    let b = new_preset(&l, "Linux").unwrap();
    assert_eq!(b.name, "Linux 2");
    l.push(b);
    assert!(rename(&mut l, 1, "Linux").is_err());
    assert!(rename(&mut l, 1, "  ").is_err());
    assert_eq!(rename(&mut l, 1, "Steam Linux").unwrap(), "Linux 2");
    let n = duplicate(&mut l, 0).unwrap();
    assert_eq!(l[n].name, "Linux copy");
    l.remove(0);
    assert_eq!(l.len(), 2);
}
#[test]
fn per_platform_options_features_filters_icon_version_are_edited() {
    for p in ["Windows Desktop", "Linux", "macOS", "Web", "Android"] {
        assert!(!schema(p).is_empty());
    }
    let mut p = new_preset(&[], "Windows Desktop").unwrap();
    set_opt(&mut p, "application/icon", pcfg::quote("res://icon.svg"));
    set_opt(&mut p, "application/company_name", pcfg::quote("Acme"));
    set_opt(&mut p, "application/file_version", pcfg::quote("1.2.3.0"));
    p.features = "demo, steam".into();
    p.filter = "scenes".into();
    p.include = "*.json".into();
    p.exclude = "builds/*".into();
    p.runnable = false;
    let back = read(&write("", &[p.clone()])).remove(0);
    assert_eq!(back, p);
    assert_eq!(pcfg::unquote(opt(&back, "application/company_name").unwrap()), "Acme");
    assert_eq!(back.features, "demo, steam");
    assert!(schema("Windows Desktop").iter().any(|s| s.0 == "application/icon" && s.2 == Opt::Icon));
}
#[test]
fn safe_write_keeps_a_backup_and_leaves_no_temp_file() {
    let d = tmp("safe");
    let f = d.join("export_presets.cfg");
    write_safe(&f, "a=1\n").unwrap();
    write_safe(&f, "a=2\n").unwrap();
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "a=2\n");
    assert_eq!(std::fs::read_to_string(d.join("export_presets.cfg.bak")).unwrap(), "a=1\n");
    assert!(!d.join("export_presets.cfg.tmp").exists());
    let found = crate::modules::git::tabs::projects::core::godot_presets(&d);
    assert!(found.is_empty());
    let l = vec![new_preset(&[], "Linux").unwrap()];
    write_safe(&f, &write("", &l)).unwrap();
    assert_eq!(crate::modules::git::tabs::projects::core::godot_presets(&d).len(), 1);
}
#[test]
fn template_status_looks_for_the_platform_files() {
    let d = tmp("tpl");
    assert!(!template_ready(&d, "Linux"));
    std::fs::write(d.join("linux_release.x86_64"), b"x").unwrap();
    assert!(template_ready(&d, "Linux"));
    assert!(!template_ready(&d, "Web"));
}

#[test]
fn release_signing_goes_to_the_credentials_file_of_its_preset() {
    let old = "[preset.0]\n\nname=\"Web\"\n\n[preset.1.options]\n\nkeystore/release=\"old\"\nkeystore/release_user=\"a\"\nkeystore/release_password=\"b\"\nother=1\n\n[preset.2.options]\nx=1\n";
    let next = with_signing(old, 1, "/keys/my \"game\".keystore", "release", "pw");
    assert_eq!(signing_of(&next, 1), Some(("/keys/my \"game\".keystore".into(), "release".into())));
    assert!(next.contains("other=1") && next.contains("[preset.2.options]\nx=1") && !next.contains("\"old\""));
    assert_eq!(next.matches("keystore/release=").count(), 1);
    let fresh = with_signing("", 3, "/k.keystore", "r", "p");
    assert_eq!(signing_of(&fresh, 3), Some(("/k.keystore".into(), "r".into())));
    assert!(signing_of(&fresh, 0).is_none());
    let password = new_password();
    assert_eq!(password.len(), 18);
    assert_ne!(password, new_password());
}

#[test]
fn keytool_makes_a_release_key_when_java_is_there() {
    let found = std::process::Command::new("keytool").arg("-help").output().is_ok();
    if !found {
        eprintln!("skipped: no keytool");
        return;
    }
    let dir = std::env::temp_dir().join(format!("kiln-key-{}", std::process::id()));
    let target = dir.join("game-release.keystore");
    make_release_key(&target, "release", &new_password(), "My Game").unwrap();
    assert!(std::fs::metadata(&target).unwrap().len() > 500);
    assert!(make_release_key(&target, "release", "x12345678", "x").is_err());
    std::fs::remove_dir_all(&dir).ok();
}
