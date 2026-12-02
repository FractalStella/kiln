use super::*;
fn prop(name: &str, changed: bool) -> PropItem {
    PropItem { n: name.into(), r: changed, ..Default::default() }
}

#[test]
fn rail_names_are_short_and_say_what_the_part_does() {
    assert_eq!(short_name("Node2D"), "Move");
    assert_eq!(short_name("CanvasItem"), "Draw");
    assert_eq!(short_name("Sprite2D"), "Sprite");
    assert_eq!(short_name("CharacterBody2D"), "Walker");
    assert_eq!(short_name("CollisionObject3D"), "Collide");
    assert_eq!(short_name("AudioStreamPlayer"), "Sound");
    assert_eq!(short_name("ParallaxBackground"), "Parallax");
    assert_eq!(short_name("NavigationAgent2D"), "Navigat…");
}
#[test]
fn main_shows_changes_first_then_pins_then_everyday_without_repeats() {
    let props = [prop("position", true), prop("rotation", false), prop("z_index", false), prop("light_mask", false), prop("hframes", true)];
    let sections: Vec<Section> = vec![
        ("Sprite".into(), "Sprite2D".into(), vec![(String::new(), vec![&props[4]])]),
        ("Node".into(), "Node2D".into(), vec![(String::new(), vec![&props[0], &props[1]])]),
        ("Canvas".into(), "CanvasItem".into(), vec![(String::new(), vec![&props[2], &props[3]])]),
        ("Empty".into(), "Node".into(), vec![]),
    ];
    let (changed, pinned, everyday) = main_rows(&sections, &["light_mask".to_string(), "position".to_string(), "not_here".to_string()]);
    let names = |v: &[&PropItem]| v.iter().map(|p| p.n.clone()).collect::<Vec<_>>();
    assert_eq!(names(&changed), ["hframes", "position"]);
    assert_eq!(names(&pinned), ["light_mask"]);
    assert_eq!(names(&everyday), ["rotation", "z_index"]);
    let rail = stops(&sections);
    assert_eq!(
        rail.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
        ["General", "Sprite", "Move", "Draw", "Script"],
        "a part with nothing in it has no stop"
    );
    assert_eq!(rail.iter().map(|s| s.changed).collect::<Vec<_>>(), [2, 1, 1, 0, 0]);
}

#[test]
fn group_rows_lose_the_prefix_godot_strips() {
    let names = ["playback_auto_capture", "playback_auto_capture_duration", "playback_default_blend_time"];
    assert_eq!(super::super::traits_card::group_prefix("Playback Options", &names), "playback_");
    assert_eq!(super::super::traits_card::group_prefix("Offset Transform", &["offset_transform_enabled"]), "offset_transform_");
    assert_eq!(super::super::traits_card::group_prefix("Gravity", &["gravity_space_override", "gravity"]), "gravity_");
}

#[test]
fn class_tabs_skip_leading_acronyms() {
    assert_eq!(short_name("GPUParticles2D"), "Sparks");
    assert_eq!(short_name("XRCamera3D"), "Camera");
    assert_eq!(short_name("HTTPRequest"), "Request");
    assert_eq!(short_name("PointLight2D"), "Point");
    assert_eq!(short_name("CSG"), "CSG");
    assert_eq!(short_name("Timer"), "Timer");
}
