//! Pinning and hiding modules, and what is read from the disk.
#[path = "../../window/tests/common/pretend.rs"]
#[allow(dead_code)]
mod pretend;

use kiln_home::arranged::{Arranged, PINS};
use kiln_home::work::{files, projects};
use kiln_project::list::Projects;
use kiln_project::project::Project;
use kiln_window::Kind;
use semver::Version;
use std::fs;
use std::time::{Duration, SystemTime};

/// Modules with these ids.
fn kinds(ids: &'static str) -> Vec<&'static Kind> {
    ids.split(' ').map(|id| &*Box::leak(Box::new(Kind { id, ..pretend::BOARD }))).collect()
}

fn ids(kinds: &[&'static Kind]) -> String {
    kinds.iter().map(|kind| kind.id).collect::<Vec<_>>().join(" ")
}

#[test]
fn the_first_ones_are_pinned_only_when_there_are_many() {
    let fresh = Arranged::default();
    assert_eq!(ids(&fresh.pinned(&kinds("a b c d e f"))), "");
    assert_eq!(ids(&fresh.pinned(&kinds("a b c d e f g h"))), "a b c d e f");
}

#[test]
fn a_pin_goes_where_it_was_let_go() {
    let all = kinds("a b c d e f g h");
    let mut now = Arranged::default();
    now.pin("a", 3, &all);
    assert_eq!(ids(&now.pinned(&all)), "b c d a e f", "it moves");
    now.pin("g", 1, &all);
    assert_eq!(ids(&now.pinned(&all)), "b g d a e f", "all places were taken, so one goes out");
    now.unpin("b", &all);
    now.pin("h", PINS, &all);
    assert_eq!(ids(&now.pinned(&all)), "g d a e f h");
    ["g", "d", "a", "e", "f", "h"].iter().for_each(|id| now.unpin(id, &all));
    assert_eq!(ids(&now.pinned(&all)), "", "none is a choice too");
}

#[test]
fn a_hidden_module_loses_its_pin_and_comes_back_without_it() {
    let all = kinds("a b c");
    let mut now = Arranged::default();
    now.pin("b", 0, &all);
    now.hide("b", &all);
    now.hide("b", &all);
    assert_eq!((now.hidden.len(), ids(&now.pinned(&all))), (1, String::new()));
    now.show("b");
    assert!(!now.is_hidden("b") && now.pinned(&all).is_empty());
    // Hiding one that is not pinned leaves the first ones as they are.
    let (many, mut fresh) = (kinds("a b c d e f g h"), Arranged::default());
    fresh.hide("h", &many);
    assert_eq!(fresh.pins, None);
}

#[test]
fn a_pin_of_a_module_that_this_kiln_does_not_have_waits() {
    let mut now = Arranged { pins: Some(vec!["gone".into(), "a".into()]), ..Arranged::default() };
    let all = kinds("a b");
    assert_eq!(ids(&now.pinned(&all)), "a");
    now.pin("b", 0, &all);
    assert_eq!(ids(&now.pinned(&all)), "b a");
}

#[test]
fn the_files_of_the_modules_are_counted_and_the_newest_come_first() {
    let at = tempfile::tempdir().unwrap();
    let file = |name: &str, age: u64| {
        let file = at.path().join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let written = fs::File::create(&file).unwrap();
        written.set_modified(SystemTime::now() - Duration::from_secs(age)).unwrap();
        file
    };
    let (old, new, photo) = (file("a.kdraw", 90), file("deep/down/b.KDRAW", 10), file("c.kphoto", 50));
    for name in ["d.png", ".kiln/backups/e.kdraw", "addons/f.kdraw", "notes.txt", "kdraw"] {
        file(name, 1);
    }
    let kinds = [&pretend::DRAWING, &pretend::PHOTO, &pretend::BOARD];
    let found = files(at.path(), &kinds, 2);
    assert_eq!((found.counts["draw"], found.counts["photo"], found.counts.len()), (2, 1, 2));
    assert_eq!(found.newest.iter().map(|one| &one.0).collect::<Vec<_>>(), [&new, &photo]);
    assert!(!found.is_cut && old.is_file());
    assert_eq!(files(&at.path().join("gone"), &kinds, 2), Default::default());
}

#[test]
fn a_project_says_whether_it_is_there_and_which_kiln_saved_it() {
    let at = tempfile::tempdir().unwrap();
    let state = at.path().join("state");
    let mut moss = Project::create(&at.path().join("moss"), "Moss").unwrap();
    moss.saved_with(&Version::new(2, 0, 0)).unwrap();
    let fern = Project::create(&at.path().join("fern"), "Fern").unwrap();
    Projects::change(&state, |list| {
        list.add(&moss);
        list.add(&fern);
        list.find(&moss.folder).unwrap().pinned = true;
    })
    .unwrap();
    fs::remove_dir_all(&fern.folder).unwrap();
    let list = projects(&state).unwrap();
    let said: Vec<_> = list.iter().map(|one| (&*one.known.name, one.is_there, one.version.clone())).collect();
    assert_eq!(said, [("Moss", true, Some(Version::new(2, 0, 0))), ("Fern", false, None)]);
}
