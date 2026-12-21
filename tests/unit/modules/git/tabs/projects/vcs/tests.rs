use super::*;
/// Runs git in `d` for the test's own setup.
fn g(d: &Path, args: &[&str]) -> String {
    git::run(d, args).unwrap().trim().to_string()
}
fn repo(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("kiln-vcs-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    git::init(&d).unwrap();
    g(&d, &["config", "user.name", "T"]);
    g(&d, &["config", "user.email", "t@t"]);
    d
}
fn commit(d: &Path, f: &str, text: &str, msg: &str) {
    std::fs::write(d.join(f), text).unwrap();
    stage(d, f).unwrap();
    commit_staged(d, msg, false).unwrap();
}
#[test]
fn stage_diff_discard_amend() {
    let d = repo("a");
    commit(&d, "a.txt", "one\n", "first");
    std::fs::write(d.join("a.txt"), "one\ntwo\n").unwrap();
    std::fs::write(d.join("b.txt"), "new").unwrap();
    let s = file_states(&d);
    assert!(s.iter().any(|f| f.path == "a.txt" && f.unstaged == Some('M') && f.staged.is_none()));
    assert!(diff(&d, "a.txt", false).unwrap().contains("+two"));
    stage(&d, "a.txt").unwrap();
    assert!(file_states(&d).iter().any(|f| f.path == "a.txt" && f.staged == Some('M')));
    assert!(diff(&d, "a.txt", true).unwrap().contains("+two"));
    unstage(&d, "a.txt").unwrap();
    assert!(file_states(&d).iter().any(|f| f.path == "a.txt" && f.staged.is_none()));
    discard(&d, "a.txt").unwrap();
    assert_eq!(std::fs::read_to_string(d.join("a.txt")).unwrap(), "one\n");
    discard(&d, "b.txt").unwrap();
    assert!(!d.join("b.txt").exists());
    std::fs::write(d.join("a.txt"), "x\n").unwrap();
    stage(&d, "a.txt").unwrap();
    commit_staged(&d, "first (fixed)", true).unwrap();
    assert_eq!(amend_message(&d), "first (fixed)");
    assert_eq!(g(&d, &["rev-list", "--count", "HEAD"]), "1");
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn stash_tags_branches() {
    let d = repo("b");
    commit(&d, "a.txt", "1\n", "c1");
    std::fs::write(d.join("a.txt"), "2\n").unwrap();
    stash_save(&d, "wip").unwrap();
    assert_eq!(std::fs::read_to_string(d.join("a.txt")).unwrap(), "1\n");
    assert_eq!(stash_list(&d).len(), 1);
    stash_pop(&d, 0).unwrap();
    assert_eq!(std::fs::read_to_string(d.join("a.txt")).unwrap(), "2\n");
    tag_create(&d, "v1", "").unwrap();
    tag_create(&d, "v2", "release").unwrap();
    assert_eq!(tags(&d).len(), 2);
    tag_delete(&d, "v1").unwrap();
    assert_eq!(tags(&d), vec!["v2".to_string()]);
    g(&d, &["branch", "topic"]);
    branch_rename(&d, "topic", "topic2").unwrap();
    assert!(branches(&d).iter().any(|b| b.0 == "topic2"));
    branch_delete(&d, "topic2").unwrap();
    assert!(branch_delete(&d, &branches(&d)[0].0).is_err());
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn merge_ff_clean_conflict_and_resolution() {
    let d = repo("c");
    commit(&d, "a.txt", "base\n", "base");
    let main = g(&d, &["branch", "--show-current"]);
    g(&d, &["switch", "-q", "-c", "feat"]);
    commit(&d, "f.txt", "f\n", "feat file");
    commit(&d, "a.txt", "feat\n", "feat edit");
    g(&d, &["switch", "-q", &main]);
    assert_eq!(merge(&d, "feat").unwrap(), Merged::FastForward);
    assert!(d.join("f.txt").exists());
    g(&d, &["branch", "other"]);
    commit(&d, "a.txt", "main side\n", "main edit");
    g(&d, &["switch", "-q", "other"]);
    commit(&d, "a.txt", "other side\n", "other edit");
    g(&d, &["switch", "-q", &main]);
    assert_eq!(merge(&d, "other").unwrap(), Merged::Conflicts(vec!["a.txt".into()]), "a real clash is asked, not decided");
    resolve(&d, "a.txt", "ours").unwrap();
    finish_merge(&d, "merged").unwrap();
    assert!(!in_merge(&d));
    assert_eq!(std::fs::read_to_string(d.join("a.txt")).unwrap(), "main side\n");
    assert!(file_states(&d).is_empty());
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn rebase_and_revert() {
    let d = repo("d");
    commit(&d, "a.txt", "1\n", "c1");
    let main = g(&d, &["branch", "--show-current"]);
    g(&d, &["branch", "feat"]);
    commit(&d, "m.txt", "m\n", "main work");
    g(&d, &["switch", "-q", "feat"]);
    commit(&d, "f.txt", "f\n", "feat work");
    assert!(rebase(&d, &main).unwrap().contains("1 commit"));
    assert!(d.join("m.txt").exists() && d.join("f.txt").exists());
    let h = g(&d, &["rev-parse", "HEAD"]);
    revert(&d, &h).unwrap();
    assert!(!d.join("f.txt").exists());
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn ignore_and_licence_templates() {
    let d = repo("e");
    add_ignore_and_license(&d, Some("Godot"), Some("MIT"), "Ann").unwrap();
    add_ignore_and_license(&d, Some("Godot"), None, "").unwrap();
    let g = std::fs::read_to_string(d.join(".gitignore")).unwrap();
    assert_eq!(g.matches(".godot/").count(), 1);
    assert!(std::fs::read_to_string(d.join("LICENSE")).unwrap().contains("Ann"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn cherry_pick_copies_one_commit_and_leaves_the_branch_clean_when_it_clashes() {
    let d = repo("pick");
    commit(&d, "a.txt", "1\n", "base");
    let main = branches(&d).into_iter().find(|b| b.1).unwrap().0;
    g(&d, &["switch", "-q", "-c", "side"]);
    commit(&d, "b.txt", "side file\n", "add b");
    let wanted = g(&d, &["rev-parse", "HEAD"]);
    commit(&d, "a.txt", "side\n", "change a");
    let clash = g(&d, &["rev-parse", "HEAD"]);
    g(&d, &["switch", "-q", &main]);
    commit(&d, "a.txt", "main\n", "main change");
    cherry_pick(&d, &wanted).unwrap();
    assert_eq!(std::fs::read_to_string(d.join("b.txt")).unwrap(), "side file\n");
    assert!(file_states(&d).is_empty());
    assert!(cherry_pick(&d, &wanted).is_err());
    let before = g(&d, &["rev-parse", "HEAD"]);
    assert!(cherry_pick(&d, &clash).unwrap_err().to_string().contains("clashes"));
    assert_eq!(std::fs::read_to_string(d.join("a.txt")).unwrap(), "main\n");
    assert!(file_states(&d).is_empty());
    assert_eq!(g(&d, &["rev-parse", "HEAD"]), before);
    let _ = std::fs::remove_dir_all(&d);
}
