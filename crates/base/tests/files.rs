use kiln_base::files::*;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::time::{Duration, SystemTime};

/// Makes a temporary folder with these files, each holding its own path as text.
fn folder(files: &[&str]) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    for file in files {
        let path = root.path().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, file).unwrap();
    }
    root
}

/// The paths of the files under `root`, written with `/`.
fn names(root: &Path, files: &[std::path::PathBuf]) -> Vec<String> {
    files.iter().map(|file| slashed(file.strip_prefix(root).unwrap())).collect()
}

#[test]
fn a_save_replaces_the_file_and_leaves_nothing_else() {
    let root = folder(&[]);
    let file = root.path().join("new folder/scene.tscn");
    save_file(&file, "one").unwrap();
    save_file(&file, "two").unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "two");
    assert_eq!(fs::read_dir(file.parent().unwrap()).unwrap().count(), 1);
}

#[cfg(unix)]
#[test]
fn the_longest_file_name_can_be_saved() {
    let root = folder(&[]);
    let file = root.path().join("a".repeat(255));
    save_file(&file, "x").unwrap();
    assert!(file.exists());
}

#[test]
fn a_save_that_fails_keeps_the_old_file() {
    let root = folder(&["a.txt"]);
    let file = root.path().join("a.txt");
    let failed = save_with(&file, |new| {
        new.write_all(b"half")?;
        Err(std::io::Error::other("no more room"))
    });
    assert!(failed.is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), "a.txt");
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
}

#[test]
fn a_read_only_file_is_not_replaced() {
    let root = folder(&["a.txt"]);
    let file = root.path().join("a.txt");
    let mut permissions = fs::metadata(&file).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&file, permissions.clone()).unwrap();
    assert!(save_file(&file, "new").is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), "a.txt");
    // Windows cannot delete the test folder otherwise.
    #[cfg(windows)]
    #[allow(clippy::permissions_set_readonly_false)]
    {
        permissions.set_readonly(false);
        fs::set_permissions(&file, permissions).unwrap();
    }
}

#[cfg(unix)]
#[test]
fn a_save_keeps_permissions_and_links() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let root = folder(&["run.sh"]);
    let (file, link, new) = (root.path().join("run.sh"), root.path().join("link.sh"), root.path().join("new.txt"));
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    symlink(&file, &link).unwrap();
    save_file(&link, "new").unwrap();
    assert!(link.is_symlink(), "the link stays a link");
    assert_eq!(fs::read_to_string(&file).unwrap(), "new");
    assert_eq!(mode(&file), 0o755);
    save_file(&new, "x").unwrap();
    assert_eq!(mode(&new), 0o644, "others can read a new file");
}

#[cfg(windows)]
#[test]
fn a_save_waits_for_a_program_that_holds_the_file_for_a_moment() {
    use std::os::windows::fs::OpenOptionsExt;
    let root = folder(&["a.txt"]);
    let file = root.path().join("a.txt");
    // Like an antivirus: others may read the file, not replace it.
    let held = fs::OpenOptions::new().read(true).share_mode(1).open(&file).unwrap();
    let holder = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(80));
        drop(held);
    });
    save_file(&file, "new").unwrap();
    holder.join().unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "new");
}

#[test]
fn json_is_saved_so_that_people_can_read_it() {
    let root = folder(&[]);
    let file = root.path().join("settings/a.json");
    save_json(&file, &serde_json::json!({ "size": [1, 2] })).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "{\n  \"size\": [\n    1,\n    2\n  ]\n}");
}

#[test]
fn only_a_missing_file_reads_as_empty() {
    let root = folder(&["a.txt"]);
    assert_eq!(read_or_empty(root.path().join("a.txt")).unwrap(), "a.txt");
    assert_eq!(read_or_empty(root.path().join("none.txt")).unwrap(), "");
    assert!(read_or_empty(root.path()).is_err(), "a folder");
}

#[test]
fn a_text_is_saved_only_when_it_changes() {
    let root = folder(&[]);
    let file = root.path().join("a.txt");
    assert!(edit_text(&file, |old| format!("{old}a")).unwrap(), "a missing file starts empty");
    assert!(!edit_text(&file, str::to_string).unwrap());
    assert_eq!(fs::read_to_string(&file).unwrap(), "a");
    fs::write(&file, [0xff, 0xfe, 0x00]).unwrap();
    assert!(edit_text(&file, |old| format!("{old}b")).is_err());
    assert_eq!(fs::read(&file).unwrap(), [0xff, 0xfe, 0x00], "a file that is not text stays as it is");
}

#[test]
fn a_folder_is_listed_with_its_subfolders() {
    let root = folder(&["b.gd", "a/z.gd", "a/deep/y.png", ".git/x.gd", ".hidden.gd"]);
    let listed = files_in(root.path(), |name| name.starts_with('.'), |path| has_ext(path, &["gd"]));
    assert_eq!(names(root.path(), &listed), ["a/z.gd", "b.gd"]);
    assert_eq!(files_in(root.path(), |_| false, |_| true).len(), 5);
    assert!(files_in(&root.path().join("none"), |_| false, |_| true).is_empty());
    assert!(files_in(&root.path().join("b.gd"), |_| false, |_| true).is_empty(), "a file is not a folder");
    let hidden = root.path().join(".git");
    assert_eq!(files_in(&hidden, |name| name.starts_with('.'), |_| true).len(), 1, "the folder asked for is never skipped");
}

#[test]
fn a_copied_folder_leaves_out_what_is_skipped() {
    let root = folder(&["game/art/deep/a.png", "game/builds/game.zip"]);
    fs::create_dir(root.path().join("game/empty")).unwrap();
    let to = root.path().join("new/copy");
    copy_folder(&root.path().join("game"), &to, |path| path.ends_with("builds")).unwrap();
    assert_eq!(names(&to, &files_in(&to, |_| false, |_| true)), ["art/deep/a.png"]);
    assert_eq!(fs::read_to_string(to.join("art/deep/a.png")).unwrap(), "game/art/deep/a.png");
    assert!(to.join("empty").is_dir());
    assert!(copy_folder(&root.path().join("none"), &to, |_| false).is_err());
}

#[test]
fn a_copy_inside_the_folder_itself_ends() {
    let root = folder(&["a.txt"]);
    let to = root.path().join("backup");
    copy_folder(root.path(), &to, |_| false).unwrap();
    assert_eq!(names(&to, &files_in(&to, |_| false, |_| true)), ["a.txt"]);
}

#[test]
fn a_folder_is_never_copied_onto_itself() {
    let root = folder(&["a.txt"]);
    assert!(copy_folder(root.path(), root.path(), |_| false).is_err());
    assert_eq!(fs::read_to_string(root.path().join("a.txt")).unwrap(), "a.txt");
}

#[cfg(unix)]
#[test]
fn links_are_followed_except_dead_ones_and_ones_that_lead_back() {
    use std::os::unix::fs::symlink;
    let root = folder(&["shared/s.gd", "game/art/a.gd", "outside.gd"]);
    let (shared, game) = (root.path().join("shared"), root.path().join("game"));
    symlink(&shared, game.join("addon")).unwrap();
    symlink(&game, game.join("art/loop")).unwrap();
    symlink(root.path(), game.join("art/above")).unwrap();
    symlink(root.path().join("gone"), game.join("dead")).unwrap();
    symlink(game.join("art"), shared.join("back")).unwrap();
    let to = root.path().join("copy");
    copy_folder(&game, &to, |_| false).unwrap();
    let expected = ["addon/back/a.gd", "addon/s.gd", "art/a.gd"];
    assert_eq!(names(&to, &files_in(&to, |_| false, |_| true)), expected);
    assert_eq!(names(&game, &files_in(&game, |_| false, |_| true)), expected);
}

#[test]
fn an_extension_counts_in_capitals_too() {
    assert!(has_ext(Path::new("art/Hero.PNG"), &["jpg", "png"]));
    for other in ["hero.png.bak", "png", ".png", "hero"] {
        assert!(!has_ext(Path::new(other), &["png"]), "{other}");
    }
}

#[test]
fn the_time_of_a_file_is_when_it_was_saved() {
    let root = folder(&["a.txt"]);
    let written = written_at(&root.path().join("a.txt")).unwrap();
    // Some disks keep whole seconds only.
    assert!(SystemTime::now() + Duration::from_secs(2) > written);
    assert!(written > SystemTime::now() - Duration::from_secs(60));
    assert_eq!(written_at(&root.path().join("none.txt")), None);
}

#[test]
fn a_path_is_written_the_same_on_every_system() {
    assert_eq!(slashed(&Path::new("art").join("hero.png")), "art/hero.png");
    assert_eq!(slashed(Path::new(r"C:\art\hero.png")), "C:/art/hero.png");
}

#[test]
fn a_folder_or_a_file_is_deleted_whole_and_leaves_nothing_behind() {
    let root = folder(&["a/b/c", "a/d", "e", "f"]);
    delete_whole(&root.path().join("a")).unwrap();
    delete_whole(&root.path().join("e")).unwrap();
    assert!(delete_whole(&root.path().join("e")).is_err());
    let left: Vec<_> = fs::read_dir(root.path()).unwrap().map(|entry| entry.unwrap().file_name()).collect();
    assert_eq!(left, ["f"]);
}

#[test]
fn a_work_folder_goes_by_itself_and_takes_old_ones_along() {
    let root = folder(&[".work-old/a", ".work-new/a", "other/a"]);
    let old = File::open(root.path().join(".work-old"));
    let week = SystemTime::now() - Duration::from_secs(7 * 24 * 3600);
    // Windows does not open folders this way, so there it is not old.
    let is_old = old.and_then(|old| old.set_modified(week)).is_ok();
    let work = work_folder(root.path()).unwrap();
    assert!(work.path().is_dir() && work.path().parent() == Some(root.path()));
    drop(work);
    let there = |name: &str| root.path().join(name).exists();
    assert!(there(".work-new") && there("other") && there(".work-old") != is_old);
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 2 + usize::from(!is_old));
}

#[test]
fn the_size_of_a_folder_is_that_of_its_files() {
    let root = folder(&["a/b", "a/c/dd"]);
    assert_eq!((size_of(&root.path().join("a")), size_of(&root.path().join("a/b"))), (9, 3));
    assert_eq!(size_of(&root.path().join("none")), 0);
}

#[test]
fn a_look_through_a_folder_goes_only_so_deep_and_follows_no_links() {
    let root = folder(&["a.txt", "one/b.txt", "one/two/c.txt", "skip/d.txt", "one/skip/e.txt"]);
    #[cfg(unix)]
    std::os::unix::fs::symlink(root.path(), root.path().join("one/round")).unwrap();
    let files = |deep, skip: fn(&str, usize) -> bool| {
        let found = look_through(root.path(), deep, skip).filter(|entry| entry.file_type().is_file());
        let mut found: Vec<_> = found.map(|entry| entry.into_path()).collect();
        found.sort();
        names(root.path(), &found)
    };
    assert_eq!(files(2, |_, _| false), ["a.txt", "one/b.txt", "skip/d.txt"]);
    assert_eq!(files(9, |name, depth| name == "skip" && depth == 1), ["a.txt", "one/b.txt", "one/skip/e.txt", "one/two/c.txt"]);
    assert_eq!(look_through(&root.path().join("none"), 2, |_, _| false).count(), 0);
}

#[test]
fn builds_are_no_source_only_on_top() {
    for (name, on_top, deeper) in
        [(".git", true, true), ("node_modules", true, true), ("builds", true, false), ("target", true, false), ("art", false, false)]
    {
        assert_eq!((is_not_source(name, true), is_not_source(name, false)), (on_top, deeper), "{name}");
    }
}

#[test]
fn two_ways_to_write_a_path_are_the_same_place() {
    let at = folder(&["art/hero.png"]);
    let hero = at.path().join("art").join("hero.png");
    assert!(is_same_place(&hero, &at.path().join("art").join("..").join("art").join("hero.png")));
    assert!(!is_same_place(&hero, at.path()));
    // What is not there is only the same when it is written the same.
    let gone = at.path().join("gone.png");
    assert!(is_same_place(&gone, &gone) && !is_same_place(&gone, &hero));
}
