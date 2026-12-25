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
    assert!(diff(&d, "a.txt", None).unwrap().contains("+two"));
    stage(&d, "a.txt").unwrap();
    assert!(file_states(&d).iter().any(|f| f.path == "a.txt" && f.staged == Some('M')));
    assert!(diff(&d, "a.txt", None).unwrap().contains("+two"));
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
    let wip = stash_list(&d).remove(0);
    std::fs::write(d.join("a.txt"), "3\n").unwrap();
    stash_save(&d, "newer").unwrap();
    assert_eq!(stash_list(&d).len(), 2);
    // A newer one took its place in git's list; its id still names it.
    stash_pop(&d, &wip.id).unwrap();
    assert_eq!(std::fs::read_to_string(d.join("a.txt")).unwrap(), "2\n");
    assert!(stash_pop(&d, &wip.id).is_err() && stash_drop(&d, &wip.id).is_err());
    let left = stash_list(&d);
    assert!(left.len() == 1 && left[0].name.ends_with("newer"), "{left:?}");
    stash_drop(&d, &left[0].id).unwrap();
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
    revert_commit(&d, &h).unwrap();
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
    std::fs::write(d.join(".gitignore"), "mine").unwrap();
    add_ignore_and_license(&d, Some("Godot"), None, "").unwrap();
    assert!(std::fs::read_to_string(d.join(".gitignore")).unwrap().starts_with("mine\n.godot/\n"));
    std::fs::write(d.join(".gitignore"), b"caf\xe9\n").unwrap();
    assert!(add_ignore_and_license(&d, Some("Godot"), None, "").is_err());
    assert_eq!(std::fs::read(d.join(".gitignore")).unwrap(), b"caf\xe9\n");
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

#[test]
fn a_rebase_started_in_a_terminal_is_left_alone() {
    let d = repo("elsewhere");
    commit(&d, "a.txt", "1\n", "base");
    let main = g(&d, &["branch", "--show-current"]);
    g(&d, &["switch", "-q", "-c", "feat"]);
    commit(&d, "a.txt", "feat\n", "feat edit");
    g(&d, &["switch", "-q", &main]);
    commit(&d, "a.txt", "main\n", "main edit");
    g(&d, &["switch", "-q", "feat"]);
    // A clash here is cancelled, and the branch is as it was.
    assert!(rebase(&d, &main).unwrap_err().to_string().contains("cancelled"));
    assert!(elsewhere(&d).is_none());
    assert_eq!(std::fs::read_to_string(d.join("a.txt")).unwrap(), "feat\n");
    // The same one started outside Kiln is not Kiln's to cancel.
    assert!(git::run_command(as_me(&d).unwrap().args(["rebase", "-q", &main])).is_err());
    assert_eq!(elsewhere(&d), Some("rebase"));
    assert!(!in_merge(&d));
    assert!(rebase(&d, &main).is_err() && merge(&d, &main).is_err());
    assert_eq!(elsewhere(&d), Some("rebase"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_commit_takes_only_the_files_that_were_ticked() {
    let d = repo("ticked");
    commit(&d, "a.txt", "1\n", "base");
    commit(&d, "gone.txt", "x\n", "gone");
    std::fs::write(d.join("a.txt"), "2\n").unwrap();
    std::fs::remove_file(d.join("gone.txt")).unwrap();
    // Staged elsewhere, and new since the list was shown.
    std::fs::write(d.join("other.txt"), "other").unwrap();
    stage(&d, "other.txt").unwrap();
    std::fs::write(d.join("later.txt"), "later").unwrap();
    stage_only(&d, &["a.txt", "gone.txt"].into(), false).unwrap();
    commit_staged(&d, "ticked", false).unwrap();
    assert_eq!(g(&d, &["show", "--format=", "--name-only", "HEAD"]), "a.txt\ngone.txt");
    assert_eq!(file_states(&d).iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["later.txt", "other.txt"]);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_renamed_file_is_one_entry_that_knows_its_old_name() {
    let d = repo("rename");
    let text: String = (0..20).map(|n| format!("line {n}\n")).collect();
    commit(&d, "old name.txt", &text, "base");
    g(&d, &["mv", "old name.txt", "new.txt"]);
    std::fs::write(d.join("new.txt"), format!("{text}more\n")).unwrap();
    let shown = standing(&d).unwrap().files;
    assert_eq!(shown.iter().map(|f| (f.path.as_str(), f.from.as_deref())).collect::<Vec<_>>(), [("new.txt", Some("old name.txt"))]);
    let patch = diff(&d, "new.txt", Some("old name.txt")).unwrap();
    assert!(patch.contains("+more") && !patch.contains("+line 1"), "{patch}");
    // A new file under the old name is another entry, and stays.
    std::fs::write(d.join("old name.txt"), "unrelated\n").unwrap();
    discard(&d, "new.txt").unwrap();
    assert_eq!(std::fs::read_to_string(d.join("old name.txt")).unwrap(), "unrelated\n");
    discard(&d, "old name.txt").unwrap();
    g(&d, &["mv", "old name.txt", "new.txt"]);
    discard(&d, "new.txt").unwrap();
    assert_eq!(std::fs::read_to_string(d.join("old name.txt")).unwrap(), text);
    assert!(!d.join("new.txt").exists() && file_states(&d).is_empty());
    let _ = std::fs::remove_dir_all(&d);
}
