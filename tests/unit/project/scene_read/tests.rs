use super::*;

const LEVEL: &str = r#"[gd_scene format=3]

[ext_resource type="Script" uid="uid://b1" path="res://door.gd" id="1_a"]
[ext_resource type="PackedScene" path="res://gun.tscn" id="2"]

[node name="Level" type="Node2D"]

[node name="Door" type="Area2D" parent="."]
unique_name_in_owner = true
script = ExtResource("1_a")

[node name="Gun" parent="Door" instance=ExtResource("2")]

[connection signal="body_entered" from="Door" to="." method="_on_door_entered"]
"#;

#[test]
fn nodes_carry_their_path_script_and_marks() {
    let scene = read(LEVEL);
    let paths: Vec<String> = scene.nodes.iter().map(SceneNode::written_path).collect();
    assert_eq!(paths, [".", "Door", "Door/Gun"]);
    let door = &scene.nodes[1];
    assert_eq!((door.class.as_str(), door.script.as_deref(), door.unique, door.instanced), ("Area2D", Some("res://door.gd"), true, false));
    assert!(scene.nodes[2].instanced && scene.nodes[2].class.is_empty());
    assert_eq!(scene.connections[0].method, "_on_door_entered");
}

#[test]
fn a_text_over_several_lines_is_never_read_as_lines_of_the_scene() {
    let sign = "text = \"Say \\\"hi\\\"\n[node name=\"Fake\" type=\"Node\" parent=\".\"]\n[connection signal=\"a\" from=\".\" to=\".\" method=\"b\"]\nend\"\n";
    let text = format!("[node name=\"Root\" type=\"Label\"]\n{sign}\n[node name=\"Real\" type=\"Node\" parent=\".\"]\n");
    let scene = read(&text);
    assert_eq!(scene.nodes.iter().map(SceneNode::written_path).collect::<Vec<_>>(), [".", "Real"]);
    assert!(scene.connections.is_empty());
}
