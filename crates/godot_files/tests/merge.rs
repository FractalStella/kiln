//! Tests of putting two versions of a scene together.

use kiln_godot_files::merge::{Merged, merge};
use kiln_godot_files::scene::Scene;
use kiln_godot_files::text::Text;

const BASE: &str = r#"[gd_scene load_steps=3 format=3]

[ext_resource type="Script" path="res://p/ctl.gd" id="1_a"]

[sub_resource type="CapsuleShape3D" id="Cap_1"]
radius = 0.4
height = 2.0

[node name="Player" type="CharacterBody3D"]
script = ExtResource("1_a")

[node name="Collision" type="CollisionShape3D" parent="."]
shape = SubResource("Cap_1")

[node name="Model" type="Node3D" parent="."]
position = Vector3(0, 0.5, 0)

[node name="Camera" type="Camera3D" parent="."]
fov = 70.0

[connection signal="ready" from="." to="Camera" method="_x"]
"#;
const MODEL: &str = "[node name=\"Model\" type=\"Node3D\" parent=\".\"]\nposition = Vector3(0, 0.5, 0)\n\n";
const CAMERA: &str = "[node name=\"Camera\" type=\"Camera3D\" parent=\".\"]\nfov = 70.0\n\n";
const CALL: &str = "[connection signal=\"ready\" from=\".\" to=\"Camera\" method=\"_x\"]\n";

/// The scene with a node added after the others.
fn with_node(text: &str, node: &str) -> String {
    text.replace("[connection signal=\"ready\"", &format!("{node}\n\n[connection signal=\"ready\""))
}
fn mine() -> String {
    with_node(BASE, "[node name=\"Mesh\" type=\"MeshInstance3D\" parent=\"Model\"]\nvisible = true")
}
fn put(base: &str, mine: &str, theirs: &str) -> Merged {
    let merged = merge(base, mine, theirs).unwrap();
    let text = Text::read(&merged.text).unwrap();
    // Every id that is used is there once, before it is used, and every node is below the one it is in.
    let mut seen = vec![];
    for section in &text.sections {
        for (_, value) in section.fields().chain(section.settings()) {
            for used in value.0.split("Resource(\"").skip(1) {
                assert!(seen.contains(&used.split('"').next().unwrap().to_string()), "{used} in {}", merged.text);
            }
        }
        if let Some(id) = section.field_text("id") {
            assert!(!seen.contains(&id), "{id} twice in {}", merged.text);
            seen.push(id);
        }
    }
    merged
}
fn nodes(text: &str) -> Vec<String> {
    Scene::of(&Text::read(text).unwrap()).nodes.into_iter().map(|node| node.path).collect()
}

#[test]
fn changes_on_both_sides_come_together() {
    let theirs = with_node(&BASE.replace("fov = 70.0", "fov = 80.0"), "[node name=\"Crouch\" type=\"Node\" parent=\".\"]\nspeed = 2.0")
        + "[connection signal=\"tree_exited\" from=\"Crouch\" to=\".\" method=\"_y\"]\n";
    let merged = put(BASE, &mine(), &theirs);
    let expected = with_node(&mine().replace("fov = 70.0", "fov = 80.0"), "[node name=\"Crouch\" type=\"Node\" parent=\".\"]\nspeed = 2.0")
        + "[connection signal=\"tree_exited\" from=\"Crouch\" to=\".\" method=\"_y\"]\n";
    assert_eq!(merged.text, expected);
    assert_eq!((merged.added, merged.updated, merged.removed, merged.notes), (1, 1, 0, vec![]));
}

#[test]
fn what_nobody_changed_keeps_every_letter() {
    let odd = mine().replace("fov = 70.0", "fov =   70.0\n; my comment") + "\n\n";
    assert_eq!(put(BASE, &odd, BASE).text, odd);
    assert_eq!(put(BASE, &odd, &odd).text, odd);
    let new_ids = BASE.replace("1_a", "7_x").replace("load_steps=3 ", "").replace("[gd_scene ", "[gd_scene uid=\"uid://b\" ");
    assert_eq!(put(BASE, &odd, &new_ids).text, odd, "the engine only gave new ids");
    let merged = put(BASE, &odd, &BASE.replace("Vector3(0, 0.5, 0)", "Vector3(0, 9, 0)"));
    assert!(merged.text.contains("fov =   70.0\n; my comment") && merged.text.contains("Vector3(0, 9, 0)"), "{}", merged.text);
}

#[test]
fn a_clash_keeps_mine_and_their_other_changes() {
    let merged = put(BASE, &BASE.replace("fov = 70.0", "fov = 90.0"), &BASE.replace("fov = 70.0", "fov = 60.0\nnear = 0.2"));
    assert_eq!(merged.text, BASE.replace("fov = 70.0", "fov = 90.0\nnear = 0.2"));
    assert_eq!(merged.notes, ["Camera: kept your fov"]);
    let both = BASE.replace("fov = 70.0", "fov = 90.0");
    assert_eq!(put(BASE, &both, &both).notes, [""; 0]);
}

#[test]
fn a_part_changes_piece_by_piece() {
    let merged = put(BASE, &mine().replace("radius = 0.4", "radius = 0.1"), &BASE.replace("height = 2.0", "height = 3.0"));
    assert_eq!(merged.text, mine().replace("radius = 0.4", "radius = 0.1").replace("height = 2.0", "height = 3.0"));
    assert!(merged.notes.is_empty());
}

#[test]
fn the_same_id_for_two_things_is_no_clash() {
    let add = |name: &str| {
        let file = format!("[ext_resource type=\"Script\" path=\"res://{name}.gd\" id=\"2_b\"]\n");
        let part = format!("[sub_resource type=\"BoxShape3D\" id=\"Box_1\"]\nname = \"{name}\"\nscript = ExtResource(\"2_b\")\n\n");
        let text = BASE
            .replace("id=\"1_a\"]\n", &format!("id=\"1_a\"]\n{file}"))
            .replace("[node name=\"Player\"", &(part + "[node name=\"Player\""));
        with_node(
            &text,
            &format!("[node name=\"{name}\" type=\"Node\" parent=\".\"]\nshape = SubResource(\"Box_1\")\nscript = ExtResource(\"2_b\")"),
        )
        .replace("load_steps=3", "load_steps=5")
    };
    let merged = put(BASE, &add("one"), &add("two"));
    assert_eq!(nodes(&merged.text), [".", "Collision", "Model", "Camera", "one", "two"]);
    let scene = Text::read(&merged.text).unwrap();
    for name in ["one", "two"] {
        let node = scene.sections.iter().find(|s| s.name == "node" && s.field_text("name").as_deref() == Some(name)).unwrap();
        let id = node.get("shape").unwrap().0.replace("SubResource(\"", "").replace("\")", "");
        let part = scene.sections.iter().find(|s| s.name == "sub_resource" && s.field_text("id").as_ref() == Some(&id)).unwrap();
        assert_eq!(part.get("name").unwrap().text().as_deref(), Some(name));
        let node = Scene::of(&scene).node(name).unwrap().clone();
        assert_eq!(node.script, kiln_godot_files::scene::NodeScript::File(format!("res://{name}.gd")));
    }
    assert!(merged.text.contains("load_steps=7") && merged.notes.is_empty());
    let same = put(BASE, &add("one"), &add("one"));
    assert_eq!(same.text, add("one"), "both added the same");
}

#[test]
fn removed_nodes() {
    let gone = BASE.replace(CAMERA, "").replace(CALL, "");
    let merged = put(BASE, &mine(), &gone);
    assert_eq!((nodes(&merged.text).contains(&"Camera".into()), merged.text.contains("[connection"), merged.removed), (false, false, 1));

    let merged = put(BASE, &mine().replace("fov = 70.0", "fov = 75.0"), &gone);
    assert!(merged.text.contains("fov = 75.0") && merged.notes == ["Camera: they removed it but you changed it, so it stays"]);

    let without = BASE.replace(MODEL, "");
    let merged = put(BASE, &without, &mine().replace("Vector3(0, 0.5, 0)", "Vector3(0, 9, 0)"));
    assert_eq!(merged.text, without);
    assert_eq!(merged.notes.len(), 2, "what of theirs is left out is said: {:?}", merged.notes);
}

#[test]
fn work_in_a_node_they_removed_is_not_lost() {
    let merged = put(BASE, &mine(), &BASE.replace(MODEL, ""));
    assert_eq!(merged.text, mine(), "a node stays with the one it is in");
}

#[test]
fn a_file_or_part_goes_with_the_last_node_that_uses_it() {
    let part = "[sub_resource type=\"CapsuleShape3D\" id=\"Cap_1\"]\nradius = 0.4\nheight = 2.0\n\n";
    let node = "[node name=\"Collision\" type=\"CollisionShape3D\" parent=\".\"]\nshape = SubResource(\"Cap_1\")\n\n";
    let theirs = BASE.replace(part, "").replace(node, "").replace("load_steps=3", "load_steps=2");
    assert_eq!(put(BASE, &mine(), &theirs).text, mine().replace(part, "").replace(node, "").replace("load_steps=3", "load_steps=2"));
    // Mine still uses it in a new place.
    let used = with_node(BASE, "[node name=\"Other\" type=\"CollisionShape3D\" parent=\".\"]\nshape = SubResource(\"Cap_1\")");
    assert!(put(BASE, &used, &theirs).text.contains(part));
}

#[test]
fn calls_into_a_placed_scene_stay() {
    let call = "[connection signal=\"hit\" from=\"Enemy/Body\" to=\".\" method=\"_hit\"]\n\n[editable path=\"Enemy\"]\n";
    let base = with_node(BASE, "[node name=\"Enemy\" parent=\".\" instance=ExtResource(\"1_a\")]") + call;
    let theirs = base.replace("fov = 70.0", "fov = 80.0");
    assert_eq!(put(&base, &base.replace("radius = 0.4", "radius = 0.5"), &theirs).text, theirs.replace("radius = 0.4", "radius = 0.5"));
}

#[test]
fn calls_into_a_placed_scene_go_with_it() {
    let base = with_node(BASE, "[node name=\"Enemy\" parent=\".\" instance=ExtResource(\"1_a\")]");
    let mine = base.clone() + "[connection signal=\"hit\" from=\"Enemy/Body\" to=\".\" method=\"_hit\"]\n\n[editable path=\"Enemy\"]\n";
    assert_eq!(put(&base, &mine, BASE).text, BASE);
}

#[test]
fn a_variable_of_a_script_can_have_the_name_of_a_field() {
    let base = BASE.replace("fov = 70.0", "index = 1");
    let changed = base.replace("index = 1", "index = 2");
    assert_eq!(put(&base, &base.replace("radius = 0.4", "radius = 0.5"), &changed).text, changed.replace("radius = 0.4", "radius = 0.5"));
    assert_eq!(put(&base, &changed, &base.replace("index = 1", "index = 3")).notes, ["Camera: kept your index"]);
}

#[test]
fn the_order_follows_who_changed_it() {
    let swapped = BASE.replace(MODEL, "").replace(CAMERA, &format!("{CAMERA}{MODEL}"));
    assert_eq!(nodes(&put(BASE, &BASE.replace("70.0", "80.0"), &swapped).text), [".", "Collision", "Camera", "Model"]);
    assert_eq!(nodes(&put(BASE, &swapped, &BASE.replace("70.0", "80.0")).text), [".", "Collision", "Camera", "Model"]);
}

#[test]
fn resources_merge_too() {
    let base = "[gd_resource type=\"Resource\" format=3]\n\n[resource]\nspeed = 1.0\nname = \"a\"\n";
    let merged = put(base, &base.replace("1.0", "2.0"), &base.replace("\"a\"", "\"b\""));
    assert_eq!(merged.text, base.replace("1.0", "2.0").replace("\"a\"", "\"b\""));
}

#[test]
fn a_damaged_version_is_not_merged() {
    assert!(merge(BASE, &BASE.replace("fov = 70.0", "<<<<<<< ours"), BASE).is_err());
    assert_eq!(put("", BASE, BASE).text, BASE, "both added the same file");
}
