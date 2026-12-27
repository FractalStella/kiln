use super::*;

fn temp(label: &str) -> PathBuf {
    let dir: PathBuf = std::env::temp_dir().join(format!("kiln-scripts-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn names_become_script_stems() {
    assert_eq!(safe_stem(" Player Mover.gd "), "Player_Mover");
    assert_eq!(safe_stem("mover.ember"), "mover");
    assert_eq!(safe_stem("???"), "");
}

#[test]
fn every_template_compiles_in_every_language() {
    for base in ["Node", "Node2D", "Node3D", "CharacterBody2D", "CharacterBody3D", "Sprite2D", "Control"] {
        for template in 0..TEMPLATES.len() as u8 {
            let gd: String = gd_template(base, template);
            assert!(gd.starts_with(&format!("extends {}", if base == "Node" { "Node" } else { base })), "{base} {template}");
            crate::gdscript::parse(&gd).unwrap_or_else(|diag| panic!("{base} template {template} does not compile: {diag:?}"));
            assert_eq!(script_text(base, template, GDSCRIPT, "thing"), gd);
            assert!(script_text(base, template, EMBER, "thing").starts_with(&format!("class Thing : {base}\n")));
        }
    }
}

#[test]
fn creating_scripts_writes_the_file_and_its_uid() {
    let dir: PathBuf = temp("create").join("scripts");
    for (kind, name) in [(GDSCRIPT, "plain.gd"), (EMBER, "braces.ember")] {
        let source = create_script(&dir, name, kind, 1, "Node2D").unwrap();
        assert_eq!(source, dir.join(name));
        assert!(dir.join(format!("{name}.uid")).is_file());
    }
    assert!(create_script(&dir, "plain", GDSCRIPT, 0, "Node").is_err());
    assert!(create_script(&dir, "braces", EMBER, 0, "Node").is_err());
    assert!(create_script(&dir, "  ", GDSCRIPT, 0, "Node").is_err());
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
}

#[test]
fn scripts_are_listed_with_their_language() {
    let dir: PathBuf = temp("list");
    create_script(&dir, "b", GDSCRIPT, 0, "Node").unwrap();
    create_script(&dir, "c", EMBER, 0, "Node").unwrap();
    let files: Vec<(PathBuf, usize, bool)> = std::fs::read_dir(&dir).unwrap().flatten().map(|entry| (entry.path(), 0, false)).collect();
    let entries: Vec<(String, bool)> =
        script_entries(&files).iter().map(|e| (e.path.file_name().unwrap().to_string_lossy().into_owned(), e.ember)).collect();
    assert_eq!(entries, [("b.gd".to_string(), false), ("c.ember".to_string(), true)]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_script_lists_its_variables_with_their_types() {
    let found =
        script_variables(Path::new("a.gd"), "extends Node\n\n@export var speed: float = 2.0\nvar loose\n\nfunc f():\n\tvar inside = 1\n");
    let short: Vec<(&str, &str)> = found.iter().map(|v| (v.0.as_str(), v.1.as_str())).collect();
    assert_eq!(short, vec![("speed", "float"), ("loose", "no declared type")]);
    assert!(script_variables(Path::new("a.cs"), "int x;").is_empty());
    let ember = script_variables(Path::new("a.ember"), "class A : Node\n\n[Export] float speed = 2.0;\n");
    assert_eq!(ember, vec![("speed".to_string(), "float".to_string(), 2)]);
}

#[test]
fn templates_raise_no_unused_parameter_warning() {
    let db = crate::gdscript::ide::Db::new();
    for base in ["Node", "Node2D", "Node3D", "CharacterBody2D", "CharacterBody3D", "Sprite2D", "Control"] {
        for template in 0..TEMPLATES.len() as u8 {
            let gd: String = gd_template(base, template);
            let found = crate::gdscript::lint::lint(&gd, &db, &[]);
            assert!(!found.iter().any(|d| d.msg.contains("never used")), "{base} template {template}: {found:?}");
        }
    }
}

#[test]
fn dropping_a_node_into_code_writes_its_path_or_an_onready_line() {
    use crate::modules::scripting::{NodeDrop, node_drop_text};
    let gd = std::path::Path::new("player.gd");
    let cs = std::path::Path::new("Player.cs");
    let sprite = NodeDrop { path: "Body/Sprite2D".into(), name: "Sprite2D".into(), class: "Sprite2D".into(), from: "Body/Sprite2D".into() };
    assert_eq!(node_drop_text(&sprite, gd, false), "$Body/Sprite2D");
    assert_eq!(node_drop_text(&sprite, gd, true), "@onready var sprite_2d: Sprite2D = $Body/Sprite2D");
    let http = NodeDrop { path: "HTTPRequest".into(), name: "HTTPRequest".into(), class: "HTTPRequest".into(), from: "HTTPRequest".into() };
    assert_eq!(node_drop_text(&http, gd, true), "@onready var http_request: HTTPRequest = $HTTPRequest");
    let spaced = NodeDrop { path: "Big Door".into(), name: "Big Door".into(), class: "Area2D".into(), from: "Big Door".into() };
    assert_eq!(node_drop_text(&spaced, gd, false), "$\"Big Door\"");
    assert_eq!(node_drop_text(&spaced, gd, true), "@onready var big_door: Area2D = $\"Big Door\"");
    let ember = std::path::Path::new("player.ember");
    assert_eq!(node_drop_text(&sprite, ember, true), "Sprite2D sprite_2d = $Body/Sprite2D;");
    assert_eq!(node_drop_text(&spaced, ember, true), "Area2D big_door = $'Big Door';");
    assert_eq!(node_drop_text(&sprite, cs, false), "GetNode<Sprite2D>(\"Body/Sprite2D\")");
    let unique = NodeDrop { path: "%HealthBar".into(), name: "HealthBar".into(), class: "ProgressBar".into(), from: "%HealthBar".into() };
    assert_eq!(node_drop_text(&unique, gd, true), "@onready var health_bar: ProgressBar = %HealthBar");
}

#[test]
fn addon_scripts_are_hidden() {
    let project = PathBuf::from("/g");
    let mine = ScriptEntry { path: project.join("player.gd"), ember: false };
    let theirs = ScriptEntry { path: project.join("addons").join("dialogue").join("box.gd"), ember: false };
    assert!(is_addon(&project, &theirs.path));
    assert!(!is_addon(&project, &mine.path));
    let shown = user_scripts(&project, vec![mine.clone(), theirs]);
    assert_eq!(shown.iter().map(|e| &e.path).collect::<Vec<_>>(), vec![&mine.path]);
}

#[test]
fn new_script_starts_in_the_games_language() {
    assert_eq!(preferred_language(false, false, EMBER), GDSCRIPT, "a game with no Ember scripts starts on GDScript");
    assert_eq!(preferred_language(false, true, GDSCRIPT), GDSCRIPT);
    assert_eq!(preferred_language(false, true, SHARP), EMBER);
    assert_eq!(preferred_language(true, false, GDSCRIPT), SHARP);
}
