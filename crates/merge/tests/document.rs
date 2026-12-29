//! Tests of merging Kiln's documents and the engine's files.

use kiln_documents::document_text::to_text;
use kiln_merge::file::{Merged, merge};
use kiln_merge::items::Items;
use serde_json::{Value, json};

const CARDS: Items =
    Items { list: "cards", links: &["card", "cards_done"], within: Some("boards"), counter: Some("next_id"), entries: None };
const IMAGES: Items = Items { list: "images", links: &["tex"], within: None, counter: None, entries: Some("images/") };
const NODES: Items = Items { list: "nodes", links: &["next"], within: None, counter: None, entries: None };

/// The text of a document with these entries.
fn document(version: &str, entries: Value) -> String {
    to_text(&json!({"kiln": "plan", "format": 3, "version": version, "entries": entries}))
}

fn merge_texts(base: Option<&str>, mine: &str, theirs: &str) -> Merged {
    let items = |kind: &str| if kind == "plan" { vec![CARDS, IMAGES, NODES] } else { vec![] };
    merge("a.kplan", base.map(str::as_bytes), mine.as_bytes(), theirs.as_bytes(), items).unwrap()
}

/// Merges documents with these entries. Gives the entries, and what both changed.
fn merged(base: Value, mine: Value, theirs: Value) -> (Value, Vec<String>) {
    let [base, mine, theirs] = [base, mine, theirs].map(|entries| document("0.1.0", entries));
    let done = merge_texts(Some(&base), &mine, &theirs);
    let read: Value = serde_json::from_slice(&done.bytes).unwrap();
    assert_eq!(String::from_utf8(done.bytes).unwrap(), to_text(&read), "written as every document");
    (read["entries"].clone(), done.clashes)
}

fn picture(name: &str) -> Value {
    json!({"picture": {"w": 300, "h": 10, "tile": 256, "tiles": [[0, 0, name], [256, 0, "right"]]}})
}

#[test]
fn different_entries_come_together() {
    let (base, a, b, c) = (picture("a"), picture("b"), picture("c"), picture("d"));
    let (entries, clashes) =
        merged(json!({"1": base, "2": base, "3": base}), json!({"1": a, "2": base, "4": c}), json!({"1": base, "2": b, "3": base}));
    assert_eq!((entries, clashes.len()), (json!({"1": a, "2": b, "4": c}), 0));
    let text = |text: &str| json!({"notes": {"text": text}});
    assert_eq!(merged(text("1\n2\n3\n"), text("a\n2\n3\n"), text("1\n2\nb\n")), (text("a\n2\nb\n"), vec![]));
}

#[test]
fn a_picture_that_both_painted_is_never_mixed() {
    let mut theirs = picture("a");
    theirs["picture"]["tiles"][1][2] = "other".into();
    let done = merged(json!({"layers/1": picture("a")}), json!({"layers/1": picture("b")}), json!({"layers/1": theirs}));
    assert_eq!(done, (json!({"layers/1": picture("b")}), vec!["layers/1".into()]));
    let done = merged(json!({"s": {"blob": ["a"], "size": 1}}), json!({"s": {"text": "a"}}), json!({"s": {"blob": ["b"], "size": 1}}));
    assert_eq!(done, (json!({"s": {"text": "a"}}), vec!["s".into()]));
    let done = merged(json!({"1": picture("a")}), json!({}), json!({"1": picture("b")}));
    assert_eq!(done, (json!({"1": picture("b")}), vec!["1 (you removed it, they changed it)".into()]));
}

#[test]
fn documents_that_cannot_be_compared_are_asked_about_whole() {
    let entry = |x: u8| json!({"a": {"json": {"x": x}}});
    let (mine, theirs) = (document("0.1.0", entry(1)), document("0.1.0", entry(2)));
    let other = theirs.replace("\"format\": 3", "\"format\": 4");
    let marks = format!("{{\n  \"kiln\": \"plan\",\n<<<<<<< yours\n{mine}");
    for (base, theirs) in [(None, &theirs), (Some(&*mine), &other), (Some(&*mine), &marks)] {
        let base = base.map(|base| base.replace("\"x\": 1", "\"x\": 0"));
        let done = merge_texts(base.as_deref(), &mine, theirs);
        assert_eq!((done.bytes, done.clashes.len()), (mine.clone().into_bytes(), 1), "{theirs}");
    }
}

#[test]
fn the_newest_kiln_that_saved_it_is_noted() {
    let entries = |x: u8, y: u8| json!({"a": {"json": {"x": x, "y": y}}});
    let done = merge_texts(Some(&document("0.1.0", entries(0, 0))), &document("0.9.0", entries(1, 0)), &document("0.10.0", entries(0, 1)));
    assert_eq!(String::from_utf8(done.bytes).unwrap(), document("0.10.0", entries(1, 1)));
}

/// A plan with boards. A board has columns with cards, each with its number and title.
fn plan(next: [u64; 2], columns: [&[(u64, &str)]; 3]) -> Value {
    let cards = |list: &[(u64, &str)]| -> Value { list.iter().map(|(id, title)| json!({"id": id, "title": title})).collect() };
    let [todo, done, other] = columns.map(cards);
    json!({"plan": {"json": {"boards": [
        {"name": "Main", "next_id": next[0], "columns": [{"name": "To do", "cards": todo}, {"name": "Done", "cards": done}]},
        {"name": "Other", "next_id": next[1], "columns": [{"name": "To do", "cards": other}]},
    ]}}})
}

#[test]
fn new_cards_with_the_same_number_both_stay() {
    let base = plan([2, 1], [&[(1, "Base")], &[], &[]]);
    let mut theirs = plan([4, 2], [&[(1, "Base"), (2, "Theirs")], &[(3, "Three")], &[(1, "Other")]]);
    let board = |plan: &'_ mut Value, link: Value| plan["plan"]["json"]["boards"][0]["last"] = link;
    board(&mut theirs, json!({"card": 2, "cards_done": [3, 1], "number": 2}));
    // The other board counts for itself, and a new card in another column still counts.
    let mine = plan([3, 1], [&[(1, "Base")], &[(2, "Mine")], &[]]);
    let mut wanted = plan([5, 2], [&[(1, "Base"), (4, "Theirs")], &[(2, "Mine"), (3, "Three")], &[(1, "Other")]]);
    board(&mut wanted, json!({"card": 4, "cards_done": [3, 1], "number": 2}));
    assert_eq!(merged(base.clone(), mine.clone(), theirs), (wanted, vec![]));
    assert_eq!(merged(base, mine.clone(), mine.clone()), (mine, vec![]), "the same card twice is one card");
}

#[test]
fn a_card_is_only_in_one_column() {
    let base = plan([2, 1], [&[(1, "A")], &[], &[]]);
    let moved = plan([2, 1], [&[], &[(1, "A")], &[]]);
    let changed = plan([2, 1], [&[(1, "B")], &[], &[]]);
    assert_eq!(merged(base.clone(), moved.clone(), base.clone()), (moved.clone(), vec![]));
    for (mine, theirs) in [(&moved, &changed), (&changed, &moved)] {
        let (entries, clashes) = merged(base.clone(), mine.clone(), theirs.clone());
        assert!(entries == *mine && clashes.iter().any(|clash| clash.starts_with("cards/1")), "{entries} {clashes:?}");
    }
}

#[test]
fn a_new_picture_with_the_same_number_keeps_its_file_and_its_links() {
    let side = |name: &str| {
        let who = json!({"id": format!("c-{name}"), "tex": 2, "nodes": 2});
        json!({
            "doc": {"json": {"images": [{"id": 1}, {"id": 2, "name": name}], "people": [who]}},
            "images/1.png": picture("one"),
            "images/2.png": picture(name),
            "images/2_small.png": picture(name),
            "images/20.png": picture("one"),
        })
    };
    let base =
        json!({"doc": {"json": {"images": [{"id": 1}], "people": []}}, "images/1.png": picture("one"), "images/20.png": picture("one")});
    let (entries, clashes) = merged(base, side("mine"), side("theirs"));
    assert_eq!(clashes.len(), 0, "{clashes:?}");
    let read = |name: &str| entries[name].clone();
    assert_eq!(
        [read("images/2.png"), read("images/3.png"), read("images/3_small.png")],
        [picture("mine"), picture("theirs"), picture("theirs")]
    );
    let people = &entries["doc"]["json"]["people"];
    assert_eq!((&people[0]["tex"], &people[1]["tex"], &people[1]["nodes"]), (&json!(2), &json!(3), &json!(2)));
}

#[test]
fn a_link_to_the_next_node_is_no_counter() {
    let story = |nodes: &[(u64, u64)]| {
        let nodes: Vec<_> = nodes.iter().map(|(id, next)| json!({"id": id, "next": next})).collect();
        json!({"story": {"json": {"nodes": nodes}}})
    };
    let done = merged(story(&[(1, 0)]), story(&[(1, 0), (2, 1)]), story(&[(1, 0), (2, 3), (3, 2)]));
    assert_eq!(done, (story(&[(1, 0), (2, 1), (4, 3), (3, 4)]), vec![]));
}

#[test]
fn a_scene_is_merged_node_by_node() {
    let scene = |a: u8, b: u8| format!("[gd_scene format=3]\n\n[node name=\"A\" type=\"Node2D\"]\nz_index = {a}\ny_sort = {b}\n");
    let run = |name: &str, theirs: &str| merge(name, Some(scene(1, 1).as_bytes()), scene(2, 1).as_bytes(), theirs.as_bytes(), |_| vec![]);
    let done = run("a.tscn", &scene(1, 2)).unwrap();
    assert_eq!((String::from_utf8(done.bytes).unwrap(), done.clashes.len()), (scene(2, 2), 0));
    let done = run("a.tscn", &scene(3, 2)).unwrap();
    assert_eq!((String::from_utf8(done.bytes).unwrap(), done.clashes.len()), (scene(2, 2), 1));
    let done = run("a.tscn", "[node").unwrap();
    assert_eq!((String::from_utf8(done.bytes).unwrap(), done.clashes.len()), (scene(2, 1), 1), "a scene never gets marks");
    let settings = |a: u8, b: u8| format!("config_version=5\n\n[application]\n\na={a}\n\n[display]\n\nb={b}\n");
    let done = merge("game.kgame", Some(settings(1, 1).as_bytes()), settings(2, 1).as_bytes(), settings(1, 2).as_bytes(), |_| vec![]);
    assert_eq!(done, Some(Merged { bytes: settings(2, 2).into(), clashes: vec![] }));
}

#[test]
fn what_only_one_changed_is_taken_whatever_it_is() {
    let run = |base: &[u8], mine: &[u8], theirs: &[u8]| merge("a.png", Some(base), mine, theirs, |_| vec![]).map(|done| done.bytes);
    assert_eq!(run(b"\x89a", b"\x89a", b"\x89b").as_deref(), Some(&b"\x89b"[..]));
    assert_eq!(run(b"\x89a", b"\x89b", b"\x89a").as_deref(), Some(&b"\x89b"[..]));
    assert_eq!(run(b"\x89a", b"\x89b", b"\x89c"), None);
}
