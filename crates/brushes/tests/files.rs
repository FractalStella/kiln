//! Tests of brushes as files, and of the user's own ones.

mod common;

use std::path::Path;

use common::{across, drawn, paint};
use kiln_brushes::brush::{GRAIN, TIP};
use kiln_brushes::file::{KIND, open, save};
use kiln_brushes::library::{Library, Shelf};
use kiln_brushes::settings::{Follow, PRESS, TILT, key};
use kiln_brushes::{Brush, packs};
use kiln_documents::document::{self, Document};
use kiln_documents::entries::Entries;
use kiln_pictures::save::png_small;
use kiln_settings::folders::Folders;
use semver::Version;
use serde_json::{Value, json};

const VERSION: Version = Version::new(1, 2, 3);

/// A PNG with a dark square on the left and this much of it on the right.
fn picture(right: u8) -> Vec<u8> {
    let pixels: Vec<u8> = (0..64).flat_map(|n| if n % 8 < 4 { [0, 0, 0, 255] } else { [right, right, right, 255] }).collect();
    png_small(8, 8, &pixels).unwrap()
}

/// A brush of the user's with something of everything.
fn own() -> Brush {
    let mut brush =
        Brush { name: "Mine: \"best\"".into(), author: "Me".into(), group: "Ink".into(), note: "For lines".into(), ..Brush::default() };
    brush.values.set(key::SIZE, 0.1 + 33.0);
    brush.values.set(key::WET_ON, 1.0);
    brush.values.set(key::BLEND, 2.0);
    let mut follow = Follow { inputs: PRESS | TILT, min: 0.3, curve: 1.7, jitter: 0.25, reverse: true, mix: 2, ..Follow::default() };
    follow.own[TILT.trailing_zeros() as usize] = 2.5;
    brush.values.set_follow(key::SIZE_BY, follow);
    brush.values.set_follow(key::ANGLE_BY, Follow { inputs: PRESS, ..Follow::default() });
    brush.pictures[GRAIN].built_in = "Canvas".into();
    brush.pictures[TIP].png = picture(255);
    brush.pictures[TIP].later = vec![picture(128), picture(60)];
    brush
}

/// Writes a brush by hand.
fn write(path: &Path, text: &Value, pictures: &[(&str, &[u8])]) {
    let mut entries = Entries::default();
    entries.add_json("brush.json", text).unwrap();
    pictures.iter().for_each(|(name, bytes)| entries.add(name, bytes.to_vec()));
    document::save_single(path, &Document { kind: KIND.into(), kiln_version: VERSION, entries }).unwrap();
}

/// The `brush.json` of a file.
fn text(path: &Path) -> Value {
    document::open(path).unwrap().document.entries.json("brush.json").unwrap().unwrap()
}

#[test]
fn a_brush_opens_as_it_was_saved() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("one.kbrush");
    for brush in packs::all().iter().cloned().chain([own(), Brush::default()]) {
        save(&path, &brush, &VERSION).unwrap();
        let (opened, wrongs) = open(&path).unwrap();
        assert!(wrongs.is_empty() && opened == brush, "{}: {wrongs:?}", brush.id);
    }
}

#[test]
fn a_file_holds_only_what_is_not_as_usual() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("one.kbrush");
    save(&path, &Brush { id: "plain".into(), name: "Plain".into(), ..Brush::default() }, &VERSION).unwrap();
    assert_eq!(text(&path), json!({ "id": "plain", "name": "Plain" }));
    save(&path, &own(), &VERSION).unwrap();
    let text = text(&path);
    assert_eq!(text["settings"]["size"], 33.1);
    assert_eq!(text["follows"]["size_by"]["by"], json!(["pressure", "tilt"]));
}

#[test]
fn what_is_wrong_in_a_file_is_told_and_takes_nothing_with_it() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("one.kbrush");
    let wrong = json!({
        "id": "../../away", "name": "Bent",
        "settings": { "size": 1e9, "wet_on": "yes", "blend": "nothing", "hardness": 40 },
        "follows": { "size_by": 3, "flow_by": { "by": ["pressure", "smell"], "lowest": 0.5 } },
        "pictures": { "tip": "Nose", "grain": "Canvas" },
    });
    write(&path, &wrong, &[("second_tip.png", b"no picture")]);
    let (brush, wrongs) = open(&path).unwrap();
    assert!(wrongs.len() >= 7, "{wrongs:?}");
    assert!(brush.id != "../../away" && !brush.id.is_empty());
    assert_eq!(brush.name, "Bent");
    assert!(brush.num(key::SIZE) <= 2000.0 && !brush.on(key::WET_ON) && brush.pick(key::BLEND) == 0);
    assert_eq!(brush.num(key::HARDNESS), 40.0);
    assert_eq!(brush.follow(key::SIZE_BY), Brush::default().follow(key::SIZE_BY));
    assert_eq!((brush.follow(key::FLOW_BY).inputs, brush.follow(key::FLOW_BY).min), (PRESS, 0.5));
    assert_eq!(brush.pictures[GRAIN].built_in, "Canvas");
    assert_eq!(brush.pictures[TIP], Brush::default().pictures[TIP]);
    assert!(brush.pictures[2].png.is_empty());
}

#[test]
fn what_a_newer_kiln_wrote_is_kept() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("one.kbrush");
    let new = json!({
        "id": "new", "name": "New", "sparkle": [1, 2],
        "settings": { "size": 30, "glow": 5 }, "follows": { "glow_by": { "by": ["pressure"] } },
    });
    write(&path, &new, &[]);
    let (mut brush, wrongs) = open(&path).unwrap();
    assert!(wrongs.is_empty(), "{wrongs:?}");
    brush.values.set(key::SIZE, 40.0);
    save(&path, &brush, &VERSION).unwrap();
    let text = text(&path);
    assert_eq!(
        (&text["sparkle"], &text["settings"]["glow"], &text["follows"]["glow_by"]),
        (&new["sparkle"], &json!(5), &new["follows"]["glow_by"])
    );
    assert_eq!(text["settings"]["size"].as_f64(), Some(40.0));
}

#[test]
fn what_is_no_brush_does_not_open() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("one.kbrush");
    assert!(open(&path).is_err());
    std::fs::write(&path, b"not a file of Kiln").unwrap();
    assert!(open(&path).is_err());
    for (kind, text) in [("drawing", json!({ "id": "a" })), (KIND, json!([1])), (KIND, json!({ "name": "no id" }))] {
        let mut entries = Entries::default();
        entries.add_json("brush.json", &text).unwrap();
        document::save_single(&path, &Document { kind: kind.into(), kiln_version: VERSION, entries }).unwrap();
        assert!(open(&path).is_err(), "{kind} {text}");
    }
}

#[test]
fn a_tip_with_several_pictures_changes_along_the_stroke() {
    let with = |later: Vec<Vec<u8>>| {
        let mut brush = own();
        brush.values.set(key::WET_ON, 0.0);
        brush.values.set(key::SPACING, 100.0);
        // The next picture at each stamp.
        brush.values.set(key::TIP_FRAMES, 1.0);
        brush.pictures[TIP].later = later;
        drawn([0; 4], &brush, paint([0; 3]), &across())
    };
    assert!(with(vec![picture(0)]) != with(vec![]));
}

#[test]
fn the_library_lists_saves_and_deletes() {
    let folder = tempfile::tempdir().unwrap();
    let folders = Folders::inside(folder.path());
    let library = Library::new(&folders, VERSION);
    assert!(library.list().unwrap().brushes.is_empty());
    let [b, a] = ["b", "A"].map(|name| Brush { id: format!("id-{name}"), name: name.into(), ..Brush::default() });
    library.save(&b).unwrap();
    library.save(&a).unwrap();
    library.save(&Brush { note: "Changed".into(), ..b.clone() }).unwrap();
    let brushes = folders.library.join("brushes");
    std::fs::write(brushes.join("broken.kbrush"), b"nothing").unwrap();
    std::fs::write(brushes.join("notes.txt"), b"nothing").unwrap();
    let listed = library.list().unwrap();
    assert_eq!(listed.brushes.iter().map(|brush| brush.name.as_str()).collect::<Vec<_>>(), ["A", "b"]);
    assert_eq!(listed.brushes[1].note, "Changed");
    assert!(listed.wrongs.len() == 1 && listed.wrongs[0].at.contains("broken"));
    library.remove(&a.id).unwrap();
    assert_eq!(library.list().unwrap().brushes.len(), 1);
    assert!(library.remove(&a.id).is_err());
}

/// The ids in these letters.
fn ids(letters: &str) -> Vec<String> {
    letters.chars().map(String::from).collect()
}

/// The brushes `a` to `e` in the order of a shelf.
fn arranged(shelf: &Shelf) -> String {
    let all: Vec<_> = ids("abcde").into_iter().map(|id| Brush { id, ..Brush::default() }).collect();
    let mut shown: Vec<&Brush> = all.iter().collect();
    shelf.arrange(&mut shown);
    shown.iter().map(|brush| brush.id.as_str()).collect()
}

#[test]
fn brushes_stay_in_the_order_that_the_user_gave_them() {
    let mut shelf = Shelf::default();
    assert_eq!(arranged(&shelf), "abcde");
    shelf.move_to(&ids("abcde"), &ids("abcde"), 3, 0);
    assert_eq!(arranged(&shelf), "dabce");
    // In a list with only some of them, the others keep their places.
    shelf.move_to(&ids("dabce"), &ids("dbe"), 2, 0);
    assert_eq!(arranged(&shelf), "eadcb");
    shelf.move_to(&ids("eadcb"), &ids("eadcb"), 9, 0);
    assert_eq!(arranged(&shelf), "eadcb");
    shelf.move_to(&ids("eadcb"), &ids("eadcb"), 0, 99);
    assert_eq!(arranged(&shelf), "adcbe");
}

#[test]
fn pins_keep_their_order_and_keys() {
    let folder = tempfile::tempdir().unwrap();
    let folders = Folders::inside(folder.path());
    let shelf = Shelf::open(&folders).unwrap().value;
    // The tools are there at the start.
    assert!(shelf.get().is_pinned(packs::SMUDGE) && shelf.get().pins.len() == 6);
    shelf
        .change(|shelf| {
            shelf.unpin(packs::SMUDGE);
            shelf.pin("mine");
            shelf.pin("mine");
            shelf.set_keys("mine", "Ctrl+1");
            shelf.move_pin(5, 0);
            shelf.move_pin(50, 0);
        })
        .unwrap();
    let again = Shelf::open(&folders).unwrap().value.get();
    assert_eq!((again.pins.len(), again.pins[0].brush.as_str(), again.pins[0].keys.as_str()), (6, "mine", "Ctrl+1"));
    assert!(!again.is_pinned(packs::SMUDGE));
}

#[test]
fn a_brush_has_a_name_that_a_file_can_have() {
    assert!(!own().file_stem().contains(['"', ':', '/']));
    assert!(!Brush { name: String::new(), ..Brush::default() }.file_stem().is_empty());
}
