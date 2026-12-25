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
    assert!(!filled(&d) && put_back(&d).is_none(), "nothing to set aside");
    for _ in 0..2 {
        work(&d);
        fill(&d).unwrap();
        assert!(filled(&d) && vcs::file_states(&d).is_empty(), "{:?}", vcs::file_states(&d));
        assert_eq!(put_back(&d), Some(vec![]));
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
    let notes = put_back(&d).unwrap();
    assert_eq!(std::fs::read_to_string(d.join("kept.txt")).unwrap(), "zero\none\nmine\n");
    // They changed what you deleted: nobody's work is lost.
    assert_eq!(std::fs::read_to_string(d.join("gone.txt")).unwrap(), "two, changed\n");
    assert!(notes.len() == 1 && notes[0].starts_with("gone.txt"), "{notes:?}");
    let _ = std::fs::remove_dir_all(d);
}

/// Every version of `file` in the rescue folder that `put_back` made.
fn older(d: &Path, file: &str) -> Vec<String> {
    let folders = std::fs::read_dir(d.join(".git").join(vcs::RESCUE)).unwrap().flatten();
    folders.filter_map(|e| std::fs::read_to_string(e.path().join(format!("older-{file}"))).ok()).collect()
}

#[test]
fn an_edit_made_since_is_never_written_over() {
    let d = repo("newer");
    work(&d);
    fill(&d).unwrap();
    std::fs::write(d.join("kept.txt"), "written later\n").unwrap();
    std::fs::write(d.join("new.txt"), "also later\n").unwrap();
    let notes = put_back(&d).unwrap();
    assert_eq!(std::fs::read_to_string(d.join("kept.txt")).unwrap(), "written later\n");
    assert_eq!(std::fs::read_to_string(d.join("new.txt")).unwrap(), "also later\n");
    assert!(!d.join("gone.txt").exists(), "an untouched file still gets its work back");
    assert_eq!((older(&d, "kept.txt"), older(&d, "new.txt")), (vec!["one\nmine\n".into()], vec!["new\n".into()]));
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert!(!filled(&d));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn work_that_is_set_aside_is_never_replaced() {
    let d = repo("twice");
    work(&d);
    fill(&d).unwrap();
    std::fs::write(d.join("kept.txt"), "second\n").unwrap();
    assert!(fill(&d).is_err());
    assert_eq!(std::fs::read_to_string(d.join("kept.txt")).unwrap(), "second\n");
    assert_eq!(read(&folder(&d).unwrap()).unwrap().len(), 3);
    // One that cannot be read is moved out of the way, not deleted.
    let list = folder(&d).unwrap().join(LIST);
    std::fs::write(&list, "{ half").unwrap();
    settle(&d).unwrap();
    let kept = |e: &std::fs::DirEntry| e.file_name().to_string_lossy().starts_with("kiln-shelf-") && e.path().join(LIST).is_file();
    assert_eq!(std::fs::read_dir(d.join(".git")).unwrap().flatten().filter(kept).count(), 1);
    let _ = std::fs::remove_dir_all(d);
}

#[cfg(unix)]
#[test]
fn a_link_is_never_written_through() {
    let d = repo("link");
    std::os::unix::fs::symlink("kept.txt", d.join("link")).unwrap();
    commit(&d, "a link");
    std::fs::remove_file(d.join("link")).unwrap();
    std::os::unix::fs::symlink("gone.txt", d.join("link")).unwrap();
    assert!(fill(&d).is_err() && !filled(&d));
    assert_eq!(std::fs::read_to_string(d.join("gone.txt")).unwrap(), "two\n");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_task_can_hold_the_project_and_call_what_holds_it_too() {
    let outer = hold();
    let inner = hold_if_free();
    assert!(inner.is_some() && moving());
    drop(inner);
    let elsewhere = std::thread::spawn(|| hold_if_free().is_some());
    assert!(!elsewhere.join().unwrap(), "another thread waits until the task is done");
    drop(outer);
    let _again = hold();
}

#[test]
fn a_project_that_waits_for_its_turn_counts_as_changing() {
    let first = hold();
    let next = std::thread::spawn(|| drop(hold()));
    assert!(moving() && !next.is_finished());
    drop(first);
    next.join().unwrap();
}
