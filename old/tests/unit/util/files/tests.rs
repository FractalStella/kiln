use super::*;

#[test]
fn a_copied_folder_leaves_out_what_is_skipped_and_keeps_the_rest() {
    let root = tempfile::tempdir().unwrap();
    let from = root.path().join("game");
    std::fs::create_dir_all(from.join("art/deep")).unwrap();
    std::fs::create_dir_all(from.join("builds")).unwrap();
    std::fs::write(from.join("art/deep/a.png"), "a").unwrap();
    std::fs::write(from.join("builds/game.zip"), "b").unwrap();
    let to = root.path().join("copy");
    copy_folder(&from, &to, &|p| p.ends_with("builds")).unwrap();
    assert_eq!(std::fs::read(to.join("art/deep/a.png")).unwrap(), b"a");
    assert!(!to.join("builds").exists());
}

#[cfg(unix)]
#[test]
fn links_are_followed_except_dead_ones_and_ones_that_lead_back_up() {
    use std::os::unix::fs::symlink;
    let root = tempfile::tempdir().unwrap();
    let (shared, from) = (root.path().join("shared"), root.path().join("game"));
    std::fs::create_dir_all(&shared).unwrap();
    std::fs::create_dir_all(from.join("art")).unwrap();
    std::fs::write(shared.join("s.gd"), "s").unwrap();
    symlink(&shared, from.join("addon")).unwrap();
    symlink(&from, from.join("art/loop")).unwrap();
    symlink(root.path().join("gone"), from.join("dead")).unwrap();
    symlink(from.join("art"), shared.join("back")).unwrap();
    let to = root.path().join("copy");
    copy_folder(&from, &to, &|_| false).unwrap();
    assert_eq!(std::fs::read(to.join("addon/s.gd")).unwrap(), b"s");
    assert!(!to.join("art/loop").exists() && !to.join("dead").exists());
    assert!(!to.join("addon/back/loop").exists(), "two folders that link to each other end too");
    assert_eq!(source_files(&from, &["gd"]), [from.join("addon/s.gd")], "a scan ends too");
}

#[test]
fn a_file_that_cannot_be_read_is_never_written_over() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("game.kgame");
    assert!(edit_text(&file, |old| format!("{old}a")).unwrap(), "a missing file starts empty");
    assert!(!edit_text(&file, |old| old.to_string()).unwrap());
    std::fs::write(&file, [0xff, 0xfe, 0x00]).unwrap();
    assert!(edit_text(&file, |old| format!("{old}b")).is_err());
    assert_eq!(std::fs::read(&file).unwrap(), [0xff, 0xfe, 0x00]);
}

#[test]
fn a_file_that_unpacks_to_too_much_is_refused() {
    assert_eq!(read_up_to(&b"12345"[..], 5).unwrap(), b"12345");
    assert!(read_up_to(std::io::repeat(0), 1000).is_err());
}

#[test]
fn a_new_folder_never_is_one_that_is_there() {
    let root = tempfile::tempdir().unwrap();
    let names: Vec<_> = (0..3).map(|_| new_folder(root.path(), "pages").unwrap()).collect();
    assert_eq!(names, ["pages", "pages 2", "pages 3"].map(|n| root.path().join(n)));
    assert!(names.iter().all(|n| n.is_dir()));
    assert!(new_folder(&root.path().join("gone"), "pages").is_err());
}
