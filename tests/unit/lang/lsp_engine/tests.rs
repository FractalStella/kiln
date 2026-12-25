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
    assert!(
        with_engine_but_no_project
            .prepare("file:///tmp/nowhere/a.gd", "", Style::Gd)
            .is_some_and(|p| p.root.ends_with("kiln-loose-scripts"))
    );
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

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_a_loose_script_and_an_unsaved_script_are_answered_by_the_engine() {
    if crate::platform::engine::binary().is_none() {
        return;
    }
    let mut bridge = EngineBridge::new();
    let folder = std::env::temp_dir().join(format!("kiln-loose-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let loose = uri_of_path(&folder.join("alone.gd"));
    let wrong = "extends Node\nfunc f():\n\tvar n: int = \"words\"\n";
    let found = bridge.diagnostics(&loose, wrong, Style::Gd).expect("the engine answers outside a project");
    assert!(found.iter().any(|d| d.line == 2 && !d.warn), "{found:?}");
    std::fs::write(folder.join("game.kgame"), "config_version=5\n").unwrap();
    let unsaved = uri_of_path(&folder.join("never_saved.gd"));
    let text = "extends Node\nvar speed := 2\nfunc f():\n\treturn speed\n";
    let at = bridge.definition(&unsaved, text, Style::Gd, 3, 10).expect("engine").expect("found");
    assert_eq!((at["uri"].as_str(), at["range"]["start"]["line"].as_u64()), (Some(unsaved.as_str()), Some(1)));
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_csharp_style_scripts_are_completed_defined_and_marked_by_the_engine() {
    if crate::platform::engine::binary().is_none() {
        return;
    }
    let mut bridge = EngineBridge::new();
    let folder = std::env::temp_dir().join(format!("kiln-cs-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("game.kgame"), "config_version=5\n").unwrap();
    let uri = uri_of_path(&folder.join("hero.kn"));
    let typing = "public partial class Hero : Node2D\n{\n    public void Walk()\n    {\n        Position.\n    }\n}\n";
    let found = bridge.completion(&uri, typing, Style::Cs, 4, 17).expect("completion");
    assert!(found.as_array().unwrap().iter().any(|i| i["label"] == "Length()" || i["label"] == "X"), "{found}");
    let code = "public partial class Hero : Node2D\n{\n    private int speed = 2;\n    public int Walk()\n    {\n        return speed;\n    }\n}\n";
    let at = bridge.definition(&uri, code, Style::Cs, 5, 16).expect("engine").expect("found");
    assert_eq!(at["range"]["start"]["line"], 2, "{at}");
    let wrong = "public partial class Hero : Node2D\n{\n    public void Walk()\n    {\n        int count = \"many\";\n    }\n}\n";
    let marks = bridge.diagnostics(&uri, wrong, Style::Cs).expect("diagnostics");
    assert!(marks.iter().any(|d| d.line == 4 && !d.warn), "{marks:?}");
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn node_access_and_scene_types_are_found_for_typed_completion() {
    assert_eq!(node_access_before("func f():\n\t$Score."), Some((11, "$Score".into(), "Score".into())));
    assert_eq!(node_access_before("\tvar a = $Hud/Score."), Some((9, "$Hud/Score".into(), "Hud/Score".into())));
    assert_eq!(node_access_before("\t$\"My Node\"."), Some((1, "$\"My Node\"".into(), "My Node".into())));
    assert_eq!(node_access_before("\tget_node(\"Score\")."), Some((1, "get_node(\"Score\")".into(), "Score".into())));
    assert_eq!(node_access_before("\tscore."), None);
    assert_eq!(node_access_before("\t$../Other."), None);
    let scene = "[gd_scene format=3]\n\n[ext_resource type=\"Script\" path=\"res://hud.gd\" id=\"1\"]\n\n[node name=\"Root\" type=\"Node\"]\n\n[node name=\"Hud\" type=\"Control\" parent=\".\"]\nscript = ExtResource(\"1\")\n\n[node name=\"Score\" type=\"Label\" parent=\"Hud\"]\n\n[node name=\"Box\" type=\"VBoxContainer\" parent=\"Hud\"]\n\n[node name=\"Name\" type=\"Label\" parent=\"Hud/Box\"]\n\n[node name=\"Away\" type=\"Node\" parent=\".\"]\n";
    let found = scene_node_types(scene, "res://hud.gd");
    assert_eq!(found, vec![("Score".into(), "Label".into()), ("Box".into(), "VBoxContainer".into()), ("Box/Name".into(), "Label".into())]);
}

#[test]
fn node_paths_written_in_a_script_are_found_with_their_place() {
    let text = "@onready var s = $Body/Sprite2D\nvar label = $\"Hud/Score Label\"\nvar bar = $%Health.value\nfunc f():\n\tget_node(\"../Door\").open()\n\tvar t = \"Cost: $5\" # $Nope in a comment\n\tvar up = $../Sibling\n";
    let found: Vec<String> = super::node_paths_in_script(text).into_iter().map(|f| f.3).collect();
    assert_eq!(found, vec!["Body/Sprite2D", "Hud/Score Label", "%Health", "../Door", "../Sibling"]);
}

#[test]
fn a_node_path_that_no_scene_has_is_reported_and_instanced_scenes_are_trusted() {
    let scene = "[gd_scene format=3]\n\n[ext_resource type=\"Script\" path=\"res://player.gd\" id=\"1\"]\n[ext_resource type=\"PackedScene\" path=\"res://gun.tscn\" id=\"2\"]\n\n[node name=\"Player\" type=\"CharacterBody2D\"]\nscript = ExtResource(\"1\")\n\n[node name=\"Body\" type=\"Node2D\" parent=\".\"]\n\n[node name=\"Sprite2D\" type=\"Sprite2D\" parent=\"Body\"]\n\n[node name=\"Health\" type=\"ProgressBar\" parent=\".\"]\nunique_name_in_owner = true\n\n[node name=\"Gun\" parent=\".\" instance=ExtResource(\"2\")]\n";
    let uses = super::script_uses_in_scene("res://player.tscn", scene, "res://player.gd");
    assert_eq!(uses.len(), 1);
    let u = &uses[0];
    assert_eq!(super::resolves(u, "Body/Sprite2D"), Some(true));
    assert_eq!(super::resolves(u, "Body/Sprite"), Some(false));
    assert_eq!(super::resolves(u, "%Health"), Some(true));
    assert_eq!(super::resolves(u, "%Mana"), Some(false));
    assert_eq!(super::resolves(u, "Gun/Muzzle"), None);
    assert_eq!(super::resolves(u, "/root/Game"), None);
}

#[test]
fn connections_into_a_script_are_listed_for_its_node() {
    let scene = "[gd_scene format=3]\n\n[ext_resource type=\"Script\" path=\"res://door.gd\" id=\"1\"]\n\n[node name=\"Level\" type=\"Node2D\"]\n\n[node name=\"Door\" type=\"Area2D\" parent=\".\"]\nscript = ExtResource(\"1\")\n\n[connection signal=\"body_entered\" from=\"Door\" to=\"Door\" method=\"_on_body_entered\"]\n[connection signal=\"ready\" from=\".\" to=\".\" method=\"_on_level_ready\"]\n";
    let uses = super::script_uses_in_scene("res://level.tscn", scene, "res://door.gd");
    let calls: Vec<(&str, &str, &str)> = uses[0].calls.iter().map(|c| (c.signal.as_str(), c.from.as_str(), c.method.as_str())).collect();
    assert_eq!(calls, [("body_entered", "Door", "_on_body_entered")]);
}

#[test]
fn a_connection_to_a_method_the_script_inherits_is_not_reported() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    let scene = "[gd_scene format=3]\n\n[ext_resource type=\"Script\" path=\"res://door.gd\" id=\"1\"]\n\n[node name=\"Door\" type=\"Area2D\"]\nscript = ExtResource(\"1\")\n\n[connection signal=\"body_entered\" from=\".\" to=\".\" method=\"_on_body_entered\"]\n[connection signal=\"body_exited\" from=\".\" to=\".\" method=\"_on_body_exited\"]\n";
    std::fs::write(root.join("door.tscn"), scene).unwrap();
    std::fs::write(root.join("base.gd"), "class_name Openable\nextends \"root.gd\"\n").unwrap();
    std::fs::write(root.join("root.gd"), "extends Area2D\nfunc _on_body_entered(_body):\n\tpass\n").unwrap();
    let found = missing_connection_diags(root, "res://door.gd", "extends Openable\n");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].msg.contains("_on_body_exited"), "{found:?}");
}

#[test]
fn an_unsaved_copy_keeps_its_line_numbers_and_old_copies_go() {
    assert_eq!(without_class_name("@tool\nclass_name Hero\nextends Node\n"), "@tool\n\nextends Node\n");
    assert_eq!(without_class_name("class_name Hero extends Node\nvar a"), "extends Node\nvar a");
    assert_eq!(without_class_name("@tool class_name Hero extends Node\n"), "@tool extends Node\n");
    assert_eq!(without_class_name("@icon(\"res://a.png\") class_name Hero"), "@icon(\"res://a.png\") ");
    let folder = tempfile::tempdir().unwrap();
    let res = shadow_res(folder.path(), Path::new("/nowhere/hero.gd"), "class_name Hero\n").unwrap();
    let copies = folder.path().join(".godot/kiln_unsaved");
    assert!(folder.path().join(res.trim_start_matches("res://")).is_file());
    remove_old_files(&copies, UNSAVED_KEPT);
    assert_eq!(std::fs::read_dir(&copies).unwrap().count(), 1, "a new copy stays");
    std::fs::write(copies.join("unsaved_notes.gd"), "mine").unwrap();
    remove_old_files(&copies, Duration::ZERO);
    let left: Vec<_> = std::fs::read_dir(&copies).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(left, ["unsaved_notes.gd"], "only its own copies go");
}
