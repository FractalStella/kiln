use super::*;

#[test]
fn settings_that_cannot_be_read_are_kept_beside_the_new_ones() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("config.json");
    std::fs::write(&file, "{ half").unwrap();
    write_cfg(&file, &Cfg { login: "dee".into(), ..Default::default() }).unwrap();
    assert_eq!(std::fs::read_to_string(dir.path().join("config-unreadable.json")).unwrap(), "{ half");
    let read: Cfg = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(read.login, "dee");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    }
}
