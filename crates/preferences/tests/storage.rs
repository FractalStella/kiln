//! What Kiln keeps on the computer: counted right, and only what may go goes.
mod common;

use common::open;
use kiln_preferences::Page;
use kiln_preferences::storage::{Goes, Shelf, bar_parts, count_all, delete};
use kiln_settings::folders::Folders;
use std::fs;
use std::path::Path;

/// Writes a file of this many bytes.
fn put(file: &Path, bytes: usize) {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, vec![0; bytes]).unwrap();
}

/// Folders with something in each.
fn filled(folder: &Path) -> Folders {
    let folders = Folders::inside(folder);
    kiln_project::list::Projects::change(&folders.state, |list| list.home = Some(folder.join("projects"))).unwrap();
    put(&folder.join("projects/game/big"), 4000);
    put(&folders.library.join("brushes/pack/a"), 1500);
    put(&folders.library.join("brushes/b"), 10);
    put(&folders.library.join("brushes/.work-1/old"), 5);
    put(&folders.tools.join("git/2.0/git"), 300);
    put(&folders.tools.join("git/2.0/.kiln-download"), 1);
    put(&folders.tools.join("git/mine/git"), 100);
    put(&folders.cache.join("previews/a"), 70);
    folders
}

fn shelf<'a>(all: &'a [Shelf], name: &str) -> &'a Shelf {
    all.iter().find(|shelf| shelf.name == name).unwrap()
}

#[test]
fn sizes_add_up_and_the_largest_comes_first() {
    let folder = tempfile::tempdir().unwrap();
    let all = count_all(&filled(folder.path()));
    let things = |name: &str| shelf(&all, name).things.iter().map(|thing| (thing.name.as_str(), thing.bytes)).collect::<Vec<_>>();
    assert_eq!(shelf(&all, "Your projects").bytes, 4000);
    assert_eq!(things("Library"), [("brushes: pack", 1500), ("brushes: b", 10)]);
    // A folder that Kiln did not download is counted, and never offered.
    assert_eq!((shelf(&all, "Downloaded programs").bytes, things("Downloaded programs")), (401, vec![("git 2.0", 301)]));
    assert_eq!(shelf(&all, "Quick copies").bytes, 70);
    for name in ["Your projects", "Your settings", "Notes for this computer"] {
        assert!(shelf(&all, name).goes == Goes::Nothing && things(name).is_empty(), "{name} is not to be removed here");
    }
}

#[test]
fn a_kiln_that_kept_nothing_yet_counts_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let folders = Folders::inside(folder.path());
    kiln_project::list::Projects::change(&folders.state, |list| list.home = Some(folder.path().join("none"))).unwrap();
    let all = count_all(&folders);
    assert!(all.iter().filter(|shelf| shelf.folder != folders.state).all(|shelf| shelf.bytes == 0 && shelf.things.is_empty()));
}

#[test]
fn deleting_takes_that_thing_and_nothing_else() {
    let folder = tempfile::tempdir().unwrap();
    let brushes = filled(folder.path()).library.join("brushes");
    delete(&brushes.join("pack")).unwrap();
    assert!(!brushes.join("pack").exists() && brushes.join("b").is_file());
    delete(&brushes.join("b")).unwrap();
    assert!(!brushes.join("b").exists() && delete(&brushes.join("b")).is_err());
}

#[cfg(unix)]
#[test]
fn what_a_link_points_at_is_neither_counted_nor_deleted() {
    let folder = tempfile::tempdir().unwrap();
    let folders = filled(folder.path());
    let outside = folder.path().join("outside");
    put(&outside.join("photo"), 9000);
    std::os::unix::fs::symlink(&outside, folders.library.join("brushes/link")).unwrap();
    std::os::unix::fs::symlink(&outside, folders.cache.join("link")).unwrap();
    let all = count_all(&folders);
    assert_eq!((shelf(&all, "Library").bytes, shelf(&all, "Quick copies").bytes), (1515, 70));
    delete(&folders.library.join("brushes/link")).unwrap();
    kiln_preferences::storage::empty(&folders.cache).unwrap();
    assert!(outside.join("photo").is_file());
    assert_eq!(fs::read_dir(&folders.cache).unwrap().count(), 0);
}

#[test]
fn the_bar_is_shared_out_by_size_without_what_is_too_thin() {
    let parts = bar_parts(&[750, 0, 250, 1], 100.0);
    assert_eq!(parts.iter().map(|part| part.0).collect::<Vec<_>>(), [0, 2]);
    assert!(parts[0].1 == 0.0 && parts[0].2 < parts[1].1 && parts[1].2 <= 100.0);
    assert!(bar_parts(&[], 100.0).is_empty() && bar_parts(&[0, 0], 100.0).is_empty());
}

#[test]
fn something_goes_only_after_a_yes() {
    let folder = tempfile::tempdir().unwrap();
    let folders = filled(folder.path());
    let mut settings = open(&folder, Page::Storage);
    settings.wait_for("Show 2 things");
    settings.click("Show 2 things");
    settings.click("Remove brushes: pack…");
    assert!(settings.shows("Remove brushes: pack?"));
    settings.click("Cancel");
    assert!(folders.library.join("brushes/pack").exists() && !settings.shows("Remove brushes: pack?"));
    settings.click("Remove brushes: pack…");
    settings.click("Remove");
    settings.wait_said("brushes: pack was removed");
    assert!(!folders.library.join("brushes/pack").exists() && folders.library.join("brushes/b").exists());
    settings.wait_for("Empty…");
    settings.click("Empty…");
    settings.click("Empty");
    settings.wait_said("What was in the quick copies was removed");
    assert!(folders.cache.is_dir() && !folders.cache.join("previews").exists());
}

#[test]
fn a_downloaded_program_goes_with_its_folder() {
    let folder = tempfile::tempdir().unwrap();
    let folders = filled(folder.path());
    let mut settings = open(&folder, Page::Storage);
    settings.wait_for("Show 1 thing");
    settings.click("Show 1 thing");
    settings.click("Remove git 2.0…");
    settings.click("Remove");
    settings.wait_said("git 2.0 was removed");
    assert!(!folders.tools.join("git/2.0").exists() && folders.tools.join("git/mine/git").is_file());
}
