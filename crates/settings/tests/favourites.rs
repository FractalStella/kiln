//! Tests of favourites.

use std::fs;
use std::path::Path;

use kiln_settings::favourites::{Favourites, Group};
use kiln_settings::folders::Folders;

const BRUSHES: Group = Group { kind: "brush", project: None };

#[test]
fn each_module_has_its_own() {
    let at = tempfile::tempdir().unwrap();
    let folders = Folders::inside(at.path());
    let open = |module| Favourites::open(&folders, module).unwrap().value;
    let (brushes, model) = (open("brushes"), open("model"));
    for id in ["round", "flat", "round"] {
        brushes.set(BRUSHES, id, true).unwrap();
    }
    assert_eq!(brushes.of(BRUSHES), ["round", "flat"]);
    assert!(brushes.has(BRUSHES, "flat") && !model.has(BRUSHES, "flat"));
    assert!(!brushes.has(Group { kind: "texture", project: None }, "flat"));
    assert_eq!(open("brushes").of(BRUSHES), ["round", "flat"]);

    brushes.set(BRUSHES, "round", false).unwrap();
    brushes.set(BRUSHES, "never", false).unwrap();
    // Another window did the same, and shows it when it looks again.
    let other = open("brushes");
    brushes.set(BRUSHES, "flat", false).unwrap();
    other.look_again().unwrap();
    assert!(other.of(BRUSHES).is_empty());
    let text = fs::read_to_string(folders.settings.join("favourites/brushes.json")).unwrap();
    assert!(!text.contains("brush"), "nothing is left behind: {text}");
}

#[test]
fn those_of_a_project_stay_in_it() {
    let at = tempfile::tempdir().unwrap();
    let forge = Favourites::open(&Folders::inside(at.path()), "forge").unwrap().value;
    let files = |project| Group { kind: "file", project: Some(Path::new(project)) };
    forge.set(files("/a"), "hero.tscn", true).unwrap();
    forge.set(files("/b"), "map.tscn", true).unwrap();
    assert_eq!((forge.of(files("/a")), forge.of(files("/b"))), (vec!["hero.tscn".into()], vec!["map.tscn".into()]));
    assert!(forge.of(Group { kind: "file", project: None }).is_empty());
}
