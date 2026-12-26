use super::*;
#[test]
fn every_repeat_keeps_its_own_time() {
    let line = "stamp-test-line-only";
    stamp(line);
    std::thread::sleep(std::time::Duration::from_millis(20));
    stamp(line);
    let (first, last) = (stamp_of(line, 1).unwrap(), stamp_of(line, 0).unwrap());
    assert!(first < last);
    assert_eq!(stamp_of(line, 2), None);
}

#[test]
fn compiled_ember_scripts_do_not_count_as_an_import() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(crate::project::godot::GAME_FILE), "config_version=5\n").unwrap();
    std::fs::write(dir.path().join("door.ember"), "class Door : Node\n").unwrap();
    crate::lang::dot_ember::build(dir.path()).unwrap();
    assert!(dir.path().join(".godot/global_script_class_cache.cfg").is_file());
    assert!(!imported(dir.path()));
    std::fs::write(dir.path().join(".godot/uid_cache.bin"), "").unwrap();
    assert!(imported(dir.path()));
    std::fs::write(dir.path().join(".godot").join(IMPORT_RUNNING), "").unwrap();
    assert!(!imported(dir.path()), "an import that was cut off runs again");
}
