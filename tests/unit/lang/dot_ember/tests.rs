use super::*;

const ENEMY: &str = "class Enemy : Node2D\n\n[Export] private int health = 100;\nstring[] names = [];\n\nstate Chase {\n    void enter() => hit(1);\n}\n\nvoid hit(int power) {\n    health -= power;\n}\n";

fn game(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(crate::project::godot::GAME_FILE), "config_version=5\n").unwrap();
    for (name, text) in files {
        std::fs::write(dir.path().join(name), text).unwrap();
    }
    dir
}

#[test]
fn a_build_writes_what_the_engine_reads_and_says_what_changed() {
    let dir = game(&[
        ("enemy.ember", ENEMY),
        ("door.ember", "class Door : Node\n\nEnemy? guard;\n"),
        ("old.gd", "class_name Old extends Node\n"),
    ]);
    let first = build(dir.path()).unwrap();
    assert_eq!(first.first_error(), None);
    // The engine still gets what a build for something else has changed, and gets it once.
    assert_eq!(build_for_engine(dir.path()).unwrap().changes, first.changes);
    assert!(first.changes.classes);
    assert_eq!(first.changes.scripts.len(), 2);
    assert!(dir.path().join(".godot/ember/play/enemy.ember.gdc").is_file());
    assert!(dir.path().join(".godot/ember/export/enemy.ember.gdc").is_file());
    // Kiln's own look at the classes leaves Ember's alone.
    assert!(!class_cache::sync(dir.path()));

    assert_eq!(build_for_engine(dir.path()).unwrap().changes, Changes::default());

    std::fs::write(dir.path().join("enemy.ember"), ENEMY.replace("100", "50")).unwrap();
    let next = build_for_engine(dir.path()).unwrap();
    assert_eq!(next.changes, Changes { scripts: ["res://enemy.ember".to_string()].into(), classes: false });
}

#[test]
fn a_mistake_stops_the_export_and_keeps_the_last_good_build() {
    let dir = game(&[("enemy.ember", ENEMY)]);
    check_export(dir.path()).unwrap();
    let compiled = dir.path().join(".godot/ember/play/enemy.ember.gdc");
    let good = std::fs::read(&compiled).unwrap();
    std::fs::write(dir.path().join("enemy.ember"), ENEMY.replace("-= power", "-= powr")).unwrap();
    let built = build(dir.path()).unwrap();
    let (path, mistake) = built.errors().next().unwrap();
    assert_eq!(*path, dir.path().join("enemy.ember"));
    assert_eq!((mistake.line, mistake.col, mistake.end), (10, 14, 18));
    assert!(built.first_error().unwrap().starts_with("enemy.ember:11: "));
    assert!(built.problems.iter().any(|(_, d)| d.faded && d.warn), "a parameter nobody uses is faint");
    assert!(built.game.is_none());
    assert!(check_export(dir.path()).is_err());
    assert_eq!(std::fs::read(&compiled).unwrap(), good);
}

#[test]
fn a_game_without_ember_is_left_alone() {
    let dir = game(&[("old.gd", "extends Node\n")]);
    let built = build(dir.path()).unwrap();
    assert!(built.problems.is_empty() && built.changes == Changes::default() && built.game.is_none());
    assert!(!dir.path().join(".godot").exists());
}

#[test]
fn breakpoints_go_to_a_line_that_runs() {
    let dir = game(&[("enemy.ember", ENEMY)]);
    let running = build(dir.path()).unwrap().game.unwrap();
    // What is written since changes nothing for the game that runs.
    std::fs::write(dir.path().join("enemy.ember"), "class Enemy : Node2D\n").unwrap();
    assert_eq!(running.stops("res://enemy.ember", &[9, 10, 1]), vec![Some(10), Some(10), None]);
    assert_eq!(running.stops("res://missing.ember", &[0]), vec![None]);
}

#[test]
fn deleting_the_last_script_clears_what_was_made_of_it() {
    let dir = game(&[("enemy.ember", ENEMY)]);
    build(dir.path()).unwrap();
    std::fs::remove_file(dir.path().join("enemy.ember")).unwrap();
    assert!(build(dir.path()).unwrap().changes.classes);
    assert!(!dir.path().join(".godot/ember/play/enemy.ember.gdc").exists());
}

#[test]
fn the_outline_has_names_types_and_lines() {
    let found = outline(ENEMY);
    let fields: Vec<_> =
        found.members.iter().filter(|m| m.kind == SymKind::Var).map(|m| (m.name.as_str(), m.ty.as_deref(), m.line)).collect();
    assert_eq!(fields, [("health", Some("int"), 2), ("names", Some("string[]"), 3)]);
    assert_eq!(function_line(ENEMY, "hit"), Some(9));
    assert_eq!(function_line(ENEMY, "missing"), None);
    assert_eq!(main_class(ENEMY).as_deref(), Some("Enemy"));
}

#[test]
fn every_template_is_a_script_without_mistakes() {
    for base in ["Node", "Node2D", "Node3D", "CharacterBody2D", "CharacterBody3D", "Sprite2D", "Control", "Button", "MeshInstance3D"] {
        let scripts: Vec<(String, String)> =
            (0..5).map(|n| (format!("thing_{n}.ember"), template(&format!("thing_{n}"), base, n))).collect();
        let files: Vec<(&str, &str)> = scripts.iter().map(|(name, text)| (name.as_str(), text.as_str())).collect();
        let dir = game(&files);
        let built = build(dir.path()).unwrap();
        assert_eq!(built.first_error(), None, "{base}");
        assert!(built.problems.iter().all(|(_, d)| d.faded), "{base}: {:?}", built.problems);
    }
}

#[test]
fn a_class_never_takes_a_name_of_godot() {
    assert_eq!(class_name("big_door"), "BigDoor");
    assert_eq!(class_name("timer"), "TimerScript");
    assert!(class_name("3d_thing").starts_with("Script"));
}

#[test]
fn a_new_handler_has_the_arguments_of_its_signal() {
    let text = with_function(ENEMY, "_on_area_body_entered", "body: Node2D, tags: Array[String], what");
    assert!(text.ends_with("\n\nvoid _on_area_body_entered(Node2D body, string[] tags, Variant what) {\n}\n"), "{text}");
    let dir = game(&[("enemy.ember", &text)]);
    assert_eq!(build(dir.path()).unwrap().first_error(), None);
}

#[test]
fn a_paused_game_speaks_ember() {
    let dir = game(&[("enemy.ember", ENEMY)]);
    let call = ("res://enemy.ember".to_string(), 11, "hit".to_string());
    let running = build(dir.path()).unwrap().game.unwrap();
    assert_eq!(running.calls(std::slice::from_ref(&call)).unwrap(), vec![Some("hit".to_string())]);
    let given = vec![("power".to_string(), "1".to_string()), ("health".to_string(), "100".to_string())];
    let found = running.variables(&call, given).unwrap();
    let mut names: Vec<_> = found.iter().map(|v| (v.from, v.name.as_str())).collect();
    names.sort_unstable();
    assert_eq!(names, [(0, "power"), (1, "health")]);
    assert!(running.expression(&call, "health * 2").unwrap().contains('2'));
    assert!(running.expression(&call, "helth * 2").unwrap_err().contains("helth"));
}

#[test]
fn game_words_have_a_page() {
    assert!(help("tween").unwrap().contains("tween"));
    assert_eq!(help("nothing_like_it"), None);
}
