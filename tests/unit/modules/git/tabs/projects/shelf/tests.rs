use super::*;

fn repo(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kiln-shelf-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    git::init(&d).unwrap();
    for (key, value) in [("user.name", "T"), ("user.email", "t@example.com")] {
        git::run(&d, &["config", key, value]).unwrap();
    }
    std::fs::write(d.join("kept.txt"), "one\n").unwrap();
    std::fs::write(d.join("gone.txt"), "two\n").unwrap();
    commit(&d, "base");
    d
}

fn commit(d: &Path, message: &str) {
    vcs::stage_all(d).unwrap();
    vcs::commit_staged(d, message, false).unwrap();
}

/// Work of every kind on the files of `repo`: an edit, a deletion, and a new file that is staged.
fn work(d: &Path) {
    std::fs::write(d.join("kept.txt"), "one\nmine\n").unwrap();
    let _ = std::fs::remove_file(d.join("gone.txt"));
    std::fs::write(d.join("new.txt"), "new\n").unwrap();
    vcs::stage(d, "new.txt").unwrap();
}

fn assert_back(d: &Path) {
    assert_eq!(std::fs::read_to_string(d.join("kept.txt")).unwrap(), "one\nmine\n");
    assert!(!d.join("gone.txt").exists());
    assert_eq!(std::fs::read_to_string(d.join("new.txt")).unwrap(), "new\n");
}

#[test]
fn every_kind_of_change_is_set_aside_and_comes_back() {
    let d = repo("kinds");
    fill(&d).unwrap();
    assert!(!filled(&d) && put_back(&d, true).is_none(), "nothing to set aside");
    for merged in [true, false] {
        work(&d);
        fill(&d).unwrap();
        assert!(filled(&d) && vcs::file_states(&d).is_empty(), "{:?}", vcs::file_states(&d));
        assert_eq!(put_back(&d, merged), Some(vec![]));
        assert_back(&d);
        assert!(!filled(&d));
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn work_comes_back_over_the_files_a_merge_brought() {
    let d = repo("over");
    work(&d);
    fill(&d).unwrap();
    std::fs::write(d.join("kept.txt"), "zero\none\n").unwrap();
    std::fs::write(d.join("gone.txt"), "two, changed\n").unwrap();
    commit(&d, "theirs");
    let notes = put_back(&d, true).unwrap();
    assert_eq!(std::fs::read_to_string(d.join("kept.txt")).unwrap(), "zero\none\nmine\n");
    // They changed what you deleted: nobody's work is lost.
    assert_eq!(std::fs::read_to_string(d.join("gone.txt")).unwrap(), "two, changed\n");
    assert!(notes.len() == 1 && notes[0].starts_with("gone.txt"), "{notes:?}");
    let _ = std::fs::remove_dir_all(d);
}
