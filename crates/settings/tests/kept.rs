//! Tests of files with choices.

use std::collections::BTreeMap;
use std::fs;
use std::thread;

use kiln_settings::kept::{Kept, change, load};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Look {
    size: f32,
    names: Vec<String>,
    colours: BTreeMap<String, Colour>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Colour {
    red: u8,
}

impl Default for Look {
    fn default() -> Look {
        Look { size: 1.0, names: vec![], colours: BTreeMap::new() }
    }
}

#[test]
fn choices_are_saved_and_read() {
    let at = tempfile::tempdir().unwrap();
    let file = at.path().join("settings/look.json");
    let look = Kept::<Look>::open(file.clone()).unwrap().value;
    assert_eq!(*look.get(), Look::default());
    look.change(|_| ()).unwrap();
    assert!(!file.exists(), "nothing was chosen");
    look.change(|look| look.size = 0.1).unwrap();
    assert_eq!(look.get().size, 0.1);
    assert!(fs::read_to_string(&file).unwrap().contains("\"size\": 0.1,"), "a number is written as the user knows it");
    assert_eq!(load::<Look>(&file).unwrap().value, *look.get());
    // Showing it never waits for a change that is going on.
    look.change(|now| now.names.push(look.get().size.to_string())).unwrap();
    assert_eq!(look.get().names, ["0.1"]);
    // Back to the default is a choice too.
    look.change(|look| look.size = 1.0).unwrap();
    assert_eq!(load::<Look>(&file).unwrap().value.size, 1.0);
}

#[test]
fn a_damaged_file_is_kept_aside() {
    let at = tempfile::tempdir().unwrap();
    let file = at.path().join("look.json");
    // Broken, half written, empty, and of another type.
    for text in ["{\"size\": 2.0]", "{\"size\":", "", "{\"size\": \"big\"}"] {
        fs::write(&file, text).unwrap();
        let loaded = load::<Look>(&file).unwrap();
        assert_eq!(loaded.value, Look::default());
        assert_eq!(fs::read_to_string(loaded.damaged.unwrap()).unwrap(), text, "each one is kept");
        assert_eq!(load::<Look>(&file).unwrap().damaged, None);
    }
    assert!(at.path().join("look (damaged 4).json").exists());

    // An open Kiln still knows what was chosen.
    let look = Kept::<Look>::open(file.clone()).unwrap().value;
    look.change(|look| look.size = 2.0).unwrap();
    fs::write(&file, "{").unwrap();
    look.change(|look| look.names.push("a".into())).unwrap();
    let now = load::<Look>(&file).unwrap().value;
    assert_eq!((now.size, now.names.len()), (2.0, 1));
}

#[test]
fn a_file_that_cannot_be_opened_is_never_replaced() {
    let at = tempfile::tempdir().unwrap();
    let file = at.path().join("look.json");
    let look = Kept::<Look>::open(file.clone()).unwrap().value;
    fs::create_dir(&file).unwrap();
    assert!(load::<Look>(&file).is_err());
    assert!(look.change(|look| look.size = 2.0).is_err());
    assert!(file.is_dir() && look.get().size == 1.0, "nothing changed");
}

#[test]
fn what_a_newer_kiln_wrote_stays() {
    let at = tempfile::tempdir().unwrap();
    let file = at.path().join("look.json");
    let text = r#"{"newest": [1.10], "size": 2.0, "colours": {"a": {"red": 1, "blue": 2}, "b": {"red": 1, "blue": 2}}}"#;
    fs::write(&file, text).unwrap();
    change(&file, |look: &mut Look| {
        look.colours.remove("b");
        look.colours.get_mut("a").unwrap().red = 9;
    })
    .unwrap();
    let now: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let expected = serde_json::json!({"size": 2.0, "names": [], "colours": {"a": {"red": 9, "blue": 2}}, "newest": [1.1]});
    assert_eq!(now, expected, "and what the user took away is gone");
}

#[test]
fn two_kilns_do_not_undo_each_others_changes() {
    let at = tempfile::tempdir().unwrap();
    let file = at.path().join("look.json");
    let kilns = [0, 1].map(|_| Kept::<Look>::open(file.clone()).unwrap().value);
    thread::scope(|threads| {
        for (n, kiln) in kilns.iter().enumerate() {
            threads.spawn(move || (0..20).for_each(|i| kiln.change(|look| look.names.push(format!("{n} {i}"))).unwrap()));
        }
    });
    for kiln in &kilns {
        assert_eq!(kiln.look_again().unwrap(), None);
        assert_eq!(kiln.get().names.len(), 40);
    }
}
