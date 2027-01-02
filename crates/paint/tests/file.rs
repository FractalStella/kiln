//! Tests of the file of a drawing.

mod common;

use common::{BLUE, RED, SIZE, entries, full_file, id, opened, simple, text, with_everything, with_text};
use kiln_documents::entries::Entries;
use kiln_layers::{Layers, Pixels};
use kiln_nodes::id::Id;
use kiln_paint::Drawing;
use kiln_paint::file::{EXTENSION, Saved, from_entries, look, open, save, to_entries};
use kiln_project::project::Project;
use semver::Version;
use serde_json::{Map, Value, json};

const VERSION: Version = Version::new(1, 2, 3);

/// Every place in a file that has a value: a number, a word, or a list or item as a whole.
fn places(value: &Value, at: &str, all: &mut Vec<String>) {
    let mut add = |step: &str, value: &Value| {
        let at = format!("{at}/{step}");
        all.push(at.clone());
        places(value, &at, all);
    };
    match value {
        Value::Object(item) => item.iter().for_each(|(key, value)| add(key, value)),
        Value::Array(list) => list.iter().enumerate().for_each(|(n, value)| add(&n.to_string(), value)),
        _ => {}
    }
}

#[test]
fn a_drawing_opens_as_it_was_saved() {
    let (mut drawing, _) = Drawing::new("Hero", with_everything());
    drawing.add("Another", [300, -40], simple());
    drawing.palette = vec![RED, BLUE];
    let at = tempfile::tempdir().unwrap();
    let project = Project::create_in(at.path(), "Game").unwrap();
    // Alone, and in a project, where its pictures are beside it.
    for folder in [at.path(), &project.folder] {
        let path = folder.join("hero").with_extension(EXTENSION);
        save(&path, &drawing, &Saved::default(), &VERSION).unwrap();
        let read = open(&path, &Saved::default()).unwrap();
        assert!(read.wrongs.is_empty() && read.mended.is_empty(), "{:?} {:?}", read.wrongs, read.mended);
        assert!(read.drawing == drawing);
    }
}

#[test]
fn every_field_is_kept_also_those_of_later_steps() {
    let file = full_file();
    let again = entries(&opened(&file));
    let (before, after) = (Value::from(text(&file)), Value::from(text(&again)));
    let (mut wanted, mut found) = (vec![], vec![]);
    places(&before, "", &mut wanted);
    places(&after, "", &mut found);
    for place in &wanted {
        assert_eq!(after.pointer(place), before.pointer(place), "{place}");
    }
    assert_eq!(found.len(), wanted.len());
    assert_eq!(again.0.keys().collect::<Vec<_>>(), file.0.keys().collect::<Vec<_>>());
}

#[test]
fn each_value_that_is_broken_is_told_and_the_rest_opens() {
    let file = full_file();
    let whole = Value::from(text(&file));
    let mut all = vec![];
    places(&whole, "", &mut all);
    assert!(all.len() > 200, "{} values", all.len());
    for place in all.iter().filter(|place| *place != "/id") {
        let mut broken = whole.clone();
        // No field holds a list with this in it.
        *broken.pointer_mut(place).unwrap() = json!([{"wrong": true}]);
        let Value::Object(broken) = broken else { unreachable!() };
        let read = from_entries(with_text(&file, &broken), None, &Saved::default()).unwrap_or_else(|why| panic!("{place}: {why}"));
        assert!(!read.wrongs.is_empty() || !read.kept.is_empty(), "a wrong {place} is not told");
        // What is left of it is right, and can be saved.
        let again = to_entries(&read.drawing, &Saved::default()).unwrap_or_else(|why| panic!("{place}: {why}"));
        assert!(opened(&again) == read.drawing, "{place}");
    }
    let mut nameless = text(&file);
    nameless.insert("id".into(), 5.into());
    assert!(from_entries(with_text(&file, &nameless), None, &Saved::default()).is_err());
}

#[test]
fn a_file_without_some_of_its_values_opens() {
    let file = full_file();
    let whole = Value::from(text(&file));
    let mut all = vec![];
    places(&whole, "", &mut all);
    for place in all.iter().filter(|place| *place != "/id") {
        let mut less = whole.clone();
        let (inside, last) = place.rsplit_once('/').unwrap();
        match less.pointer_mut(inside).unwrap() {
            Value::Object(item) => _ = item.shift_remove(last),
            Value::Array(list) => _ = list.remove(last.parse().unwrap()),
            _ => unreachable!(),
        }
        let Value::Object(less) = less else { unreachable!() };
        let read = from_entries(with_text(&file, &less), None, &Saved::default()).unwrap_or_else(|why| panic!("{place}: {why}"));
        to_entries(&read.drawing, &Saved::default()).unwrap_or_else(|why| panic!("{place}: {why}"));
    }
}

#[test]
fn what_a_newer_kiln_wrote_is_kept() {
    let file = full_file();
    let mut newer = text(&file);
    newer.insert("glow".into(), json!({"deep": [1, 2.5]}));
    // The canvases are in the order of their ids, which are random.
    let place = newer["canvases"].as_array().unwrap().iter().position(|canvas| canvas["name"] == "Hero").unwrap();
    let canvas = newer["canvases"][place].as_object_mut().unwrap();
    canvas.insert("weather".into(), "rain".into());
    let layers = canvas["layers"].as_array_mut().unwrap();
    layers[0]["smell"] = json!("old");
    let text_id = Id::random();
    layers.push(json!({"id": text_id, "name": "Words", "kind": "text", "words": {"says": "Hello"}, "plain": "#102030"}));
    let correction = layers.iter_mut().find(|layer| layer["kind"] == "correction").unwrap();
    correction["correction"] = json!({"kind": "dream", "depth": 3});
    let mut newer_file = with_text(&file, &newer);
    newer_file.add("sounds/1", vec![1, 2, 3]);
    // Pictures of something that only it knows, one of them in a form of its own.
    newer_file.add_picture("pixels/of/a/frame", 1, 1, &[1, 2, 3, 4]).unwrap();
    newer_file.add("mask/of/a/frame", vec![9]);
    let read = from_entries(newer_file, None, &Saved::default()).unwrap();
    assert!(read.wrongs.is_empty() && read.kept.len() == 1, "{:?} {:?}", read.wrongs, read.kept);
    let again = entries(&read.drawing);
    let after = text(&again);
    assert_eq!(after["glow"], newer["glow"]);
    assert_eq!(after["canvases"][place]["weather"], "rain");
    assert_eq!(after["canvases"][place]["layers"], newer["canvases"][place]["layers"]);
    assert_eq!(again.bytes("sounds/1"), Some(&[1, 2, 3][..]));
    assert!(again.picture("pixels/of/a/frame").is_some() && again.bytes("mask/of/a/frame") == Some(&[9]));
}

#[test]
fn what_is_not_known_of_a_mask_or_of_few_colours_goes_with_them() {
    let mut layers = simple();
    let top = layers.list()[1].id;
    layers.get_mut(top).unwrap().mask = Some(kiln_layers::Mask::open(SIZE));
    layers.set_colours(kiln_layers::few::FewColours::new(&[[255; 3], RED], None));
    let (drawing, canvas) = Drawing::new("Hero", layers);
    let file = entries(&drawing);
    let mut newer = text(&file);
    newer["canvases"][0]["colours"]["glow"] = true.into();
    newer["canvases"][0]["layers"][1]["mask"]["soft"] = 5.into();
    let mut read = opened(&with_text(&file, &newer));
    assert_eq!(text(&entries(&read)), newer);
    let layers = read.canvases.get_mut(&canvas).unwrap();
    layers.set_colours(None);
    layers.get_mut(top).unwrap().mask = None;
    let after = text(&entries(&read));
    assert!(after["canvases"][0].get("colours").is_none() && after["canvases"][0]["layers"][1].get("mask").is_none(), "{after:?}");
}

#[test]
fn pictures_that_are_gone_or_damaged_are_told() {
    let (drawing, canvas) = Drawing::new("Hero", simple());
    let file = entries(&drawing);
    let layer = drawing.canvases[&canvas].list()[1].id;
    let entry = format!("pixels/{canvas}/{layer}");
    assert!(file.bytes(&entry).is_some());
    let empty = |file: Entries| {
        let read = from_entries(file, None, &Saved::default()).unwrap();
        assert_eq!(read.wrongs.len(), 1, "{:?}", read.wrongs);
        assert_eq!(read.drawing.canvases[&canvas].list()[1].pixels(), Some(&Pixels::new(SIZE)));
    };
    let (mut without, mut damaged) = (file.clone(), file.clone());
    without.0.remove(&entry);
    damaged.add(&entry, b"no picture".to_vec());
    empty(without);
    empty(damaged);
    // One of another size is cut to fit.
    let mut large = file.clone();
    large.add_picture(&entry, 200, 200, &[7; 200 * 200 * 4]).unwrap();
    let read = from_entries(large, None, &Saved::default()).unwrap();
    assert_eq!(read.wrongs.len(), 1);
    assert_eq!(read.drawing.canvases[&canvas].list()[1].pixels().unwrap().get([149, 89]), [7; 4]);
}

#[test]
fn two_changes_that_do_not_fit_together_are_mended() {
    let mut layers = simple();
    let (low, top) = (layers.list()[0].id, layers.list()[1].id);
    let folder = layers.group(&[top]).unwrap();
    layers.set_reference(Some(low));
    let (drawing, canvas) = Drawing::new("Hero", layers);
    let file = entries(&drawing);
    let mut both = text(&file);
    let list = both["canvases"][0]["layers"].as_array_mut().unwrap();
    list.iter_mut().find(|layer| layer["id"] == *top.to_string()).unwrap()["reference"] = true.into();
    list.retain(|layer| layer["id"] != *folder.to_string());
    both.insert("main".into(), Id::random().to_string().into());
    let read = from_entries(with_text(&file, &both), None, &Saved::default()).unwrap();
    assert!(read.wrongs.is_empty(), "{:?}", read.wrongs);
    assert_eq!(read.mended.len(), 3, "{:?}", read.mended);
    let list = read.drawing.canvases[&canvas].list();
    assert_eq!(list.iter().map(|layer| (layer.folder, layer.reference)).collect::<Vec<_>>(), [(None, true), (None, false)]);
}

#[test]
fn an_id_that_is_there_twice_gets_a_new_one() {
    let (drawing, canvas) = Drawing::new("Hero", simple());
    let file = entries(&drawing);
    let mut twice = text(&file);
    let list = twice["canvases"][0]["layers"].as_array_mut().unwrap();
    list.push(list[0].clone());
    let read = from_entries(with_text(&file, &twice), None, &Saved::default()).unwrap();
    assert_eq!(read.wrongs.len(), 1);
    let ids: std::collections::BTreeSet<Id> = read.drawing.canvases[&canvas].list().iter().map(|layer| layer.id).collect();
    assert_eq!(ids.len(), 3);
}

#[test]
fn no_file_and_another_kind_of_file_are_refused() {
    let none = from_entries(Entries::default(), None, &Saved::default());
    assert!(none.is_err());
    let empty = from_entries(with_text(&Entries::default(), &Map::new()), None, &Saved::default());
    assert!(empty.unwrap_err().to_string().contains("which drawing"));
    let at = tempfile::tempdir().unwrap();
    let path = at.path().join("a.kmodel");
    let other = kiln_documents::document::Document { kind: "model".into(), kiln_version: VERSION, entries: full_file() };
    kiln_documents::document::save(&path, &other).unwrap();
    assert!(open(&path, &Saved::default()).unwrap_err().to_string().contains("no drawing"));
}

#[test]
fn only_what_changed_is_made_into_a_picture_again() {
    let (mut drawing, canvas) = Drawing::new("Hero", with_everything());
    let saved = Saved::default();
    let first = to_entries(&drawing, &saved).unwrap();
    assert_eq!(to_entries(&drawing, &saved).unwrap(), first);
    let layers = drawing.canvases.get_mut(&canvas).unwrap();
    let full = id(layers, "Layer 1");
    layers.get_mut(full).unwrap().paint().unwrap().set([5, 5], [1, 2, 3, 4]);
    let second = to_entries(&drawing, &saved).unwrap();
    // The pictures that were kept are not those of before.
    assert!(opened(&second) == drawing);
    let changed: Vec<_> = second.0.iter().filter(|(entry, bytes)| first.0.get(*entry) != Some(*bytes)).map(|(entry, _)| entry).collect();
    assert_eq!(changed, [&format!("pixels/{canvas}/{full}")]);
}

#[test]
fn a_layer_of_one_colour_has_no_picture() {
    let (drawing, _) = Drawing::new("Plain", Layers::blank(SIZE, [255, 250, 240, 255]));
    let file = entries(&drawing);
    assert_eq!(file.0.len(), 1);
    let layers = &text(&file)["canvases"][0]["layers"];
    assert_eq!((&layers[0]["plain"], &layers[1]["plain"]), (&json!("#fffaf0"), &json!("#00000000")));
    assert!(opened(&file) == drawing);
}

#[test]
fn a_drawing_that_would_not_open_the_same_is_not_saved() {
    let mut layers = simple();
    let top = layers.list()[1].id;
    layers.get_mut(top).unwrap().opacity = f32::NAN;
    let (drawing, _) = Drawing::new("Hero", layers);
    assert!(to_entries(&drawing, &Saved::default()).is_err());
}

#[test]
fn a_look_reads_all_but_the_pixels() {
    let (mut drawing, _) = Drawing::new("Hero", with_everything());
    drawing.add("Another", [300, -40], simple());
    let file = to_entries(&drawing, &Saved::default()).unwrap();
    let text = Entries([("drawing.json".to_string(), file.bytes("drawing.json").unwrap().to_vec())].into());
    let read = look(&text, None).unwrap();
    assert!(read.wrongs.is_empty() && read.mended.is_empty() && read.kept.is_empty(), "{read:?}");
    assert_eq!(kiln_nodes::save::write(&read.drawing.board), kiln_nodes::save::write(&drawing.board));
    for (canvas, layers) in &drawing.canvases {
        let seen = &read.drawing.canvases[canvas];
        assert_eq!(seen.size(), layers.size());
        let names = |layers: &kiln_layers::Layers| layers.list().iter().map(|layer| (layer.id, layer.name.clone())).collect::<Vec<_>>();
        assert_eq!(names(seen), names(layers));
    }
    let other = kiln_nodes::id::Id::random();
    assert_eq!(look(&text, Some(other)).unwrap().drawing.board.id, other);
    assert_eq!(from_entries(file, Some(other), &Saved::default()).unwrap().drawing.board.id, other);
}

/// The colours that a palette node keeps are checked like every other field.
#[test]
fn each_broken_colour_of_a_palette_node_is_told() {
    let (mut drawing, _) = Drawing::new("Hero", simple());
    let colours = json!([
        {"id": Id::random(), "colour": "#00fa00", "began": "#c81e14"},
        {"id": Id::random(), "colour": "#ffffff"}
    ]);
    let settings = json!({ "colours": colours }).as_object().unwrap().clone();
    let node = kiln_nodes::board::Node { kind: "palette".into(), settings, ..Default::default() };
    drawing.board.nodes.insert(Id::random(), node);
    let file = entries(&drawing);
    assert!(opened(&file) == drawing);
    let whole = Value::from(text(&file));
    let mut all = vec![];
    places(&whole["nodes"][0]["settings"], "/nodes/0/settings", &mut all);
    assert_eq!(all.len(), 8, "{all:?}");
    for place in all {
        for wrong in [json!("blue"), json!(5), Value::Null, json!([{"wrong": true}])] {
            let mut broken = whole.clone();
            *broken.pointer_mut(&place).unwrap() = wrong.clone();
            let read = from_entries(with_text(&file, broken.as_object().unwrap()), None, &Saved::default()).unwrap();
            assert!(!read.wrongs.is_empty(), "{place} as {wrong} is not told");
            assert!(opened(&entries(&read.drawing)) == read.drawing, "{place} as {wrong}");
        }
    }
}

#[test]
fn a_canvas_that_waits_for_its_palette_opens_without_a_mistake() {
    let (mut drawing, canvas) = Drawing::new("Hero", simple());
    let mut painting = kiln_paint::Painting::new(drawing.canvases[&canvas].clone());
    painting.wire_palette(&common::from_palette());
    drawing.canvases.insert(canvas, painting.layers().clone());
    let read = opened(&entries(&drawing));
    assert!(read == drawing && read.canvases[&canvas].palette.is_some());
}
