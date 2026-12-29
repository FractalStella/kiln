//! Tests of commits, and of undoing.

mod common;

use std::fs;

use kiln_git::changes::{diff, status};
use kiln_git::history::{commit_id, last_message, log, since_last_tag, version};

use common::{Words, git, read, said, save, start, state, subjects, write};

#[test]
fn a_commit_holds_exactly_the_ticked_files() {
    let words = Words::default();
    let long: String = (0..20).map(|n| format!("line {n}\n")).collect();
    let (_place, at) = start(&[("a.txt", "1"), ("b.txt", "1"), ("gone.txt", "1"), ("old.txt", &long), ("own/x", "1")]);
    let repo = words.repo(&at);
    write(at.join("a.txt"), "2");
    write(at.join("b.txt"), "2");
    write(at.join("own/x"), "2");
    write(at.join("[ab].txt"), "a name that is also a pattern");
    git(&at, &["add", "b.txt"]);
    fs::remove_file(at.join("gone.txt")).unwrap();
    git(&at, &["mv", "old.txt", "new.txt"]);
    assert!(repo.status().unwrap().changes.iter().all(|change| !change.path.starts_with("own/")));
    let id = repo.commit(&["a.txt", "gone.txt", "new.txt"], "# Second\n\n# kept").unwrap();
    assert_eq!(commit_id(&at, "HEAD"), Some(id));
    let shown = git(&at, &["show", "--format=%an <%ae>|%B|", "--name-status", "--no-renames", "HEAD"]);
    assert_eq!(shown, "Ben <ben@x>|# Second\n\n# kept\n|\n\nM\ta.txt\nD\tgone.txt\nA\tnew.txt\nD\told.txt\n");
    assert_eq!(state(&at), " M b.txt\n M own/x\n?? [ab].txt\n");

    assert_eq!(said(repo.commit(&[], "Empty")), "There is nothing to commit");
    assert_eq!(said(repo.commit(&["b.txt"], " ")), "A commit needs a message");
    repo.amend(&["b.txt"], "").unwrap();
    assert_eq!(git(&at, &["log", "-1", "--format=%s"]), "# Second\n");
    repo.amend(&[], "Better").unwrap();
    assert_eq!((subjects(&at), read(&at, "b.txt")), (vec!["Better".into(), "First".into()], "2".into()));
}

#[test]
fn changing_the_last_commit_keeps_who_made_it() {
    let words = Words::default();
    let (_place, at) = start(&[("a.txt", "1")]);
    words.repo(&at).amend(&[], "Again").unwrap();
    assert_eq!(git(&at, &["log", "-1", "--format=%an|%cn"]), "Ana|Ben\n");
    words.repo(&at).amend(&[], "Again\n\nWhy").unwrap();
    assert_eq!(last_message(&at).as_deref(), Some("Again\n\nWhy"));
}

#[test]
fn a_project_in_a_larger_repository_commits_only_its_own_files() {
    let words = Words::default();
    let (_place, top) = start(&[("game/a.txt", "1"), ("other.txt", "1")]);
    let at = top.join("game");
    let repo = words.repo(&at);
    write(top.join("other.txt"), "2");
    write(top.join("fresh.txt"), "2");
    git(&top, &["add", "-A"]);
    write(at.join("a.txt"), "2");
    repo.commit(&["a.txt"], "Mine").unwrap();
    assert_eq!(git(&top, &["show", "--format=", "--name-only", "HEAD"]), "game/a.txt\n");
    assert_eq!(state(&top), "A  fresh.txt\nM  other.txt\n");
    repo.amend(&[], "Mine again").unwrap();
    for refused in [repo.go_back_to("HEAD^"), repo.new_branch("x"), repo.store("x"), repo.revert("HEAD").map(|_| ())] {
        assert!(said(refused).contains("only one folder of it"));
    }
    git(&top, &["commit", "-qm", "Theirs"]);
    assert!(said(repo.amend(&[], "x")).contains("outside this project"));
}

#[test]
fn the_first_commit_can_leave_files_out() {
    let words = Words::default();
    let (_place, at) = common::place();
    kiln_git::folder::track(&at).unwrap();
    let repo = words.repo(&at);
    write(at.join("a.txt"), "1");
    write(at.join("b.txt"), "1");
    git(&at, &["add", "-A"]);
    assert!(diff(&at, "a.txt", None).unwrap().contains("+1"));
    repo.commit(&["a.txt"], "First").unwrap();
    assert_eq!(state(&at), "?? b.txt\n");
    assert_eq!(diff(&at, "b.txt", None).unwrap(), "@@ -0,0 +1,1 @@\n+1\n");
}

#[test]
fn a_renamed_file_shows_both_names_and_goes_back_to_the_old_one() {
    let words = Words::default();
    let long: String = (0..20).map(|n| format!("line {n}\n")).collect();
    let (_place, at) = start(&[("old.txt", &long)]);
    git(&at, &["mv", "old.txt", "new.txt"]);
    write(at.join("new.txt"), &long.replace("line 3", "line three"));
    git(&at, &["add", "-A"]);
    let change = &status(&at).unwrap().changes[0];
    assert_eq!((change.path.as_str(), change.from.as_deref()), ("new.txt", Some("old.txt")));
    let text = diff(&at, "new.txt", Some("old.txt")).unwrap();
    assert!(text.contains("rename from old.txt") && text.contains("+line three"), "{text}");
    words.repo(&at).discard("new.txt").unwrap();
    assert_eq!((state(&at), read(&at, "old.txt"), words.names()), (String::new(), long, vec!["new.txt".into()]));
}

#[test]
fn discarding_keeps_a_copy() {
    let words = Words::default();
    let (_place, at) = start(&[("a.txt", "1"), ("b.txt", "1"), ("own/x", "1")]);
    let repo = words.repo(&at);
    write(at.join("a.txt"), "2");
    write(at.join("fresh.txt"), "new");
    write(at.join("own/x"), "2");
    fs::remove_file(at.join("b.txt")).unwrap();
    repo.discard("fresh.txt").unwrap();
    assert!(!at.join("fresh.txt").exists() && read(&at, "a.txt") == "2");
    repo.discard_all().unwrap();
    assert_eq!((state(&at), read(&at, "a.txt"), read(&at, "b.txt")), (" M own/x\n".into(), "1".into(), "1".into()));
    assert_eq!(*words.kept.borrow(), [("fresh.txt".into(), "new".into()), ("a.txt".into(), "2".into())]);
}

#[test]
fn a_commit_is_undone_or_copied_or_nothing_changes() {
    let words = Words::default();
    let (_place, at) = start(&[("a.txt", "1\n"), ("w.list", "one\n")]);
    let repo = words.repo(&at);
    save(&at, &[("b.txt", "2\n")], "Second");
    save(&at, &[("a.txt", "3\n")], "Third");
    write(at.join("open.txt"), "x");
    assert!(said(repo.revert("HEAD^")).contains("first"));
    fs::remove_file(at.join("open.txt")).unwrap();
    repo.revert("HEAD^").unwrap();
    assert!(!at.join("b.txt").exists() && subjects(&at)[0] == "Revert \"Second\"");
    let before = commit_id(&at, "HEAD");
    assert!(said(repo.revert("HEAD~3")).contains("Nothing was changed"));
    assert_eq!((commit_id(&at, "HEAD"), state(&at)), (before, String::new()));

    repo.new_branch("other").unwrap();
    save(&at, &[("c.txt", "c\n")], "Good");
    save(&at, &[("a.txt", "other\n")], "Clash");
    save(&at, &[("w.list", "one\nother\n")], "Words");
    repo.switch("main").unwrap();
    save(&at, &[("a.txt", "4\n"), ("w.list", "one\nmain\n")], "Fourth");
    repo.copy_commit("other~2").unwrap();
    assert_eq!((read(&at, "c.txt"), subjects(&at)[0].clone()), ("c\n".into(), "Good".into()));
    assert!(git(&at, &["log", "-1", "--format=%b"]).contains("cherry picked from commit"));
    assert!(said(repo.copy_commit("HEAD^")).contains("already has"));
    assert!(said(repo.copy_commit("other~2")).contains("here already"));
    assert!(said(repo.copy_commit("other^")).contains("clashes"));
    repo.copy_commit("other").unwrap();
    assert_eq!((read(&at, "w.list"), state(&at)), ("one\nmain\nother\n".into(), String::new()), "Kiln puts its own files together");
    repo.ready().unwrap();
}

#[test]
fn going_back_keeps_a_copy_and_tags_name_versions() {
    let words = Words::default();
    let (_place, at) = start(&[("a.txt", "1")]);
    let repo = words.repo(&at);
    repo.tag("v1", "").unwrap();
    assert_eq!(since_last_tag(&at, 9).unwrap().1, None);
    save(&at, &[("a.txt", "2")], "Second");
    save(&at, &[("a.txt", "3")], "Third");
    repo.tag("v2", "With a message").unwrap();
    assert_eq!(version(&at).as_deref(), Some("v2"));
    let (commits, tag) = since_last_tag(&at, 9).unwrap();
    assert_eq!((commits.len(), tag.as_deref()), (2, Some("v1")));
    repo.delete_tag("v2").unwrap();
    assert_eq!(kiln_git::branches::tags(&at).unwrap(), ["v1"]);
    write(at.join("a.txt"), "open");
    repo.go_back_to("v1").unwrap();
    assert_eq!((read(&at, "a.txt"), log(&at, &["HEAD"]).unwrap().len()), ("1".into(), 1));
    assert_eq!(*words.kept.borrow(), [("a.txt".into(), "open".into())]);
    assert_eq!(said(repo.go_back_to("nowhere")), "There is no commit nowhere");
}

#[test]
fn a_file_that_leaves_git_is_not_committed_as_it_is_on_the_disk() {
    let words = Words::default();
    let (_place, top) = start(&[("game/local.cfg", "before"), ("other.txt", "1")]);
    let at = top.join("game");
    git(&at, &["rm", "-q", "--cached", "local.cfg"]);
    write(at.join(".gitignore"), "local.cfg\n");
    write(at.join("local.cfg"), "a password");
    write(top.join("other.txt"), "staged elsewhere");
    git(&top, &["add", "other.txt"]);
    words.repo(&at).commit(&[".gitignore", "local.cfg"], "Keep it here").unwrap();
    assert_eq!(git(&top, &["show", "--format=", "--name-status", "HEAD"]), "A\tgame/.gitignore\nD\tgame/local.cfg\n");
    assert_eq!((read(&at, "local.cfg"), state(&top)), ("a password".into(), "M  other.txt\n".into()));
}

#[test]
fn a_folder_that_took_the_place_of_a_file_is_not_deleted() {
    let words = Words::default();
    let (_place, at) = start(&[("a", "1"), ("b/c", "1"), (".gitignore", "secret\nb\n")]);
    let repo = words.repo(&at);
    save(&at, &[("d", "1")], "Second");
    fs::remove_file(at.join("a")).unwrap();
    write(at.join("a/secret"), "mine");
    for refused in [repo.discard("a"), repo.discard_all(), repo.go_back_to("HEAD^")] {
        assert!(said(refused).contains("took the place of a."));
    }
    fs::remove_dir_all(at.join("b")).unwrap();
    write(at.join("b"), "mine too");
    assert!(said(repo.discard("b/c")).contains("took the place of b/c."));
    assert_eq!((read(&at, "a/secret"), read(&at, "b")), ("mine".into(), "mine too".into()));
}
