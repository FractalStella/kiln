use super::*;
#[test]
fn a_method_name_finds_its_documentation_from_csharp_or_gdscript() {
    let cs = "public partial class P : CharacterBody2D {\n  void F() { MoveAndSlide(); }\n}\n";
    let at = cs.find("MoveAndSlide").unwrap() + 3;
    assert_eq!(docs_for(cs, at), Some(docs::Target::Member("CharacterBody2D".into(), "move_and_slide".into())));
    let gd = "extends Node2D\nfunc _ready():\n\tadd_child(null)\n";
    assert_eq!(docs_for(gd, gd.find("add_child").unwrap() + 2), Some(docs::Target::Member("Node".into(), "add_child".into())));
    assert_eq!(docs_for("var v = Vector2.ZERO", 10), Some(docs::Target::Class("Vector2".into())));
}
#[test]
fn a_type_name_and_a_dot_lists_its_constants() {
    let text = "var a = Vector2.";
    assert_eq!(type_receiver(text, text.chars().count()).as_deref(), Some("Vector2"));
    assert!(type_receiver("self.position.", 14).is_none());
    let names: Vec<String> = type_members("Vector2", "").into_iter().map(|i| i.label).collect();
    assert!(["ZERO", "ONE", "UP", "AXIS_X", "from_angle"].iter().all(|n| names.iter().any(|x| x == n)), "{names:?}");
    assert!(type_members("Color", "RE").iter().any(|i| i.label == "RED"));
}

fn items() -> Value {
    json!([
        {"display": "speed", "insert": "speed", "kind": 3, "location": 0},
        {"display": "spawn()", "insert": "spawn(", "kind": 1, "location": 0},
        {"display": "Sprite2D", "insert": "Sprite2D", "kind": 0, "location": 1024},
        {"display": "rotation", "insert": "rotation", "kind": 4, "location": 256, "default": "0.0"},
        {"display": "speed", "insert": "speed", "kind": 3, "location": 1024},
        {"display": "set_process", "insert": "set_process(", "kind": 1, "location": 256}
    ])
}

#[test]
fn items_are_filtered_by_what_was_typed_and_closest_scope_comes_first() {
    let shown: Vec<String> = engine_items(&items(), "sp").into_iter().map(|item| item.label).collect();
    assert_eq!(shown, vec!["spawn()", "speed", "Sprite2D", "set_process"]);
}

#[test]
fn matching_is_case_insensitive_and_allows_skipped_letters() {
    let shown: Vec<String> = engine_items(&items(), "SPD").into_iter().map(|item| item.label).collect();
    assert_eq!(shown, vec!["speed", "Sprite2D"]);
    assert!(engine_items(&items(), "zzz").is_empty());
}

#[test]
fn an_empty_prefix_lists_everything_without_repeating_a_name() {
    let shown: Vec<String> = engine_items(&items(), "").into_iter().map(|item| item.label).collect();
    assert_eq!(shown.len(), 5);
    assert_eq!(shown.iter().filter(|label| *label == "speed").count(), 1);
    assert_eq!(shown[0], "spawn()");
}

#[test]
fn kinds_become_the_letters_the_popup_colours() {
    assert_eq!(
        (
            completion_kind(1),
            completion_kind(2),
            completion_kind(3),
            completion_kind(4),
            completion_kind(6),
            completion_kind(10),
            completion_kind(0)
        ),
        ('f', 's', 'v', 'p', 'c', 'k', 't')
    );
    let detailed: Vec<eide::Item2> = engine_items(&items(), "rot");
    assert_eq!((detailed[0].kind, detailed[0].detail.as_str()), ('p', "member = 0.0"));
}

#[test]
fn a_call_hint_is_split_around_the_active_parameter() {
    assert_eq!(
        split_hint("void print(\u{FFFF}...args: Array\u{FFFF})"),
        ("void print(".to_string(), "...args: Array".to_string(), ")".to_string())
    );
    assert_eq!(split_hint("no marker"), ("no marker".to_string(), String::new(), String::new()));
    assert_eq!(split_hint("a(\u{FFFF}b\u{FFFF}, c\u{FFFF})").2, ", c)");
}

#[test]
fn the_start_of_a_line_is_counted_in_characters() {
    assert_eq!(line_start_index("ab\ncd\nef", 0), 0);
    assert_eq!(line_start_index("ab\ncd\nef", 1), 3);
    assert_eq!(line_start_index("ab\ncd\nef", 2), 6);
    assert_eq!(line_start_index("é\nx", 1), 2);
}

#[test]
fn snippets_appear_at_the_start_of_a_line_with_its_indent() {
    let text = "func f():\n\t\tfo";
    let start = text.chars().count() - 2;
    let found = snippets_for(text, start, "fo", &[]);
    assert_eq!(found.iter().map(|s| s.label.as_str()).collect::<Vec<_>>(), vec!["for (snippet)", "fore (snippet)"]);
    assert_eq!(found[0].insert, "for i in range(10):\n\t\t\tpass");
    let inline = "var x = fo";
    assert!(snippets_for(inline, inline.chars().count() - 2, "fo", &[]).is_empty());
    assert!(snippets_for(text, start + 1, "f", &[]).is_empty());
}

#[test]
fn csharp_style_ember_offers_godot_methods_in_csharp_style() {
    let items = serde_json::json!([
        {"display": "move_and_slide()", "insert": "move_and_slide()", "kind": 1},
        {"display": "velocity", "insert": "velocity", "kind": 4}
    ]);
    let out = csharp_names(&items);
    assert_eq!(out[0]["insert"], "MoveAndSlide()");
    assert_ne!(out[1]["insert"], "velocity");
}

#[test]
fn engine_suggestions_for_own_members_use_the_written_names() {
    let items = serde_json::json!([
        {"display": "helper_method()", "insert": "helper_method()", "kind": 1},
        {"display": "score_count", "insert": "score_count", "kind": 4},
        {"display": "move_and_slide()", "insert": "move_and_slide()", "kind": 1}
    ]);
    let written: std::collections::HashMap<String, String> =
        [("helper_method".to_string(), "HelperMethod".to_string()), ("score_count".to_string(), "scoreCount".to_string())]
            .into_iter()
            .collect();
    let out = csharp_names(&own_names(&items, &written));
    assert_eq!(out[0]["insert"], "HelperMethod()");
    assert_eq!(out[1]["insert"], "scoreCount");
    assert_eq!(out[2]["insert"], "MoveAndSlide()");
}
