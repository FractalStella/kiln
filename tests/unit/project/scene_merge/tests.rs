use super::*;
use crate::util::textmerge::merge_text;

fn nodes_of(t: &str) -> Vec<String> {
    let doc = parse_tscn(t);
    let nodes = doc.sections.iter().filter(|s| s.tag == "node");
    nodes.map(|s| node_path(s.unquoted("parent").as_deref(), &s.unquoted("name").unwrap_or_default())).collect()
}
const BASE: &str = "[gd_scene load_steps=3 format=3]\n\n[ext_resource type=\"Script\" path=\"res://p/ctl.gd\" id=\"1_a\"]\n\n[sub_resource type=\"CapsuleShape3D\" id=\"Cap_1\"]\nradius = 0.4\n\n[node name=\"Player\" type=\"CharacterBody3D\"]\nscript = ExtResource(\"1_a\")\n\n[node name=\"Collision\" type=\"CollisionShape3D\" parent=\".\"]\nshape = SubResource(\"Cap_1\")\n\n[node name=\"Model\" type=\"Node3D\" parent=\".\"]\ntransform = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0.5, 0)\n\n[node name=\"Camera\" type=\"Camera3D\" parent=\".\"]\nfov = 70.0\n\n[connection signal=\"ready\" from=\".\" to=\"Camera\" method=\"_x\"]\n";
fn local() -> String {
    BASE.to_string() + "\n[node name=\"Mesh\" type=\"MeshInstance3D\" parent=\"Model\"]\nvisible = true\n"
}
fn incoming() -> String {
    BASE.replace("fov = 70.0", "fov = 80.0").replace(
        "[connection signal=\"ready\"",
        "[node name=\"Crouch\" type=\"Node\" parent=\".\"]\nspeed = 2.0\n\n[connection signal=\"ready\"",
    ) + "[connection signal=\"tree_exited\" from=\"Crouch\" to=\".\" method=\"_y\"]\n"
}
#[test]
fn changes_on_both_sides_merge_node_by_node() {
    let m = merge_scene(BASE, &local(), &incoming()).unwrap();
    let n = nodes_of(&m.text);
    for need in [".", "Collision", "Model", "Camera", "Model/Mesh", "Crouch"] {
        assert!(n.contains(&need.to_string()), "{need} {n:?}\n{}", m.text);
    }
    assert!(m.text.contains("fov = 80.0") && m.text.contains("speed = 2.0") && m.text.contains("visible = true"), "{}", m.text);
    assert!(m.text.contains("tree_exited") && m.text.contains("signal=\"ready\""), "{}", m.text);
    assert!(
        m.text.contains("[sub_resource type=\"CapsuleShape3D\" id=\"Cap_1\"]")
            && m.text.contains("ExtResource(\"1_a\")")
            && m.text.contains("load_steps=3"),
        "{}",
        m.text
    );
    assert_eq!(m.added, 1);
    assert!(m.notes.is_empty(), "{:?}", m.notes);
    assert!(n.iter().position(|p| p == "Model").unwrap() < n.iter().position(|p| p == "Model/Mesh").unwrap());
    let again = parse_tscn(&m.text);
    assert_eq!(again.sections.iter().filter(|s| s.tag == "node").count(), 6);
}
#[test]
fn the_root_name_survives() {
    let m = merge_scene(BASE, &local(), &incoming()).unwrap();
    assert!(m.text.contains("[node name=\"Player\" type=\"CharacterBody3D\"]"), "{}", m.text);
}
#[test]
fn the_same_setting_changed_on_both_sides_keeps_yours_and_says_so() {
    let l = BASE.replace("fov = 70.0", "fov = 90.0");
    let i = BASE.replace("fov = 70.0", "fov = 60.0");
    let m = merge_scene(BASE, &l, &i).unwrap();
    assert!(m.text.contains("fov = 90.0") && !m.text.contains("fov = 60.0"));
    assert_eq!(m.notes, vec!["Camera: kept your fov".to_string()]);
    let same = merge_scene(BASE, &l, &l).unwrap();
    assert!(same.notes.is_empty());
}
#[test]
fn a_new_shape_in_the_library_comes_along_with_its_resource() {
    let i = BASE.replace("radius = 0.4", "radius = 0.9");
    let m = merge_scene(BASE, &local(), &i).unwrap();
    assert!(m.text.contains("radius = 0.9") && !m.text.contains("radius = 0.4"), "{}", m.text);
    let l2 = BASE.replace("radius = 0.4", "radius = 0.1");
    let m2 = merge_scene(BASE, &l2, BASE).unwrap();
    assert!(m2.text.contains("radius = 0.1"));
}
#[test]
fn removals_follow_whoever_did_not_edit() {
    let i = BASE.replace("[node name=\"Camera\" type=\"Camera3D\" parent=\".\"]\nfov = 70.0\n\n[connection signal=\"ready\" from=\".\" to=\"Camera\" method=\"_x\"]\n", "");
    let m = merge_scene(BASE, &local(), &i).unwrap();
    assert!(!nodes_of(&m.text).contains(&"Camera".to_string()) && !m.text.contains("[connection") && m.removed == 1, "{}", m.text);
    let edited = local().replace("fov = 70.0", "fov = 75.0");
    let m2 = merge_scene(BASE, &edited, &i).unwrap();
    assert!(nodes_of(&m2.text).contains(&"Camera".to_string()) && m2.notes.iter().any(|n| n.contains("stays")), "{:?}", m2.notes);
    let gone_here = BASE.replace(
        "[node name=\"Model\" type=\"Node3D\" parent=\".\"]\ntransform = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0.5, 0)\n\n",
        "",
    );
    let m3 = merge_scene(BASE, &gone_here, &incoming()).unwrap();
    assert!(!nodes_of(&m3.text).contains(&"Model".to_string()));
}
#[test]
fn a_filled_placeholder_keeps_its_children_when_the_library_changes_the_placeholder_position() {
    let i = BASE.replace("0, 0.5, 0)", "0, 1.5, 0)");
    let m = merge_scene(BASE, &local(), &i).unwrap();
    assert!(m.text.contains("0, 1.5, 0)") && nodes_of(&m.text).contains(&"Model/Mesh".to_string()));
}
#[test]
fn scripts_merge_by_line_unless_the_same_lines_changed() {
    let base = "a\nb\nc\nd\ne\n";
    assert_eq!(merge_text(base, "a\nB\nc\nd\ne\n", "a\nb\nc\nd\nE\n").unwrap(), "a\nB\nc\nd\nE\n");
    assert_eq!(merge_text(base, "x\na\nb\nc\nd\ne\n", "a\nb\nc\nd\ne\nz\n").unwrap(), "x\na\nb\nc\nd\ne\nz\n");
    assert!(merge_text(base, "a\nL\nc\nd\ne\n", "a\nR\nc\nd\ne\n").is_none());
    assert_eq!(merge_text(base, "a\nS\nc\nd\ne\n", "a\nS\nc\nd\nE\n").unwrap(), "a\nS\nc\nd\nE\n");
    assert_eq!(merge_text(base, base, "q\n").unwrap(), "q\n");
    assert_eq!(merge_text(base, "w\n", base).unwrap(), "w\n");
    assert_eq!(merge_text(base, "a\nb\nd\ne\n", "a\nb\nc\nd\nE\n").unwrap(), "a\nb\nd\nE\n");
}
