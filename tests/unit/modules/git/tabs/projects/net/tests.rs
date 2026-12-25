use super::*;

#[test]
fn the_pull_message_names_the_newest_commit_and_how_many_more() {
    let one = arrived_text(1, &["Ana".to_string()], "Fix jump");
    assert_eq!(one, "1 commit from Ana: \"Fix jump\"");
    let three = arrived_text(3, &["Ana".to_string(), "you".to_string()], "Add menu");
    assert_eq!(three, "3 commits from Ana, you: \"Add menu\" (+2 more)");
}

#[test]
fn an_address_is_shown_without_its_login() {
    assert_eq!(without_login("https://name:key@git.example.com/a/b.git"), "https://git.example.com/a/b.git");
    assert_eq!(without_login("https://git.example.com/a/b@c"), "https://git.example.com/a/b@c");
    assert_eq!(without_login("git@github.com:a/b.git"), "git@github.com:a/b.git");
}

#[test]
fn a_refusal_says_what_github_said() {
    let said = serde_json::json!({"message": "Validation Failed", "errors": [{"message": "No commits between main and feat"}]});
    assert_eq!(refusal(422, &said), "GitHub said: Validation Failed. No commits between main and feat");
    assert_eq!(refusal(502, &Value::Null), "GitHub error 502");
}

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
