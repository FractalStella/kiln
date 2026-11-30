use super::*;
fn repo(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("kiln-vcs-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let r = Repository::init(&d).unwrap();
    let mut c = r.config().unwrap();
    c.set_str("user.name", "T").unwrap();
    c.set_str("user.email", "t@t").unwrap();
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
    assert_eq!(Repository::open(&d).unwrap().head().unwrap().peel_to_commit().unwrap().parent_count(), 0);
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
    let r = Repository::open(&d).unwrap();
    let h = r.head().unwrap().peel_to_commit().unwrap();
    r.branch("topic", &h, false).unwrap();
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
    let r = Repository::open(&d).unwrap();
    let main = r.head().unwrap().shorthand().unwrap().to_string();
    let h = r.head().unwrap().peel_to_commit().unwrap();
    r.branch("feat", &h, false).unwrap();
    r.set_head("refs/heads/feat").unwrap();
    r.checkout_head(Some(git2::build::CheckoutBuilder::new().force())).unwrap();
    commit(&d, "f.txt", "f\n", "feat file");
    commit(&d, "a.txt", "feat\n", "feat edit");
    r.set_head(&format!("refs/heads/{main}")).unwrap();
    r.checkout_head(Some(git2::build::CheckoutBuilder::new().force())).unwrap();
    assert_eq!(merge(&d, "feat").unwrap(), Merged::FastForward);
    assert!(d.join("f.txt").exists());
    r.branch("other", &r.head().unwrap().peel_to_commit().unwrap(), false).unwrap();
    commit(&d, "a.txt", "main side\n", "main edit");
    r.set_head("refs/heads/other").unwrap();
    r.checkout_head(Some(git2::build::CheckoutBuilder::new().force())).unwrap();
    commit(&d, "a.txt", "other side\n", "other edit");
    r.set_head(&format!("refs/heads/{main}")).unwrap();
    r.checkout_head(Some(git2::build::CheckoutBuilder::new().force())).unwrap();
    match merge(&d, "other").unwrap() {
        Merged::Conflicts(c) => assert_eq!(c, vec!["a.txt".to_string()]),
        x => panic!("{x:?}"),
    }
    assert!(in_merge(&d));
    assert!(file_states(&d).iter().any(|f| f.conflicted));
    resolve(&d, "a.txt", "theirs").unwrap();
    assert_eq!(std::fs::read_to_string(d.join("a.txt")).unwrap(), "other side\n");
    finish_merge(&d, "Merge other").unwrap();
    assert!(!in_merge(&d));
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn rebase_and_revert() {
    let d = repo("d");
    commit(&d, "a.txt", "1\n", "c1");
    let r = Repository::open(&d).unwrap();
    let main = r.head().unwrap().shorthand().unwrap().to_string();
    r.branch("feat", &r.head().unwrap().peel_to_commit().unwrap(), false).unwrap();
    commit(&d, "m.txt", "m\n", "main work");
    r.set_head("refs/heads/feat").unwrap();
    r.checkout_head(Some(git2::build::CheckoutBuilder::new().force())).unwrap();
    commit(&d, "f.txt", "f\n", "feat work");
    assert!(rebase(&d, &main).unwrap().contains("1 commit"));
    assert!(d.join("m.txt").exists() && d.join("f.txt").exists());
    let h = r.head().unwrap().peel_to_commit().unwrap().id().to_string();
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
    let start = Repository::open(&d).unwrap().head().unwrap().target().unwrap();
    {
        let r = Repository::open(&d).unwrap();
        r.branch("side", &r.find_commit(start).unwrap(), false).unwrap();
        r.set_head("refs/heads/side").unwrap();
    }
    commit(&d, "b.txt", "side file\n", "add b");
    let wanted = Repository::open(&d).unwrap().head().unwrap().target().unwrap().to_string();
    commit(&d, "a.txt", "side\n", "change a");
    let clash = Repository::open(&d).unwrap().head().unwrap().target().unwrap().to_string();
    {
        let r = Repository::open(&d).unwrap();
        r.set_head(&format!("refs/heads/{main}")).unwrap();
        r.checkout_head(Some(git2::build::CheckoutBuilder::new().force().remove_untracked(true))).unwrap();
    }
    commit(&d, "a.txt", "main\n", "main change");
    cherry_pick(&d, &wanted).unwrap();
    assert_eq!(std::fs::read_to_string(d.join("b.txt")).unwrap(), "side file\n");
    assert!(file_states(&d).is_empty());
    assert!(cherry_pick(&d, &wanted).is_err());
    let before = Repository::open(&d).unwrap().head().unwrap().target().unwrap();
    assert!(cherry_pick(&d, &clash).unwrap_err().contains("clashes"));
    assert_eq!(std::fs::read_to_string(d.join("a.txt")).unwrap(), "main\n");
    assert!(file_states(&d).is_empty());
    assert_eq!(Repository::open(&d).unwrap().head().unwrap().target().unwrap(), before);
    let _ = std::fs::remove_dir_all(&d);
}
