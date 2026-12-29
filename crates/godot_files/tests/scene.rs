//! Tests of reading the nodes of a scene, and of writing a new resource.

use kiln_godot_files::resource::Resource;
use kiln_godot_files::scene::{NodeScript, Scene};
use kiln_godot_files::text::Text;
use kiln_godot_files::value::Value;

#[test]
fn a_scene_gives_its_nodes_and_calls() {
    let text = "[gd_scene format=3]\n\n[ext_resource type=\"Script\" path=\"res://hero.gd\" id=\"1\"]\n[ext_resource type=\"PackedScene\" path=\"res://arm.tscn\" id=\"2\"]\n\n[node name=\"Hero\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\nnote = \"\n[node name=\\\"Fake\\\"]\n\"\n\n[node name=\"Arm\" parent=\".\" instance=ExtResource(\"2\")]\nunique_name_in_owner = true\n\n[node name=\"Hand\" type=\"Node\" parent=\"Arm\"]\nscript = null\n\n[connection signal=\"hit\" from=\"Arm\" to=\".\" method=\"_on_hit\"]\n";
    let scene = Scene::of(&Text::read(text).unwrap());
    let paths: Vec<&str> = scene.nodes.iter().map(|node| node.path.as_str()).collect();
    assert_eq!(paths, [".", "Arm", "Arm/Hand"]);
    assert_eq!((scene.nodes[0].class.as_str(), &scene.nodes[0].script), ("Node2D", &NodeScript::File("res://hero.gd".into())));
    assert_eq!((scene.nodes[1].scene.as_deref(), scene.nodes[1].is_unique), (Some("res://arm.tscn"), true));
    assert_eq!((&scene.nodes[1].script, &scene.nodes[2].script), (&NodeScript::NotSaid, &NodeScript::NoFile));
    assert_eq!((scene.connections[0].to.as_str(), scene.connections[0].method.as_str()), (".", "_on_hit"));
}

#[test]
fn a_new_resource_opens_again() {
    let mut resource = Resource::new("res://addons/kiln_scenes");
    let picture = resource.file("Texture2D", "res://a \"b\".png");
    assert_eq!((resource.file("Texture2D", "res://a \"b\".png"), resource.file("Texture2D", "").0.as_str()), (picture.clone(), "null"));
    let one = resource.part("step", "step.gd", &[("picture", picture), ("time", 1.0.into())]);
    let two = resource.part("step", "step.gd", &[("says", "hi\n\"you\"".into())]);
    assert_ne!(one, two);
    let steps = resource.list("step.gd", &[one, two]);
    let text = resource.finish("SceneList", "list.gd", &[("steps", steps), ("tint", Value::of("Color", &[1.0, 0.0, 0.5, 1.0]))]);
    let read = Text::read(&text).unwrap();
    assert!(
        text.starts_with("[gd_resource type=\"Resource\" script_class=\"SceneList\" load_steps=6 format=3]\n\n[ext_resource "),
        "{text}"
    );
    let names: Vec<&str> = read.sections.iter().map(|section| section.name.as_str()).collect();
    assert_eq!(names[1..], ["gd_resource", "ext_resource", "ext_resource", "ext_resource", "sub_resource", "sub_resource", "resource"]);
    assert_eq!(read.sections[6].get("says").unwrap().text().unwrap(), "hi\n\"you\"");
    assert_eq!(read.sections[7].get("steps").unwrap().0, "Array[ExtResource(\"e2\")]([SubResource(\"step\"), SubResource(\"step_2\")])");
    assert_eq!(read.sections[7].get("tint").unwrap().0, "Color(1.0, 0.0, 0.5, 1.0)");
}
