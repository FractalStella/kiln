use super::*;
fn repo(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kiln-commit-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let r = git2::Repository::init(&dir).unwrap();
    let mut c = r.config().unwrap();
    c.set_str("user.name", "t").unwrap();
    c.set_str("user.email", "t@example.com").unwrap();
    dir
}
fn commit(dir: &Path, text: &str, message: &str) -> String {
    std::fs::write(dir.join("a.txt"), text).unwrap();
    vcs::stage_all(dir).unwrap();
    vcs::commit_staged(dir, message, false).unwrap()
}
#[test]
fn nothing_is_staged_until_asked_and_the_message_keeps_its_description() {
    let d = repo("stage");
    std::fs::write(d.join("a.txt"), "one").unwrap();
    std::fs::write(d.join("b.txt"), "two").unwrap();
    let mut c = Commit::default();
    c.open(&d);
    assert!(c.files.iter().all(|f| f.staged.is_none()) && c.files.len() == 2);
    vcs::stage(&d, "a.txt").unwrap();
    vcs::commit_staged(&d, &full_message(" Add a ", "because\n"), false).unwrap();
    assert_eq!(vcs::amend_message(&d), "Add a\n\nbecause");
    c.open(&d);
    assert_eq!(c.files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), vec!["b.txt"]);
    assert_eq!(full_message("x", "  "), "x");
    let _ = std::fs::remove_dir_all(d);
}
#[test]
fn teammates_become_co_authors() {
    let team = crate::team::Team {
        me: String::new(),
        members: vec![crate::team::Member { name: "Dee".into(), email: "dee@example.com".into(), ..Default::default() }],
    };
    assert_eq!(with_people("Fix", &team, &["Dee".into(), "Nobody".into()]), "Fix\n\nCo-authored-by: Dee <dee@example.com>");
    assert_eq!(with_people("Fix", &team, &[]), "Fix");
}
#[test]
fn revert_makes_a_new_commit_and_reset_hard_goes_back() {
    let d = repo("undo");
    let first = commit(&d, "one", "first");
    let second = commit(&d, "two", "second");
    vcs::revert_commit(&d, &second).unwrap();
    assert_eq!(std::fs::read_to_string(d.join("a.txt")).unwrap(), "one");
    assert!(vcs::amend_message(&d).starts_with("Revert \"second\""));
    assert!(vcs::file_states(&d).is_empty() && !vcs::in_merge(&d));
    std::fs::write(d.join("a.txt"), "dirty").unwrap();
    assert!(vcs::revert_commit(&d, &second).is_err(), "uncommitted work must not be mixed into a revert");
    vcs::reset_hard(&d, &first).unwrap();
    assert_eq!(std::fs::read_to_string(d.join("a.txt")).unwrap(), "one");
    assert_eq!(vcs::amend_message(&d), "first");
    let _ = std::fs::remove_dir_all(d);
}
