//! Tests of merging branches, and of choosing between two versions.

mod common;

#[cfg(unix)]
use std::fs;
use std::path::{Path, PathBuf};

use kiln_git::merge::{Merged, Side, busy, conflicts, in_merge};
use tempfile::TempDir;

use common::{Words, git, read, said, save, start, state, subjects, write};

/// A repository in which the branches `main` and `other` both changed files. It is on `main`.
fn both(base: &[(&str, &str)], mine: &[(&str, &str)], theirs: &[(&str, &str)]) -> (TempDir, PathBuf) {
    let (place, at) = start(base);
    // As Kiln writes it for its own files.
    save(&at, &[(".gitattributes", "*.list merge=kiln\n")], "Rules");
    git(&at, &["switch", "-qc", "other"]);
    save(&at, theirs, "Theirs");
    git(&at, &["switch", "-q", "main"]);
    save(&at, mine, "Mine");
    (place, at)
}

fn clashes(at: &Path, words: &Words) -> Vec<String> {
    match words.repo(at).merge("other").unwrap() {
        Merged::Clashes(files) => files,
        other => panic!("{other:?}"),
    }
}

#[test]
fn both_sides_are_kept_where_they_do_not_clash() {
    let words = Words::default();
    let base = [("a.txt", "1\n2\n3\n4\n5\n"), ("w.list", "a\n")];
    let (_place, at) = both(
        &base,
        &[("a.txt", "one\n2\n3\n4\n5\n"), ("w.list", "a\nmine\n")],
        &[("a.txt", "1\n2\n3\n4\nfive\n"), ("w.list", "a\ntheirs\n"), ("new.txt", "n")],
    );
    let repo = words.repo(&at);
    let Merged::Done { commits, combined } = repo.merge("other").unwrap() else { panic!() };
    assert_eq!((commits.len(), commits[0].subject.as_str(), combined), (1, "Theirs", vec!["w.list".into()]));
    assert_eq!([read(&at, "a.txt"), read(&at, "w.list"), read(&at, "new.txt")], ["one\n2\n3\n4\nfive\n", "a\nmine\ntheirs\n", "n"]);
    assert_eq!((subjects(&at)[0].as_str(), state(&at)), ("Merge branch 'other'", String::new()));
    assert_eq!(repo.merge("other"), Ok(Merged::UpToDate));
    repo.switch("other").unwrap();
    assert!(matches!(repo.merge("main"), Ok(Merged::Done { .. })), "it only has to move forward");
    assert_eq!(git(&at, &["rev-parse", "main"]), git(&at, &["rev-parse", "other"]));
}

#[test]
fn a_merge_asks_to_commit_first() {
    let words = Words::default();
    let (_place, at) = both(&[("a.txt", "1"), ("b.txt", "1")], &[("a.txt", "2")], &[("c.txt", "2")]);
    let repo = words.repo(&at);
    write(at.join("b.txt"), "open");
    write(at.join("new.txt"), "new files are in nobody's way");
    write(at.join("own/x"), "nor are Kiln's own");
    assert_eq!(repo.merge("other"), Ok(Merged::CommitFirst(vec!["b.txt".into()])));
    assert_eq!((read(&at, "b.txt"), subjects(&at)[0].as_str(), busy(&at)), ("open".into(), "Mine", false));
    repo.commit(&["b.txt"], "Now").unwrap();
    assert!(matches!(repo.merge("other"), Ok(Merged::Done { .. })));
}

#[test]
fn a_clash_waits_for_the_user() {
    let words = Words::default();
    let (_place, at) = both(
        &[("a.txt", "0\n1\n2\n3\n4\n"), ("w.list", "a\n"), ("b.bin", "\0a")],
        &[("a.txt", "mine\n1\n2\n3\n4\n"), ("w.list", "a\nx\n"), ("b.bin", "\0mine")],
        &[("a.txt", "theirs\n1\n2\n3\nfour\n"), ("w.list", "a\ny\nmore\n"), ("b.bin", "\0theirs")],
    );
    let repo = words.repo(&at);
    assert_eq!(clashes(&at, &words), ["a.txt", "b.bin", "w.list"]);
    assert!(in_merge(&at));
    assert_eq!(read(&at, "a.txt"), "<<<<<<< yours\nmine\n=======\ntheirs\n>>>>>>> theirs\n1\n2\n3\nfour\n");
    assert_eq!((read(&at, "w.list"), read(&at, "b.bin")), ("a\nx\n".into(), "\0mine".into()), "nothing could open marks in these");
    assert_eq!(repo.clashes_in("w.list").unwrap(), ["x or y"]);
    assert!(repo.clashes_in("a.txt").unwrap().is_empty());

    // Everything that would mix with it is refused.
    let message = "Finish or cancel the merge first";
    assert_eq!([said(repo.merge("other")), said(repo.commit(&["a.txt"], "x")), said(repo.switch("other"))], [message; 3]);
    assert!(said(repo.finish_merge("Done")).starts_with("Choose a version"));
    assert!(said(repo.is_fixed("a.txt")).contains("marks"));

    repo.choose("a.txt", Side::Mine).unwrap();
    assert_eq!(read(&at, "a.txt"), "mine\n1\n2\n3\nfour\n", "their other change stays");
    repo.choose("w.list", Side::Mine).unwrap();
    assert_eq!(read(&at, "w.list"), "a\nx\nmore\n");
    assert!(said(repo.choose("w.list", Side::Theirs)).contains("does not clash any more"));
    write(at.join("b.bin"), "\0by hand");
    repo.is_fixed("b.bin").unwrap();
    assert!(words.kept.borrow().contains(&("w.list".into(), "a\ny\nmore\n".into())));
    write(at.join("a.txt"), "fixed later\n");
    write(at.join("later.txt"), "not of the merge");
    repo.finish_merge("Done").unwrap();
    assert_eq!((state(&at), read(&at, "a.txt")), ("?? later.txt\n".into(), "fixed later\n".into()));
    assert_eq!(git(&at, &["log", "-1", "--format=%an %s %p"]).split(' ').count(), 4, "a commit with two parents");
    assert!(!in_merge(&at));
    assert_eq!(said(repo.finish_merge("x")), "No merge is waiting any more");
}

#[test]
fn their_side_can_be_chosen_too() {
    let words = Words::default();
    let (_place, at) = both(
        &[("a.txt", "0\n1\n2\n3\n4\n"), ("gone.txt", "1"), ("kept.txt", "1")],
        &[("a.txt", "mine\n1\n2\n3\nfour\n"), ("gone.txt", "2"), ("kept.txt", "2")],
        &[("a.txt", "theirs\n1\n2\n3\n4\n")],
    );
    git(&at, &["switch", "-q", "other"]);
    git(&at, &["rm", "-q", "gone.txt", "kept.txt"]);
    git(&at, &["commit", "-qm", "Deleted"]);
    git(&at, &["switch", "-q", "main"]);
    let repo = words.repo(&at);
    assert_eq!(clashes(&at, &words), ["a.txt", "gone.txt", "kept.txt"]);
    repo.choose("a.txt", Side::Theirs).unwrap();
    repo.choose("gone.txt", Side::Theirs).unwrap();
    repo.choose("kept.txt", Side::Mine).unwrap();
    repo.finish_merge("Done").unwrap();
    assert_eq!((read(&at, "a.txt"), read(&at, "kept.txt")), ("theirs\n1\n2\n3\nfour\n".into(), "2".into()));
    assert!(!at.join("gone.txt").exists() && words.names().contains(&"gone.txt".to_string()));
}

#[test]
fn a_cancelled_merge_leaves_everything_as_before() {
    let words = Words::default();
    let (_place, at) = both(&[("a.txt", "0\n"), ("b.txt", "0\n")], &[("a.txt", "mine\n")], &[("a.txt", "theirs\n"), ("c.txt", "c\n")]);
    let repo = words.repo(&at);
    clashes(&at, &words);
    write(at.join("a.txt"), "by hand\n");
    repo.cancel_merge().unwrap();
    assert_eq!((state(&at), read(&at, "a.txt"), at.join("c.txt").exists(), busy(&at)), (String::new(), "mine\n".into(), false, false));
    assert_eq!(*words.kept.borrow(), [("a.txt".into(), "by hand\n".into())], "only what is in no commit");
    assert!(repo.cancel_merge().is_err());
}

#[test]
fn stored_work_comes_back_over_newer_work() {
    let words = Words::default();
    let (_place, at) = start(&[("a.txt", "1\n"), ("w.list", "a\n"), (".gitattributes", "*.list merge=kiln\n")]);
    let repo = words.repo(&at);
    assert_eq!(said(repo.store("Nothing")), "There is nothing to store");
    write(at.join("w.list"), "a\nstored\n");
    write(at.join("new.txt"), "new");
    write(at.join("own/x"), "x");
    repo.store("Later").unwrap();
    assert_eq!((state(&at), read(&at, "own/x")), ("?? own/x\n".into(), "x".into()), "Kiln's own files stay");
    save(&at, &[("w.list", "a\nnewer\n")], "Newer");
    let stored = repo.stored().unwrap();
    assert!(stored.len() == 1 && stored[0].name.ends_with("Later"));
    assert_eq!(repo.take_back(&stored[0].id), Ok(vec![]));
    assert_eq!((read(&at, "w.list"), read(&at, "new.txt")), ("a\nnewer\nstored\n".into(), "new".into()));
    assert!(repo.stored().unwrap().is_empty());
    assert!(words.kept.borrow().contains(&("w.list".into(), "a\nstored\n".into())), "the stored version is in no commit");
    commit_all(&at);

    write(at.join("a.txt"), "stored\n");
    repo.store("Clash").unwrap();
    save(&at, &[("a.txt", "newer\n")], "Newer");
    let id = repo.stored().unwrap()[0].id.clone();
    assert_eq!(repo.take_back(&id), Ok(vec!["a.txt".into()]));
    assert!(read(&at, "a.txt").starts_with("<<<<<<< newer\nnewer\n=======\nstored\n>>>>>>> stored"), "{}", read(&at, "a.txt"));
    assert!(said(repo.switch("main")).contains("each file that clashes"));
    repo.discard_all().unwrap();
    assert_eq!((read(&at, "a.txt"), repo.stored().unwrap().len()), ("newer\n".into(), 1), "a way out that loses nothing");
    repo.take_back(&id).unwrap();
    repo.choose("a.txt", Side::Theirs).unwrap();
    assert_eq!((read(&at, "a.txt"), conflicts(&at).len(), repo.stored().unwrap().len()), ("stored\n".into(), 0, 1));
    repo.forget(&id).unwrap();
    assert!(said(repo.forget(&id)).contains("not stored any more"));
}

fn commit_all(at: &Path) {
    common::commit(at, "All");
}

#[test]
fn stored_work_stays_when_a_new_file_of_it_cannot_come_back() {
    let words = Words::default();
    let (_place, at) = start(&[("w.list", "a\n"), (".gitattributes", "*.list merge=kiln\n")]);
    let repo = words.repo(&at);
    write(at.join("w.list"), "a\nstored\n");
    write(at.join("new.txt"), "stored");
    repo.store("Later").unwrap();
    save(&at, &[("w.list", "a\nnewer\n"), ("new.txt", "newer")], "Newer");
    let id = repo.stored().unwrap()[0].id.clone();
    assert!(said(repo.take_back(&id)).contains("new.txt is new in the stored work"));
    assert_eq!((read(&at, "new.txt"), read(&at, "w.list"), repo.stored().unwrap().len()), ("newer".into(), "a\nnewer\n".into(), 1));
}

#[test]
fn a_file_that_git_ignores_is_never_replaced() {
    let words = Words::default();
    let (_place, at) = start(&[("a.txt", "1"), (".gitignore", "*.cfg\n")]);
    let repo = words.repo(&at);
    repo.new_branch("other").unwrap();
    write(at.join("my.cfg"), "theirs");
    git(&at, &["add", "-f", "my.cfg"]);
    git(&at, &["commit", "-qm", "Config"]);
    git(&at, &["switch", "-q", "main"]);
    write(at.join("my.cfg"), "mine");
    for refused in [repo.switch("other"), repo.merge("other").map(|_| ()), repo.rebase("other").map(|_| ()), repo.go_back_to("other")] {
        let said = said(refused);
        assert!(said.contains("my.cfg") && said.contains("Nothing was changed"), "{said}");
    }
    assert!(said(repo.copy_commit("other")).contains("my.cfg"));
    save(&at, &[("b.txt", "1")], "Both have new ones now");
    assert!(said(repo.merge("other")).contains("my.cfg"));
    assert_eq!(read(&at, "my.cfg"), "mine");
    write(at.join("my.cfg"), "theirs");
    assert!(matches!(repo.merge("other"), Ok(Merged::Done { .. })), "the same text is no loss");
}

/// What a switch to the branch `other` says, after these files are written.
fn switching(at: &Path, words: &Words, files: &[(&str, &str)]) -> String {
    files.iter().for_each(|(name, text)| write(at.join(name), text));
    said(words.repo(at).switch("other"))
}

/// A repository that ignores what `rules` say, with a branch `other` that has these files all the same.
fn ignoring(rules: &str, theirs: &[(&str, &str)]) -> (TempDir, PathBuf) {
    let (place, at) = start(&[(".gitignore", rules)]);
    git(&at, &["switch", "-qc", "other"]);
    theirs.iter().for_each(|(name, text)| write(at.join(name), text));
    git(&at, &["add", "-Af"]);
    git(&at, &["commit", "-qm", "Theirs"]);
    git(&at, &["switch", "-q", "main"]);
    (place, at)
}

#[test]
fn an_ignored_file_is_found_wherever_it_is_in_the_way() {
    let words = Words::default();
    // A name with a pattern in it, and one with the same text.
    let (_place, at) = ignoring("*.log\n", &[("same.log", "same"), ("[1].log", "theirs"), ("new.log", "new")]);
    let why = switching(&at, &words, &[("same.log", "same"), ("[1].log", "mine")]);
    assert!(why.contains("[1].log") && !why.contains("same.log") && !why.contains("new.log"), "{why}");
    // A repository in an ignored folder.
    let (_place, at) = ignoring("vend/\n", &[("vend/f", "theirs"), ("vend/g", "theirs")]);
    write(at.join("vend/f"), "mine");
    git(&at, &["init", "-q", "vend"]);
    let why = switching(&at, &words, &[]);
    assert!(why.contains("vend/f") && !why.contains("vend/g"), "{why}");
    // A file where a folder comes, and a folder where a file comes.
    let (_place, at) = ignoring("*.log\nout\n", &[("out/one", "theirs"), ("logs", "theirs")]);
    let why = switching(&at, &words, &[("out", "mine"), ("logs/x.log", "mine")]);
    assert!(why.contains("out") && why.contains("logs/x.log"), "{why}");
}

#[test]
fn a_file_that_came_and_went_is_in_the_way_of_remade_commits() {
    let words = Words::default();
    let (_place, at) = start(&[("a.txt", "1")]);
    save(&at, &[("save.log", "old")], "Came");
    git(&at, &["rm", "-q", "save.log"]);
    save(&at, &[(".gitignore", "*.log\n")], "Went");
    write(at.join("save.log"), "mine");
    let list = kiln_git::rewrite::steps(&at, 2).unwrap();
    let why = said(words.repo(&at).rewrite(&[list[1].clone(), list[0].clone()]));
    assert!(why.contains("save.log"), "{why}");
    assert_eq!((read(&at, "save.log"), subjects(&at)[0].as_str()), ("mine".into(), "Went"));
}

#[test]
fn a_file_taken_out_of_git_does_not_stop_a_merge() {
    let words = Words::default();
    let (_place, at) = start(&[("own.cfg", "common"), ("a.txt", "a")]);
    git(&at, &["switch", "-qc", "other"]);
    save(&at, &[("a.txt", "theirs")], "Theirs");
    git(&at, &["switch", "-q", "main"]);
    git(&at, &["rm", "-q", "--cached", "own.cfg"]);
    save(&at, &[(".gitignore", "own.cfg\n"), ("own.cfg", "mine")], "Mine");
    assert!(matches!(words.repo(&at).merge("other"), Ok(Merged::Done { .. })));
    assert_eq!((read(&at, "own.cfg"), read(&at, "a.txt")), ("mine".into(), "theirs".into()));
}

#[test]
fn a_file_both_added_is_asked_about() {
    let words = Words::default();
    let (_place, at) = both(&[("a.txt", "1")], &[("new.txt", "mine\n")], &[("new.txt", "theirs\n")]);
    assert_eq!(clashes(&at, &words), ["new.txt"]);
    assert_eq!(read(&at, "new.txt"), "<<<<<<< yours\nmine\n=======\ntheirs\n>>>>>>> theirs\n");
}

#[test]
fn a_rebase_started_in_a_terminal_is_left_alone() {
    let words = Words::default();
    let (_place, at) = both(&[("a.txt", "1\n")], &[("a.txt", "mine\n")], &[("a.txt", "theirs\n")]);
    let repo = words.repo(&at);
    assert!(kiln_git::run::Git::at(&at, ["rebase", "-q", "other"]).text().is_err());
    let refused = [said(repo.rebase("other")), said(repo.merge("other")), said(repo.cancel_merge()), said(repo.finish_merge("x"))];
    assert!(refused.iter().all(|why| why.contains("rebase") || why.contains("No merge")), "{refused:?}");
    assert!(busy(&at) && !in_merge(&at));
}

#[test]
fn what_another_program_left_is_put_together() {
    let words = Words::default();
    let both_new = [("w.list", "a\nmine\n"), ("o.list", "a\nmine\n")];
    let (_place, at) = both(&[("w.list", "a\n"), ("o.list", "a\n")], &both_new, &[("w.list", "a\nt\n"), ("o.list", "a\nt\n")]);
    assert!(kiln_git::run::Git::at(&at, ["merge", "-q", "other"]).text().is_err());
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
    std::fs::File::options().append(true).open(at.join("o.list")).unwrap().set_modified(later).unwrap();
    let by_hand = read(&at, "o.list");
    assert_eq!(words.repo(&at).combine_waiting(), Ok(vec!["o.list".into()]));
    assert_eq!((read(&at, "w.list"), read(&at, "o.list")), ("a\nmine\nt\n".into(), by_hand));
}

/// Files that can be put together, but not be written.
struct Stuck<'a>(&'a Path);

impl kiln_git::repo::Files for Stuck<'_> {
    fn keep(&self, _: &str, _: &[u8]) -> kiln_git::run::Result<()> {
        Ok(())
    }

    fn merge(&self, file: &str, _: Option<&[u8]>, _: &[u8], _: &[u8]) -> Option<kiln_git::repo::Combined> {
        // A folder in its place cannot be written as a file.
        std::fs::remove_file(self.0.join(file)).unwrap();
        std::fs::create_dir(self.0.join(file)).unwrap();
        Some(kiln_git::repo::Combined { bytes: b"x".into(), ..Default::default() })
    }
}

#[test]
fn a_job_that_fails_halfway_changes_nothing() {
    let (_place, at) = both(&[("w.list", "a\n")], &[("w.list", "a\nmine\n")], &[("w.list", "a\ntheirs\n")]);
    let repo = kiln_git::repo::Repo { folder: &at, me: None, files: &Stuck(&at) };
    for failed in [repo.copy_commit("other").map(|_| ()), repo.rebase("other").map(|_| ())] {
        assert!(said(failed).contains("w.list"));
        repo.ready().unwrap();
        assert_eq!((state(&at), read(&at, "w.list"), subjects(&at)[0].as_str()), (String::new(), "a\nmine\n".into(), "Mine"));
    }
}

#[test]
fn a_clash_can_be_settled_in_a_folder_of_a_larger_repository() {
    let words = Words::default();
    let (_place, top) = both(&[("game/a.txt", "1\n")], &[("game/a.txt", "mine\n")], &[("game/a.txt", "theirs\n")]);
    assert!(kiln_git::run::Git::at(&top, ["merge", "-q", "other"]).text().is_err());
    let game = top.join("game");
    let repo = words.repo(&game);
    assert_eq!(conflicts(&game), ["a.txt"]);
    repo.choose("a.txt", Side::Theirs).unwrap();
    assert_eq!(read(&game, "a.txt"), "theirs\n");
    assert!(repo.finish_merge("Done").is_err() && repo.cancel_merge().is_err() && busy(&top));
}

#[cfg(unix)]
#[test]
fn a_link_is_never_written_through() {
    let words = Words::default();
    let (_place, at) = start(&[("one", "1"), ("two", "2"), ("three", "3")]);
    let link = |to: &str| {
        let _ = fs::remove_file(at.join("link"));
        std::os::unix::fs::symlink(to, at.join("link")).unwrap();
        common::commit(&at, to);
    };
    link("one");
    git(&at, &["switch", "-qc", "other"]);
    link("two");
    git(&at, &["switch", "-q", "main"]);
    link("three");
    assert_eq!(clashes(&at, &words), ["link"]);
    words.repo(&at).choose("link", Side::Theirs).unwrap();
    assert_eq!(fs::read_link(at.join("link")).unwrap(), Path::new("two"));
    assert_eq!([read(&at, "one"), read(&at, "two"), read(&at, "three")], ["1", "2", "3"]);
}
