//! Tests of the JSON that goes into git.

use kiln_documents::document_text::to_text;
use serde_json::{Value, json};

#[test]
fn the_same_data_gives_the_same_text() {
    let one = json!({"zeta": [], "format": 3, "alpha": {"version": 1, "b": {}, "a": [1, 2.5, null]}, "kiln": "paint"});
    let other = json!({"kiln": "paint", "alpha": {"a": [1, 2.5, null], "b": {}, "version": 1}, "zeta": [], "format": 3});
    let text = r#"{
  "kiln": "paint",
  "format": 3,
  "alpha": {
    "a": [1, 2.5, null],
    "b": {},
    "version": 1
  },
  "zeta": []
}
"#;
    assert_eq!((to_text(&one).as_str(), to_text(&other).as_str()), (text, text));
    assert_eq!(serde_json::from_str::<Value>(text).unwrap(), one);
}

#[test]
fn rows_take_one_line_and_names_one_each() {
    let text = to_text(&json!([[0, 256, "ab\"c"], ["Anna", "Ben"]]));
    assert_eq!(text, "[\n  [0, 256, \"ab\\\"c\"],\n  [\n    \"Anna\",\n    \"Ben\"\n  ]\n]\n");
}

#[test]
fn the_data_of_a_module_keeps_its_order() {
    let text = to_text(&json!({"entries": {"b": {"json": {"z": 1, "a": {"y": 2, "c": 3}}}, "a": 1}}));
    let at = |key: &str| text.find(&format!("\"{key}\":")).unwrap();
    assert!(at("a") < at("json") && at("z") < at("y") && at("y") < at("c"), "{text}");
}
