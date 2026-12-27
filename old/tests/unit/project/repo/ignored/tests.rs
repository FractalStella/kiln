use super::*;

/// A repository with `a.txt` and a `.gitignore` committed.
fn repo(rules: &str) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    git::run_command(git::bare().args(["init", "-q", "-b", "main"]).arg(d.path())).unwrap();
    for (key, value) in [("user.name", "T"), ("user.email", "t@example.com"), ("core.autocrlf", "false")] {
        git::run(d.path(), &["config", key, value]).unwrap();
    }
    commit(d.path(), &[(".gitignore", rules), ("a.txt", "a\n")]);
    d
}

/// Commits `files`, also ignored ones.
fn commit(d: &Path, files: &[(&str, &str)]) {
    for (file, text) in files {
        write(d, file, text);
        git::run(d, &["add", "-f", "--", file]).unwrap();
    }
    git::run(d, &["commit", "-q", "-m", "work"]).unwrap();
}

fn write(d: &Path, file: &str, text: &str) {
    let to = d.join(file);
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    std::fs::write(to, text).unwrap();
}

/// A commit with `theirs` on the branch `other`, while `main` is checked out without them.
fn other(d: &Path, theirs: &[(&str, &str)]) {
    git::run(d, &["switch", "-q", "-c", "other"]).unwrap();
    commit(d, theirs);
    git::run(d, &["switch", "-q", "main"]).unwrap();
}

fn lost(d: &Path) -> String {
    spare(d, "HEAD", "other", "switch").err().map(|e| e.to_string()).unwrap_or_default()
}

#[test]
fn only_an_ignored_file_with_another_text_is_in_the_way() {
    let d = repo("*.log\n");
    let d = d.path();
    commit(d, &[("1.log", "kept in git\n")]);
    other(d, &[("same.log", "same\n"), ("odd [1].log", "theirs\n"), ("[1].log", "theirs\n"), ("new.log", "new\n"), ("a.txt", "theirs\n")]);
    write(d, "same.log", "same\n");
    write(d, "a.txt", "edited\n");
    assert_eq!(lost(d), "");
    write(d, "odd [1].log", "mine\n");
    write(d, "[1].log", "mine\n");
    let why = lost(d);
    assert!(why.starts_with("The switch would replace files that git ignores here: [1].log, odd [1].log. Nothing was changed"), "{why}");
}

#[test]
fn a_repository_in_an_ignored_folder_is_looked_into() {
    let d = repo("vend/\n");
    let d = d.path();
    other(d, &[("vend/f", "theirs\n"), ("vend/g", "theirs\n")]);
    write(d, "vend/f", "mine\n");
    git::run_command(git::bare().args(["init", "-q"]).arg(d.join("vend"))).unwrap();
    let why = lost(d);
    assert!(why.contains("here: vend/f. Nothing"), "{why}");
}

#[test]
fn a_folder_and_a_file_of_one_name_replace_each_other() {
    let d = repo("*.log\nout\n");
    let d = d.path();
    other(d, &[("out/one", "theirs\n"), ("logs", "theirs\n")]);
    write(d, "out", "mine\n");
    write(d, "logs/x.log", "mine\n");
    let why = lost(d);
    assert!(why.contains("here: out, logs/x.log. Nothing"), "{why}");
}

#[test]
fn a_file_that_came_and_went_counts_when_its_commits_are_made_again() {
    let d = repo("*.log\n");
    let d = d.path();
    commit(d, &[("save.log", "old\n")]);
    git::run(d, &["rm", "-q", "save.log"]).unwrap();
    git::run(d, &["commit", "-q", "-m", "gone"]).unwrap();
    spare_replayed(d, "HEAD~2..HEAD", "rewrite").unwrap();
    write(d, "save.log", "mine\n");
    spare(d, "HEAD~2", "HEAD", "switch").unwrap();
    let why = spare_replayed(d, "HEAD~2..HEAD", "rewrite").unwrap_err().to_string();
    assert!(why.contains("The rewrite would replace") && why.contains("save.log"), "{why}");
}
