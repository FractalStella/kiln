//! Tests of what Kiln keeps in `.kiln/`, and of the documents that were open.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use kiln_project::project::Project;
use kiln_project::session::Session;

const HOUR: u128 = 3600 * 1000;

fn project() -> (tempfile::TempDir, Project) {
    let at = tempfile::tempdir().unwrap();
    let project = Project::create_in(at.path(), "Game").unwrap();
    (at, project)
}

/// Makes a safety copy that is this many hours old, with one empty file of this size.
fn old_copy(project: &Project, owner: &str, hours: u128, size: u64) -> PathBuf {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis();
    let folder = project.backups(owner).unwrap().join(format!("copy-{}", now - hours * HOUR));
    fs::create_dir(&folder).unwrap();
    fs::File::create(folder.join("file")).unwrap().set_len(size).unwrap();
    folder
}

#[test]
fn every_owner_has_a_place_of_each_kind() {
    let (_at, project) = project();
    let private = project.folder.join(".kiln");
    assert_eq!(project.cache("forge").unwrap(), private.join("cache/forge"));
    assert_eq!(project.state("project").unwrap(), private.join("state/project"));
    assert_eq!(project.backups("forge/trash").unwrap(), private.join("backups/forge/trash"));
    assert!(private.join("backups/forge/trash").is_dir() && private.join(".gdignore").is_file());
    assert_eq!(fs::read_to_string(private.join(".gitignore")).unwrap(), "*\n");
}

#[test]
fn clearing_the_cache_leaves_the_rest() {
    let (_at, project) = project();
    project.clear_cache().unwrap();
    for folder in [project.cache("forge"), project.state("forge"), project.backups("forge")] {
        fs::write(folder.unwrap().join("file"), "x").unwrap();
    }
    project.clear_cache().unwrap();
    let there = |kind: &str| project.folder.join(".kiln").join(kind).join("forge/file").exists();
    assert_eq!((there("cache"), there("state"), there("backups")), (false, true, true));
}

#[test]
fn a_safety_copy_keeps_the_path_of_the_file() {
    let (at, project) = project();
    let art = project.folder.join("art");
    fs::create_dir(&art).unwrap();
    fs::write(art.join("hero.png"), "one").unwrap();
    let first = project.back_up("project", &art.join("hero.png")).unwrap();
    fs::write(art.join("hero.png"), "two").unwrap();
    let second = project.back_up("project", &art.join("hero.png")).unwrap();
    assert!(first.ends_with("art/hero.png") && first != second);
    assert_eq!((fs::read(first).unwrap(), fs::read(second).unwrap()), (b"one".to_vec(), b"two".to_vec()));

    let folder = project.put_aside("forge/trash", &art).unwrap();
    assert!(!art.exists() && folder.join("hero.png").is_file());
    let copy = project.back_up("forge/trash", &folder).unwrap();
    assert!(copy.join("hero.png").is_file(), "a folder is copied too");

    fs::write(at.path().join("outside.txt"), "x").unwrap();
    assert!(project.back_up("project", &at.path().join("outside.txt")).unwrap().starts_with(&project.folder));
    let up = project.back_up("project", &project.folder.join("../outside.txt")).unwrap();
    assert!(up.is_file() && !up.to_string_lossy().contains(".."));
    assert!(project.back_up("project", Path::new("nothing")).is_err());
}

#[test]
fn old_safety_copies_go() {
    let (_at, project) = project();
    project.tidy_backups().unwrap();
    let young = old_copy(&project, "project", 13 * 24, 1);
    let old = [old_copy(&project, "project", 15 * 24, 1), old_copy(&project, "forge/trash", 15 * 24, 1)];
    // What looks like a copy is not one when it is part of a copy.
    fs::create_dir(young.join("copy-1")).unwrap();
    let unsaved = project.backups("forge/recovery").unwrap().join("level.tscn");
    fs::write(&unsaved, "unsaved").unwrap();
    project.tidy_backups().unwrap();
    assert!(old.iter().all(|folder| !folder.exists()));
    assert!(young.join("copy-1").exists() && unsaved.exists());
}

#[test]
fn the_oldest_safety_copies_go_when_there_are_too_many() {
    let (_at, project) = project();
    let big = 400 << 20;
    let copies: Vec<_> = [1, 2, 3, 30, 40].into_iter().map(|hours| old_copy(&project, "project", hours, big)).collect();
    project.tidy_backups().unwrap();
    let left: Vec<_> = copies.iter().map(|folder| folder.exists()).collect();
    assert_eq!(left, [true, true, true, false, false], "those of the last day stay, even over the limit");

    copies.iter().for_each(|folder| drop(fs::remove_dir_all(folder)));
    let huge = old_copy(&project, "forge/trash", 30, 1100 << 20);
    project.tidy_backups().unwrap();
    assert!(huge.exists(), "it may be the only copy of what was deleted");
    old_copy(&project, "project", 25, 1);
    let small = old_copy(&project, "project", 40, 1);
    project.tidy_backups().unwrap();
    assert!(!huge.exists() && small.exists(), "one that is too big does not take the small ones with it");
}

#[test]
fn open_documents_are_found_after_the_project_moved() {
    let (at, project) = project();
    assert_eq!(project.session().unwrap(), Session::default());
    let outside = at.path().join("notes.knotes");
    let open = |folder: &Path| Session {
        open: vec![("paint".into(), Some(folder.join("art/hero.kpaint"))), ("notes".into(), Some(outside.clone())), ("board".into(), None)],
        active: Some(0),
        away: vec![1],
    };
    project.save_session(&open(&project.folder)).unwrap();
    assert_eq!(project.session().unwrap(), open(&project.folder));

    let moved = at.path().join("Moved");
    fs::rename(&project.folder, &moved).unwrap();
    let project = Project::open(&moved).unwrap();
    assert_eq!(project.session().unwrap(), open(&moved));
    fs::write(project.state("project").unwrap().join("session.json"), "{half").unwrap();
    assert_eq!(project.session().unwrap(), Session::default());
}

#[test]
fn a_version_that_is_not_on_the_disk_can_be_kept() {
    let at = tempfile::tempdir().unwrap();
    let project = Project::create_in(at.path(), "Game").unwrap();
    let copies = [b"one", b"two"].map(|bytes| project.keep("project", &project.folder.join("art/a.txt"), bytes).unwrap());
    assert!(copies.iter().all(|copy| copy.starts_with(project.folder.join(".kiln/backups/project")) && copy.ends_with("art/a.txt")));
    assert_eq!(copies.map(|copy| fs::read(copy).unwrap()), [b"one", b"two"]);
}
