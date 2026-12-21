use super::*;

#[test]
fn every_package_is_complete() {
    assert_eq!(
        PACKAGES.len(),
        std::fs::read_dir("godot/addons").unwrap().flatten().filter(|e| e.path().join("kiln_plugin.json").is_file()).count()
    );
    for p in PACKAGES {
        assert!(!p.id.is_empty() && p.dir.starts_with("kiln_") && !p.name.is_empty(), "{}", p.dir);
        assert!(!p.files.is_empty(), "{} has no files", p.dir);
        for r in p.requires {
            assert!(package(r).is_some(), "{} requires an unknown package {r}", p.id);
        }
        if let Some((_, file)) = p.autoload {
            assert!(p.files.iter().any(|(n, _)| *n == file), "{}: autoload file {file} is missing", p.id);
        }
        assert!(PACKAGES.iter().filter(|o| o.id == p.id).count() == 1, "id {} used twice", p.id);
    }
    let e = package("entities").unwrap();
    assert!(e.game_files("").iter().any(|f| f.0 == "addons/kiln_entities/kiln_door.gd"));
    assert_eq!(package("save").unwrap().res("save.gd"), "res://addons/kiln_save/save.gd");
}
