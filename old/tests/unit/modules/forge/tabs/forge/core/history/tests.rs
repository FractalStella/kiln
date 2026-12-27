use super::*;
use std::time::Duration;

#[test]
fn the_latest_action_of_any_kind_is_undone_first() {
    let mut h = Hist::default();
    h.sync_scene(2, 0);
    std::thread::sleep(Duration::from_millis(3));
    h.push(Step::Created { path: PathBuf::from("a.gd"), held: None }, "Create a.gd".into());
    assert_eq!(h.pick_undo(true), Pick::Other);
    h.done.pop();
    assert_eq!(h.pick_undo(true), Pick::Scene);
    assert_eq!(h.pick_undo(false), Pick::Nothing);
}

#[test]
fn a_scene_edit_after_a_file_step_comes_first() {
    let mut h = Hist::default();
    h.push(Step::Created { path: PathBuf::from("a.gd"), held: None }, "Create a.gd".into());
    std::thread::sleep(Duration::from_millis(3));
    h.sync_scene(1, 0);
    assert_eq!(h.pick_undo(true), Pick::Scene);
    h.marks.clear();
    assert_eq!(h.pick_undo(false), Pick::Other);
}

#[test]
fn a_new_action_forgets_what_could_be_redone() {
    let mut h = Hist::default();
    h.push(Step::Created { path: PathBuf::from("a.gd"), held: None }, "Create a.gd".into());
    let d = h.done.pop().unwrap();
    h.undone.push(d);
    h.sync_scene(0, 1);
    assert_eq!(h.pick_redo(true), Pick::Scene);
    h.push(Step::Created { path: PathBuf::from("b.gd"), held: None }, "Create b.gd".into());
    assert!(h.undone.is_empty() && h.redo_marks.is_empty());
}

#[test]
fn scene_marks_follow_the_hosts_stack_size() {
    let mut h = Hist::default();
    h.sync_scene(3, 0);
    assert_eq!(h.marks.len(), 3);
    h.sync_scene(1, 2);
    assert_eq!((h.marks.len(), h.redo_marks.len()), (1, 2));
    h.sync_scene(0, 0);
    assert!(h.marks.is_empty() && h.redo_marks.is_empty());
}

#[test]
fn quiet_mode_records_nothing() {
    let mut h = Hist::default();
    h.quiet = true;
    assert!(!h.push(Step::Created { path: PathBuf::from("a"), held: None }, "x".into()));
    assert!(h.done.is_empty());
}

#[test]
fn renaming_a_csharp_file_renames_its_class_and_constructor_only() {
    let text = "using Godot;\n\npublic partial class Player : CharacterBody2D\n{\n    public Player() { }\n    PlayerStats stats;\n    // Player moves\n}\n";
    let out = super::rename_csharp_class(text, "Player", "Hero");
    assert!(out.contains("public partial class Hero : CharacterBody2D"), "{out}");
    assert!(out.contains("public Hero() { }"), "{out}");
    assert!(out.contains("PlayerStats stats;"), "{out}");
    assert!(out.contains("// Player moves"), "{out}");
    assert_eq!(super::rename_csharp_class(text, "Player", "Bad Name"), text);
}

#[test]
fn a_case_only_rename_is_allowed_but_another_existing_file_is_not() {
    let dir = std::env::temp_dir().join(format!("kiln-case-rename-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (a, b) = (dir.join("Player.gd"), dir.join("player.gd"));
    std::fs::write(&a, "x").unwrap();
    assert!(!super::same_file_other_case(&a, &a));
    std::fs::write(&b, "y").unwrap();
    let same_disk_entry = std::fs::canonicalize(&a).ok() == std::fs::canonicalize(&b).ok();
    assert_eq!(super::same_file_other_case(&a, &b), same_disk_entry);
    let _ = std::fs::remove_dir_all(&dir);
}
