//! Tests of merging JSON values and files.

use kiln_merge::file::merge;
use serde_json::{Value, json};

/// Merges three values as files. Gives the result, and what both changed.
fn merged(base: Value, mine: Value, theirs: Value) -> (Value, Vec<String>) {
    let [base, mine, theirs] = [base, mine, theirs].map(|value| value.to_string().into_bytes());
    let done = merge("a.json", Some(&base), &mine, &theirs, |_| vec![]).unwrap();
    (serde_json::from_slice(&done.bytes).unwrap(), done.clashes)
}

/// Merges three values that do not clash.
fn whole(base: Value, mine: Value, theirs: Value) -> Value {
    let (value, clashes) = merged(base, mine, theirs);
    assert!(clashes.is_empty(), "{clashes:?}");
    value
}

#[test]
fn different_fields_of_one_item_both_stay() {
    let item = |text: &str, x: u8| json!({"nodes": [{"id": "n1", "text": text, "x": x}]});
    assert_eq!(whole(item("Hi", 0), item("Hi", 50), item("Hello", 0)), item("Hello", 50));
    let both = merged(json!({"a": {"b": 1}}), json!({"a": {"b": 2}}), json!({"a": {"b": 3}}));
    assert_eq!(both, (json!({"a": {"b": 2}}), vec!["a/b".into()]));
}

#[test]
fn a_field_that_one_removed_and_the_other_changed_is_asked_about() {
    let (base, removed, changed) = (json!({"lock": "red"}), json!({}), json!({"lock": "blue"}));
    let (value, clashes) = merged(base.clone(), removed.clone(), changed.clone());
    assert_eq!((value, clashes), (changed.clone(), vec!["lock (you removed it, they changed it)".into()]));
    let (value, clashes) = merged(base.clone(), changed.clone(), removed.clone());
    assert_eq!((value, clashes), (changed, vec!["lock (they removed it, you changed it)".into()]));
    assert_eq!(whole(json!({"lock": 1, "x": 1}), json!({"lock": 1, "x": 2}), json!({"x": 1})), json!({"x": 2}));
}

#[test]
fn items_of_a_list_are_told_apart_by_what_names_them() {
    let list = |ids: &[u8]| Value::from(ids.iter().map(|id| json!({"id": id})).collect::<Vec<_>>());
    assert_eq!(whole(list(&[1, 2, 3]), list(&[1, 2, 5, 3]), list(&[4, 1, 2, 6])), list(&[4, 1, 2, 5, 6]));
    assert_eq!(whole(list(&[1]), list(&[1, 2]), list(&[1, 3])), list(&[1, 2, 3]));
    // Without one, both adding the same name is a clash.
    let named = |x: u8| json!([{"name": "a", "x": x}]);
    assert_eq!(merged(json!([]), named(1), named(2)), (named(1), vec!["a/x".into()]));
}

#[test]
fn the_order_follows_who_changed_it() {
    let list = |order: &str, x: u8| Value::from(order.chars().map(|id| json!({"id": id, "x": x})).collect::<Vec<_>>());
    assert_eq!(whole(list("abc", 0), list("abc", 1), list("cab", 0)), list("cab", 1));
    assert_eq!(whole(list("abc", 0), list("cab", 0), list("abc", 1)), list("cab", 1));
    assert_eq!(whole(list("abc", 0), list("abdc", 0), list("cab", 0)), list("cabd", 0));
    assert_eq!(merged(json!({"l": list("abc", 0)}), json!({"l": list("cab", 0)}), json!({"l": list("bac", 0)})).1, ["l (the order)"]);
}

#[test]
fn a_position_is_merged_number_by_number() {
    let at = |x: f64, y: f64| json!({"at": [x, y, 0.1]});
    assert_eq!(whole(at(0.0, 0.0), at(1.5, 0.0), at(0.0, 2.5)), at(1.5, 2.5));
    assert_eq!(merged(at(0.0, 0.0), at(1.5, 0.0), at(3.5, 0.0)), (at(1.5, 0.0), vec!["at".into()]));
}

#[test]
fn names_that_both_added_stand_side_by_side() {
    assert_eq!(whole(json!(["a", "b"]), json!(["a", "b", "mine"]), json!(["theirs", "a"])), json!(["theirs", "a", "mine"]));
    assert_eq!(whole(json!(["a"]), json!(["a", "x"]), json!(["a", "y"])), json!(["a", "x", "y"]));
    let links = merged(json!({"l": [1, 2]}), json!({"l": [3, 2]}), json!({"l": [1, 3]}));
    assert_eq!(links, (json!({"l": [3, 2]}), vec!["l".into()]), "never the same one twice");
    assert_eq!(merged(json!({"l": ["a"]}), json!({"l": ["x"]}), json!({"l": ["y"]})), (json!({"l": ["x"]}), vec!["l".into()]));
}

#[test]
fn a_long_text_is_merged_line_by_line() {
    let text = |a: &str, b: &str| json!({ "body": format!("{a}\ntwo\n{b}\n") });
    assert_eq!(whole(text("1", "3"), text("one", "3"), text("1", "three")), text("one", "three"));
    assert_eq!(merged(text("1", "3"), text("one", "3"), text("uno", "3")), (text("one", "3"), vec!["body".into()]));
}

#[test]
fn a_file_keeps_how_it_was_written() {
    let text = |a: u8, b: f64, end: &str| format!("{{\n\t\"b\": {b:?},\n\t\"a\": {a}\n}}{end}");
    let done = merge(
        "x.json",
        Some(text(1, 0.1, "\n").as_bytes()),
        text(2, 0.1, "").as_bytes(),
        text(1, 0.30000000000000004, "\n").as_bytes(),
        |_| vec![],
    );
    assert_eq!(String::from_utf8(done.unwrap().bytes).unwrap(), text(2, 0.30000000000000004, ""));
    // Laid out by hand, or a number that would change: git merges it as text.
    for mine in ["{\"a\":  2}", "{\"a\":123456789012345678901234567890}", "{\r\n  \"a\": 2\r\n}", "not json", "3"] {
        assert_eq!(merge("x.json", Some(b"{\"a\":1}"), mine.as_bytes(), b"{\"a\":3}", |_| vec![]), None, "{mine}");
    }
}

#[test]
fn other_types_of_json_and_long_lists_are_no_problem() {
    let done = merge("a.json", Some(b"{}"), b"[1]", br#"{"kiln_version":"1.0.0"}"#, |_| vec![]).unwrap();
    assert_eq!((done.bytes, done.clashes.len()), (b"[1]".to_vec(), 1));
    let list = |from: u32, to: u32| Value::from((from..to).map(|id| json!({"id": id})).collect::<Vec<_>>());
    let start = std::time::Instant::now();
    assert_eq!(whole(list(1000, 9000), list(0, 9000), list(1000, 10_000)), list(0, 10_000));
    assert!(start.elapsed().as_secs() < 10, "{:?}", start.elapsed());
}

#[test]
fn the_settings_of_a_project_take_the_newest_kiln() {
    let about = |name: &str, version: &str| json!({"kiln": "kiln/project", "name": name, "kiln_version": version});
    assert_eq!(whole(about("A", "0.1.0"), about("A", "0.10.0"), about("B", "0.9.0")), about("B", "0.10.0"));
    assert_eq!(whole(about("A", "0.1.0"), about("A", "0.9.0"), about("B", "0.10.0")), about("B", "0.10.0"));
}
