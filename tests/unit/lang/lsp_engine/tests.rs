use super::*;

#[test]
fn uris_and_paths_round_trip_including_spaces() {
    let path: &Path = Path::new("/home/user/My Game/scripts/a b.gd");
    let uri: String = uri_of_path(path);
    assert_eq!(uri, "file:///home/user/My%20Game/scripts/a%20b.gd");
    assert_eq!(path_of_uri(&uri), Some(path.to_path_buf()));
    assert_eq!(path_of_uri("untitled:1"), None);
    assert_eq!(path_of_uri("file:///a%2"), Some(PathBuf::from("/a%2")));
}

#[test]
fn completion_items_are_sorted_by_scope_without_repeats() {
    let result: Value = json!({"items": [
        {"display": "zeta", "insert": "zeta", "kind": 3, "location": 1024},
        {"display": "alpha", "insert": "alpha", "kind": 3, "location": 0},
        {"display": "alpha", "insert": "alpha", "kind": 3, "location": 1024},
        {"display": "run()", "insert": "run(", "kind": 1, "location": 0}
    ]});
    let items: Vec<Value> = completion_items(&result);
    let labels: Vec<&str> = items.iter().map(|item| item["label"].as_str().unwrap()).collect();
    assert_eq!(labels, vec!["alpha", "run()", "zeta"]);
    assert_eq!(
        (items[1]["kind"].as_u64(), items[1]["detail"].as_str(), items[1]["insertText"].as_str()),
        (Some(3), Some("function"), Some("run("))
    );
}

#[test]
fn a_call_hint_becomes_signature_help_with_the_active_parameter() {
    let help: Value = signature_help("void add(a: int, \u{FFFF}b: int\u{FFFF}, c: int)").unwrap();
    assert_eq!(help["signatures"][0]["label"], "void add(a: int, b: int, c: int)");
    assert_eq!(help["activeParameter"], 1);
    assert_eq!(signature_help("f(\u{FFFF}x\u{FFFF})").unwrap()["activeParameter"], 0);
    assert!(signature_help("").is_none());
}

#[test]
fn without_an_engine_or_a_project_nothing_is_asked() {
    let mut bridge: EngineBridge = EngineBridge::without_engine();
    assert!(bridge.diagnostics("file:///tmp/a.gd", "extends Node\n", Style::Gd).is_none());
    assert!(bridge.completion("file:///tmp/a.gd", "x", Style::Gd, 0, 0).is_none());
    let with_engine_but_no_project: EngineBridge =
        EngineBridge { engine: Some(PathBuf::from("/does/not/exist")), workers: HashMap::new(), failed: HashSet::new() };
    assert!(with_engine_but_no_project.prepare("file:///tmp/nowhere/a.gd", "", Style::Gd).is_none());
    assert!(with_engine_but_no_project.prepare("file:///tmp/a.txt", "", Style::Gd).is_none());
}

#[test]
fn node_paths_are_offered_relative_to_the_node_that_has_the_script() {
    let scene = "[ext_resource type=\"Script\" path=\"res://hero.gd\" id=\"1\"]\n\n[node name=\"Level\" type=\"Node2D\"]\n\n[node name=\"Hero\" type=\"Node2D\" parent=\".\"]\nscript = ExtResource(\"1\")\n\n[node name=\"Arm\" type=\"Node2D\" parent=\"Hero\"]\n\n[node name=\"Sun\" type=\"Node2D\" parent=\".\"]\n";
    assert_eq!(scene_node_paths(scene, "res://hero.gd"), ["..", "Arm", "../Sun"]);
    assert_eq!(node_prefix("var a = $Ar"), Some(("Ar".to_string(), false)));
    assert_eq!(node_prefix("get_node(\"../S"), Some(("../S".to_string(), true)));
    assert_eq!(node_prefix("var b = 2"), None);
    assert_eq!(insertion_for_node("../Sun", false), "\"../Sun\"");
    assert_eq!(insertion_for_node("Arm", false), "Arm");
}
