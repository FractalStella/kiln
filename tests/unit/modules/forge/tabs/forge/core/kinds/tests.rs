use super::*;

#[test]
fn every_kind_uses_a_real_class_and_real_presets() {
    for known in KINDS {
        assert!(class_exists(known.class), "{} uses {}", known.name, known.class);
        for (_, value) in known.preset {
            if let Some(resource) = value.strip_prefix("new:") {
                assert!(class_exists(resource), "{} makes {}", known.name, resource);
            }
        }
    }
}

#[test]
fn ancestry_answers_is_a() {
    assert!(is_a("OmniLight3D", "Light3D"));
    assert!(is_a("RigidBody2D", "CollisionObject2D"));
    assert!(!is_a("Label", "Light3D"));
    assert!(is_a("Node3D", "Node3D"));
}

#[test]
fn kind_names_are_unique() {
    for (index, known) in KINDS.iter().enumerate() {
        assert!(KINDS.iter().skip(index + 1).all(|other| other.name != known.name), "{}", known.name);
    }
}

#[test]
fn families_follow_the_class_tree() {
    assert_eq!(family("MeshInstance3D"), Family::ThreeD);
    assert_eq!(family("CharacterBody2D"), Family::TwoD);
    assert_eq!(family("HBoxContainer"), Family::Screen);
    assert_eq!(family("Timer"), Family::Other);
    assert_eq!(family("NoSuchThing"), Family::Other);
}

#[test]
fn labels_hide_class_names() {
    assert_eq!(label("MeshInstance3D"), "Mesh");
    assert_eq!(label("CharacterBody3D"), "Mover");
    assert_eq!(label("NavigationRegion3D"), "Navigation Region");
    assert_eq!(pretty("VisibleOnScreenNotifier2D"), "Visible On Screen Notifier");
    assert_eq!(pretty("HTTPRequest"), "HTTP Request");
    assert_eq!(pretty("GPUParticles3D"), "GPU Particles");
}

#[test]
fn node_names_are_plain_words() {
    assert_eq!(node_name(kind_of("AnimatedSprite2D").unwrap()), "AnimatedSprite");
    assert_eq!(node_name(kind_of("WorldEnvironment").unwrap()), "SkyAndFog");
}

#[test]
fn presets_become_json() {
    let cube: &Kind = KINDS.iter().find(|candidate| candidate.name == "Cube").unwrap();
    assert_eq!(preset_json(cube)["mesh"], "new:BoxMesh");
}

#[test]
fn the_catalog_covers_each_group() {
    for (group, _, _, _) in GROUPS {
        assert!(KINDS.iter().any(|candidate| candidate.group == group));
    }
    assert!(KINDS.len() >= 50);
}

#[test]
fn a_purpose_lists_what_fits_the_scene_first() {
    let names = |scene3: bool| of_group(Group::Light, scene3).iter().map(|kind| kind.name).collect::<Vec<_>>();
    assert_eq!(names(false)[..3], ["Sky and fog", "Light 2D", "Camera 2D"]);
    assert_eq!(names(true)[..2], ["Sun", "Lamp"]);
    assert_eq!(names(true).len(), names(false).len(), "the others are still there");
}

#[test]
fn ancestry_runs_from_node_to_the_class() {
    assert_eq!(ancestry("Sprite2D"), ["Node", "CanvasItem", "Node2D", "Sprite2D"]);
    assert_eq!(ancestry("Node"), ["Node"]);
    assert!(ancestry("BoxMesh").is_empty() && ancestry("NoSuchThing").is_empty());
}

#[test]
fn a_node_without_a_kind_takes_the_colour_of_what_it_comes_from() {
    use crate::theme::Thing;
    for (class, thing) in [
        ("GPUParticles3D", Thing::Effect),
        ("RayCast3D", Thing::Zone),
        ("HingeJoint3D", Thing::Zone),
        ("NavigationRegion3D", Thing::Zone),
        ("CSGBox3D", Thing::Model),
        ("Sprite3D", Thing::Picture),
        ("AnimationTree", Thing::Film),
        ("HTTPRequest", Thing::Scene),
    ] {
        assert!(thing_of(class) == thing, "{class}");
    }
    assert_eq!((glyph_of("Node3D"), glyph_of("SpringArm3D")), (Glyph::Empty, Glyph::Generic3D));
    assert!(MORE_GLYPHS.iter().all(|(class, _)| class_exists(class) && kind_of(class).is_none()));
}
