//! Pinning and hiding modules, and what is read from the disk.
#[path = "../../window/tests/common/pretend.rs"]
#[allow(dead_code)]
mod pretend;

use kiln_home::arranged::{Arranged, PINS};
use kiln_home::work::{files, look, opened_last, projects};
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
    let seven = kinds("a b c d e f g");
    assert_eq!(ids(&fresh.pinned(&seven)), "a b c d e f");
    // Hiding one more leaves the row, though all the others fit in it now.
    let mut now = fresh.clone();
    now.hide("g", &seven);
    assert_eq!(ids(&now.pinned(&seven)), "a b c d e f");
    now.hide("a", &seven);
    assert_eq!(ids(&now.pinned(&seven)), "b c d e f");
    assert!(now.has_row(&seven) && !fresh.has_row(&kinds("a b c")));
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
    now.pin("b", 1, &all);
    assert_eq!(ids(&now.pinned(&all)), "a b");
    now.unpin("a", &all);
    now.hide("b", &all);
    assert_eq!(now.pins.unwrap(), ["gone"], "it is there again in a Kiln that has it");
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
    let found = files(at.path(), &kinds, &[], 2);
    assert_eq!((found.counts["draw"], found.counts["photo"], found.counts.len()), (2, 1, 2));
    assert_eq!(found.newest.iter().map(|one| &one.0).collect::<Vec<_>>(), [&new, &photo]);
    assert!(!found.is_cut && old.is_file());
    assert_eq!(files(&at.path().join("gone"), &kinds, &[], 2), Default::default());
    // What a module only opens is not counted, but it is there once it was opened. The same goes without a project.
    let picture = file("art/build/d.png", 5);
    let opened = [picture.clone(), at.path().join("gone.png"), at.path().join("notes.txt"), old.clone()];
    let found = files(at.path(), &kinds, &opened, 9);
    assert_eq!(found.newest.iter().map(|one| &one.0).collect::<Vec<_>>(), [&picture, &new, &photo, &old]);
    assert_eq!(found.counts["draw"], 2);
    assert_eq!(opened_last(&opened, &kinds, 9).newest.iter().map(|one| &one.0).collect::<Vec<_>>(), [&picture, &old]);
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
    let mut list = projects(&state, &[], None).unwrap();
    list.iter_mut().for_each(|one| one.seen = look(&one.known.folder, None));
    let said: Vec<_> = list.iter().map(|one| (&*one.known.name, one.seen.is_there, one.seen.version.clone())).collect();
    assert_eq!(said, [("Moss", true, Some(Version::new(2, 0, 0))), ("Fern", false, None)]);
}

#[test]
fn what_was_known_about_a_project_stays_until_it_is_looked_at_again() {
    let at = tempfile::tempdir().unwrap();
    let moss = Project::create(&at.path().join("moss"), "Moss").unwrap();
    let state = at.path().join("state");
    Projects::change(&state, |list| list.add(&moss)).unwrap();
    let mut before = projects(&state, &[], Some(&moss.folder)).unwrap();
    assert!(before[0].seen.is_open);
    before[0].seen.version = Some(Version::new(3, 0, 0));
    assert_eq!(projects(&state, &before, None).unwrap()[0].seen, before[0].seen);
    // The same folder, written in another way.
    assert!(look(&moss.folder, Some(&at.path().join("moss/../moss"))).is_open);
}
