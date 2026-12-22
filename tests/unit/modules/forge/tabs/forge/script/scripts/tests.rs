use super::*;

fn temp(label: &str) -> PathBuf {
    let dir: PathBuf = std::env::temp_dir().join(format!("kiln-scripts-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn names_become_script_stems() {
    assert_eq!(safe_stem(" Player Mover.kn "), "Player_Mover");
    assert_eq!(safe_stem("???"), "");
}

#[test]
fn every_template_compiles_in_every_language() {
    for base in ["Node", "Node2D", "Node3D", "CharacterBody2D", "CharacterBody3D", "Sprite2D", "Control"] {
        for template in 0..TEMPLATES.len() as u8 {
            let gd: String = gd_template(base, template);
            assert!(gd.starts_with(&format!("extends {}", if base == "Node" { "Node" } else { base })), "{base} {template}");
            crate::ember::compile(&gd, crate::ember::Style::Gd)
                .unwrap_or_else(|diag| panic!("{base} template {template} does not compile: {diag:?}"));
            for kind in [1_u8, 2] {
                let text: String = script_text(base, template, kind, "Thing");
                let style: crate::ember::Style = crate::ember::detect(&text);
                crate::ember::compile(&text, style).unwrap_or_else(|diag| panic!("{base} template {template} kind {kind}: {diag:?}"));
            }
        }
    }
}

#[test]
fn braced_light_script_compiles_to_lifecycle_functions() {
    let source: &str = "public partial class Sun : DirectionalLight3D {\n    int myApple;\n    public void _Ready() { myApple = 1; }\n    public void _Process(float delta) { print(myApple); }\n}\n";
    let style: crate::ember::Style = crate::ember::detect(source);
    let (gd, _lines): (String, Vec<u32>) = crate::ember::compile(source, style).unwrap_or_else(|diag| panic!("{diag:?}"));
    assert!(gd.contains("extends DirectionalLight3D"), "{gd}");
    assert!(gd.contains("func _ready()"), "{gd}");
    assert!(gd.contains("func _process(delta: float)"), "{gd}");
    assert!(gd.contains("print(my_apple)") || gd.contains("print(myApple)"), "{gd}");
}

#[test]
fn creating_scripts_writes_source_and_runtime() {
    let dir: PathBuf = temp("create").join("scripts");
    for (kind, name) in [(0_u8, "plain"), (1, "light"), (2, "braces")] {
        let (source, runtime) = create_script(&dir, name, kind, 1, "Node2D").unwrap();
        assert!(source.is_file() && runtime.is_file(), "{name}");
        assert_eq!(source.extension().unwrap() == "gd", kind == 0);
        assert_eq!(runtime.extension().unwrap(), "gd");
        if kind > 0 {
            assert!(std::fs::read_to_string(&runtime).unwrap().contains("kiln-generated-from"));
        }
    }
    assert!(create_script(&dir, "plain", 0, 0, "Node").is_err());
    assert!(create_script(&dir, "braces", 0, 0, "Node").is_err());
    assert!(create_script(&dir, "  ", 0, 0, "Node").is_err());
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
}

#[test]
fn the_runtime_file_follows_the_ember_source() {
    let dir: PathBuf = temp("runtime");
    let (source, runtime) = create_script(&dir, "thing", 2, 0, "Node").unwrap();
    assert_eq!(runtime_for(&source).unwrap(), runtime);
    assert_eq!(source_for(&runtime), source);
    std::fs::remove_file(&runtime).unwrap();
    assert!(runtime_for(&source).unwrap().is_file());
    let plain: PathBuf = dir.join("plain.gd");
    std::fs::write(&plain, "extends Node\n").unwrap();
    assert_eq!(source_for(&plain), plain);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn generated_files_are_hidden_from_the_list() {
    let dir: PathBuf = temp("list");
    create_script(&dir, "a", 2, 0, "Node").unwrap();
    create_script(&dir, "b", 0, 0, "Node").unwrap();
    let files: Vec<(PathBuf, usize, bool)> = std::fs::read_dir(&dir).unwrap().flatten().map(|entry| (entry.path(), 0, false)).collect();
    let entries: Vec<ScriptEntry> = script_entries(&files);
    assert_eq!(entries.len(), 2);
    assert!(entries[0].ember && entries[0].path.extension().unwrap() == "kn");
    assert!(!entries[1].ember);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_script_lists_its_variables_with_their_types() {
    let found =
        script_variables(Path::new("a.gd"), "extends Node\n\n@export var speed: float = 2.0\nvar loose\n\nfunc f():\n\tvar inside = 1\n");
    let short: Vec<(&str, &str)> = found.iter().map(|v| (v.0.as_str(), v.1.as_str())).collect();
    assert_eq!(short, vec![("speed", "float"), ("loose", "no declared type")]);
    assert!(script_variables(Path::new("a.cs"), "int x;").is_empty());
}

#[test]
fn templates_raise_no_unused_parameter_warning() {
    let db = crate::ember::ide::Db::new();
    for base in ["Node", "Node2D", "Node3D", "CharacterBody2D", "CharacterBody3D", "Sprite2D", "Control"] {
        for template in 0..TEMPLATES.len() as u8 {
            let gd: String = gd_template(base, template);
            let found = crate::ember::lint::lint(&gd, crate::ember::Style::Gd, &db, &[]);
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
    assert_eq!(preferred_language(false, false, 2), 0, "a game with no Ember scripts starts on GDScript");
    assert_eq!(preferred_language(false, true, 1), 1);
    assert_eq!(preferred_language(false, true, SHARP), 2);
    assert_eq!(preferred_language(true, false, 0), SHARP);
}
