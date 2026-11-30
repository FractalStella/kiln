#[test]
fn only_outdated_kiln_effect_scripts_are_rewritten() {
    let dir = std::env::temp_dir().join(format!("kiln_fx_refresh_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("a/b")).unwrap();
    let old = "@tool\nextends Node3D\n# Kiln FX - the screen effects of a Kiln .glb, an old copy\n";
    std::fs::write(dir.join("a/b/kiln_fx.gd"), old).unwrap();
    std::fs::write(dir.join("a/kiln_fx.gd"), "extends Node\n# mine\n").unwrap();
    assert_eq!(super::refresh_fx_scripts(&dir), 1);
    assert_eq!(std::fs::read_to_string(dir.join("a/b/kiln_fx.gd")).unwrap(), super::KILN_FX_SCRIPT);
    assert!(std::fs::read_to_string(dir.join("a/kiln_fx.gd")).unwrap().contains("mine"));
    assert_eq!(super::refresh_fx_scripts(&dir), 0);
    let _ = std::fs::remove_dir_all(&dir);
}
