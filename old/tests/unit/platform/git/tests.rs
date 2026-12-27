use super::*;

#[test]
fn status_reads_branch_and_every_kind_of_change() {
    let raw = [
        "# branch.oid 1234567890abcdef",
        "# branch.head main",
        "# branch.upstream origin/main",
        "# branch.ab +2 -1",
        "1 M. N... 100644 100644 100644 aaa bbb staged.txt",
        "1 .D N... 100644 100644 000000 aaa aaa gone file.txt",
        "2 R. N... 100644 100644 100644 aaa aaa R100 new name.txt",
        "old name.txt",
        "u UU N... 100644 100644 100644 100644 a b c both.txt",
        "? fresh.txt",
        "",
    ]
    .join("\0");
    let s = parse_status(&raw);
    assert_eq!(s.head.as_deref(), Some("1234567890abcdef"));
    assert_eq!(s.branch.as_deref(), Some("main"));
    assert_eq!((s.ahead, s.behind), (2, 1));
    let paths: Vec<&str> = s.changes.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(paths, ["staged.txt", "gone file.txt", "new name.txt", "both.txt", "fresh.txt"]);
    assert_eq!((s.changes[0].staged, s.changes[0].unstaged), (Some('M'), None));
    assert_eq!((s.changes[1].staged, s.changes[1].unstaged), (None, Some('D')));
    assert_eq!(s.changes[2].staged, Some('R'));
    assert!(s.changes[3].conflicted);
    assert_eq!(s.changes[4].unstaged, Some('?'));
}

#[test]
fn status_before_the_first_commit_has_no_head() {
    let s = parse_status("# branch.oid (initial)\0# branch.head main\0");
    assert_eq!(s.head, None);
    assert_eq!(s.branch.as_deref(), Some("main"));
}

#[test]
fn log_keeps_subjects_with_odd_characters() {
    let raw = "abc\x1fp1 p2\x1fAna\x1fana@x\x1f1700000000\x1fFix: a | b ; c\x1e\ndef\x1f\x1fBo\x1fbo@x\x1f5\x1f\x1e\n";
    let log = parse_log(raw);
    assert_eq!(log.len(), 2);
    assert_eq!(log[0].parents, ["p1", "p2"]);
    assert_eq!(log[0].subject, "Fix: a | b ; c");
    assert!(log[1].parents.is_empty());
    assert_eq!(log[1].when, 5);
}

#[test]
fn blame_marks_lines_not_committed_yet() {
    let raw = "abcd 1 1 1\nauthor Ana\nauthor-mail <ana@x>\nauthor-time 10\nsummary First\n\tline one\n\
0000000000000000000000000000000000000000 2 2 1\nauthor Not Committed Yet\nauthor-mail <not.committed.yet>\nauthor-time 20\nsummary Version of a.txt from a.txt\n\tline two\n";
    let lines = parse_blame(raw);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].id.as_deref(), Some("abcd"));
    assert_eq!(lines[0].email, "ana@x");
    assert_eq!(lines[1].id, None);
}

#[test]
fn friendly_says_offline_and_login_plainly() {
    assert!(friendly("fatal: unable to access 'x': Could not resolve host: github.com").starts_with("Could not reach the server"));
    assert!(
        friendly("fatal: could not read Username for 'https://github.com': terminal prompts disabled")
            .starts_with("The server asked for a login")
    );
    assert_eq!(friendly("error: pathspec 'x' did not match\nhint: try this"), "pathspec 'x' did not match");
}

#[test]
fn install_command_follows_the_distribution() {
    assert_eq!(install_command_for("NAME=\"CachyOS Linux\"\nID=cachyos\nID_LIKE=arch\n"), Some("sudo pacman -S git"));
    assert_eq!(install_command_for("ID=linuxmint\nID_LIKE=\"ubuntu debian\"\n"), Some("sudo apt install git"));
    assert_eq!(install_command_for("ID=fedora\n"), Some("sudo dnf install git"));
    assert_eq!(install_command_for("ID=nixos\n"), None);
}

#[test]
fn a_repository_that_is_the_home_folder_keeps_only_projects_it_has_files_of() {
    let home = std::env::temp_dir().join(format!("kiln-git-home-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let project = home.join("games").join("moss");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join("a.txt"), "a\n").unwrap();
    init(&home).unwrap();
    assert!(larger_than(&project, &home).is_none());
    assert!(larger_than(&project, &home.join("games")).is_some(), "any other folder is a repository of projects");
    run(&home, &["add", "games/moss/a.txt"]).unwrap();
    assert!(larger_than(&project, &home).is_some());
    let _ = std::fs::remove_dir_all(home);
}
