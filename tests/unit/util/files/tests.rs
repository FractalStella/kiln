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
    let to = root.path().join("copy");
    copy_folder(&from, &to, &|_| false).unwrap();
    assert_eq!(std::fs::read(to.join("addon/s.gd")).unwrap(), b"s");
    assert!(!to.join("art/loop").exists() && !to.join("dead").exists());
    assert_eq!(source_files(&from, &["gd"]), [from.join("addon/s.gd")], "a scan ends too");
}
