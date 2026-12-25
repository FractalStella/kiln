// A project that is one folder of a larger repository: its own files are seen and committed, and the rest is left alone.
use super::super::{core, net};
use super::*;
use std::path::PathBuf;

struct Larger(PathBuf);
impl Drop for Larger {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
impl Larger {
    /// Two games in one repository, both committed.
    fn new(tag: &str) -> Larger {
        let top = std::env::temp_dir().join(format!("kiln-larger-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        for game in ["one", "two"] {
            std::fs::create_dir_all(top.join("games").join(game)).unwrap();
            std::fs::write(top.join("games").join(game).join("a.txt"), "a\n").unwrap();
        }
        git::init(&top).unwrap();
        let r = Larger(top);
        r.git(&["config", "user.name", "T"]);
        r.git(&["config", "user.email", "t@example.com"]);
        r.git(&["add", "-A"]);
        r.git(&["commit", "-q", "-m", "both games"]);
        r
    }
    fn git(&self, args: &[&str]) -> String {
        git::run(&self.0, args).unwrap().trim().to_string()
    }
    fn one(&self) -> PathBuf {
        self.0.join("games").join("one")
    }
    fn two(&self) -> PathBuf {
        self.0.join("games").join("two")
    }
}

fn paths(files: &[FileState]) -> Vec<&str> {
    files.iter().map(|f| f.path.as_str()).collect()
}

#[test]
fn a_folder_of_a_larger_repository_is_tracked_there() {
    let r = Larger::new("place");
    assert_eq!(git::larger(&r.one()).unwrap().canonicalize().unwrap(), r.0.canonicalize().unwrap());
    assert!(git::larger(&r.0).is_none() && git::tracked(&r.0));
    git::track(&r.one()).unwrap();
    assert!(!r.one().join(".git").exists());
    assert!(core::in_workspace(&r.one()).is_git);
    // A folder that the larger one ignores can have a repository of its own.
    std::fs::write(r.0.join(".gitignore"), "/apart/\n").unwrap();
    let apart = r.0.join("apart");
    std::fs::create_dir_all(&apart).unwrap();
    assert!(!git::tracked(&apart));
    git::track(&apart).unwrap();
    assert!(apart.join(".git").exists() && git::larger(&apart).is_none());
}

#[test]
fn only_the_files_of_the_folder_are_seen_and_committed() {
    let r = Larger::new("commit");
    let one = r.one();
    std::fs::write(r.two().join("a.txt"), "staged elsewhere\n").unwrap();
    r.git(&["add", "-A"]);
    std::fs::create_dir_all(one.join("art")).unwrap();
    std::fs::write(one.join("art").join("new é.txt"), "new\n").unwrap();
    std::fs::write(one.join("left out.txt"), "later\n").unwrap();
    r.git(&["mv", "games/one/a.txt", "games/one/b.txt"]);
    let shown = standing(&one).unwrap().files;
    assert_eq!(paths(&shown), ["b.txt", "art/new é.txt", "left out.txt"]);
    assert_eq!(shown[0].from.as_deref(), Some("a.txt"));
    assert_eq!(git::status(&one).unwrap().changes.len(), 3);
    assert!(diff(&one, "art/new é.txt", None).unwrap().contains("+new"));
    stage_only(&one, &["a.txt", "b.txt", "art/new é.txt"].into(), false).unwrap();
    commit_staged(&one, "one", false).unwrap();
    assert_eq!(
        r.git(&["ls-tree", "-r", "--name-only", "-z", "HEAD"]).replace('\0', " ").trim(),
        "games/one/art/new é.txt games/one/b.txt games/two/a.txt"
    );
    assert_eq!(r.git(&["show", "HEAD:games/two/a.txt"]), "a");
    assert_eq!(r.git(&["diff", "--cached", "--name-only"]), "games/two/a.txt");
    assert_eq!(paths(&changes(&one).unwrap()), ["left out.txt"]);
    // With nothing ticked here, what is staged elsewhere is not a commit.
    assert!(commit_staged(&one, "nothing", false).is_err());
    // The last commit is ours, so its message can change; the one before has both games in it.
    commit_staged(&one, "one, said better", true).unwrap();
    assert_eq!(r.git(&["diff", "--cached", "--name-only"]), "games/two/a.txt");
    assert_eq!(core::graph(&one, 10).iter().map(|row| row.subject.as_str()).collect::<Vec<_>>(), ["one, said better", "both games"]);
    assert!(commit_staged(&r.two(), "not ours", true).is_err());
}

#[test]
fn a_file_that_leaves_the_repository_is_not_committed_as_it_is_on_the_disk() {
    let r = Larger::new("leaves");
    let one = r.one();
    for elsewhere in [false, true] {
        std::fs::write(one.join("local.cfg"), "before\n").unwrap();
        r.git(&["add", "-f", "games/one/local.cfg"]);
        r.git(&["commit", "-q", "-m", "too much"]);
        if elsewhere {
            std::fs::write(r.two().join("a.txt"), "staged elsewhere\n").unwrap();
            std::fs::write(r.two().join("new.txt"), "staged elsewhere\n").unwrap();
            r.git(&["add", "games/two"]);
        }
        r.git(&["rm", "-q", "--cached", "games/one/local.cfg"]);
        std::fs::write(one.join(".gitignore"), format!("local.cfg\n# {elsewhere}\n")).unwrap();
        std::fs::write(one.join("local.cfg"), "a password\n").unwrap();
        stage_only(&one, &[".gitignore", "local.cfg"].into(), false).unwrap();
        commit_staged(&one, "keep it here", false).unwrap();
        assert_eq!(r.git(&["show", "--format=", "--name-status", "HEAD", "--", "games/one/local.cfg"]), "D\tgames/one/local.cfg");
        assert_eq!(std::fs::read_to_string(one.join("local.cfg")).unwrap(), "a password\n");
        assert!(changes(&one).unwrap().is_empty());
    }
    assert_eq!(r.git(&["ls-tree", "-r", "--name-only", "HEAD", "games/two"]), "games/two/a.txt");
    assert_eq!(r.git(&["show", "HEAD:games/two/a.txt"]), "a");
    assert_eq!(paths(&changes(&r.two()).unwrap()), ["a.txt", "new.txt"]);
    let left = std::fs::read_dir(r.0.join(".git")).unwrap().flatten();
    assert!(!left.into_iter().any(|f| f.file_name().to_string_lossy().starts_with("kiln-index")));
}

#[test]
fn discard_puts_back_only_the_folder() {
    let r = Larger::new("discard");
    for game in [r.one(), r.two()] {
        std::fs::write(game.join("a.txt"), "changed\n").unwrap();
        std::fs::write(game.join("new.txt"), "new\n").unwrap();
    }
    discard(&r.one(), "a.txt").unwrap();
    assert_eq!(std::fs::read_to_string(r.one().join("a.txt")).unwrap(), "a\n");
    discard_all(&r.one()).unwrap();
    assert!(changes(&r.one()).unwrap().is_empty() && !r.one().join("new.txt").exists());
    assert_eq!(paths(&changes(&r.two()).unwrap()), ["a.txt", "new.txt"]);
}

#[test]
fn what_would_change_the_whole_repository_is_refused() {
    let r = Larger::new("refused");
    let one = r.one();
    r.git(&["branch", "other"]);
    std::fs::write(r.two().join("a.txt"), "unsaved\n").unwrap();
    let refused = [
        reset_hard(&one, "HEAD"),
        revert_commit(&one, "HEAD").map(|_| ()),
        cherry_pick(&one, "HEAD").map(|_| ()),
        stash_save(&one, "later"),
        merge(&one, "other").map(|_| ()),
        rebase(&one, "other").map(|_| ()),
        net::checkout(&one, "other"),
        net::new_branch(&one, "fresh"),
        net::create_repo("", &one, true).map(|_| ()),
        super::super::history::rewrite(&one, &[]).map(|_| ()),
    ];
    for done in refused {
        assert!(format!("{:#}", done.unwrap_err()).contains("one folder of the repository"));
    }
    assert_eq!(std::fs::read_to_string(r.two().join("a.txt")).unwrap(), "unsaved\n");
}

#[test]
fn a_pull_moves_the_repository_forward_but_does_not_merge() {
    let origin = Larger::new("origin");
    let top = std::env::temp_dir().join(format!("kiln-larger-pull-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&top);
    git::run_command(git::bare().args(["clone", "-q"]).arg(&origin.0).arg(&top)).unwrap();
    let mine = Larger(top);
    mine.git(&["config", "user.name", "T"]);
    mine.git(&["config", "user.email", "t@example.com"]);
    let theirs = |text: &str| {
        std::fs::write(origin.two().join("a.txt"), text).unwrap();
        origin.git(&["commit", "-q", "-a", "-m", "theirs"]);
    };
    theirs("theirs\n");
    std::fs::write(mine.one().join("a.txt"), "unsaved\n").unwrap();
    net::pull(&mine.one()).unwrap();
    assert_eq!(std::fs::read_to_string(mine.two().join("a.txt")).unwrap(), "theirs\n");
    assert_eq!(std::fs::read_to_string(mine.one().join("a.txt")).unwrap(), "unsaved\n");
    stage_only(&mine.one(), &["a.txt"].into(), false).unwrap();
    commit_staged(&mine.one(), "mine", false).unwrap();
    theirs("again\n");
    assert!(format!("{:#}", net::pull(&mine.one()).unwrap_err()).contains("this pull is a merge"));
    assert!(no_pull(Some(&mine.0), 1, 1).is_some() && no_pull(Some(&mine.0), 0, 1).is_none() && no_pull(None, 1, 1).is_none());
    assert!(!git::busy(&mine.0) && changes(&mine.0).unwrap().is_empty());
}

#[test]
fn a_file_both_sides_changed_can_be_settled_in_the_folder() {
    let r = Larger::new("clash");
    r.git(&["switch", "-q", "-c", "other"]);
    for (branch, text) in [("other", "theirs\n"), ("mine", "mine\n")] {
        if branch == "mine" {
            r.git(&["switch", "-q", "-c", "mine", "other^"]);
        }
        std::fs::write(r.one().join("a.txt"), text).unwrap();
        r.git(&["commit", "-q", "-a", "-m", branch]);
    }
    assert!(git::run(&r.0, &["merge", "-q", "other"]).is_err());
    assert_eq!(git::conflicts(&r.one()), ["a.txt"]);
    resolve(&r.one(), "a.txt", "theirs").unwrap();
    assert_eq!(std::fs::read_to_string(r.one().join("a.txt")).unwrap(), "theirs\n");
    assert!(finish_merge(&r.one(), "done").is_err() && merge_abort(&r.one()).is_err() && git::busy(&r.0));
}
