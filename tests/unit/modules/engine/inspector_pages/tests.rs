use super::*;
fn prop(name: &str, changed: bool) -> PropItem {
    PropItem { n: name.into(), r: changed, ..Default::default() }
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
        rail.iter().map(|s| s.key.as_str()).collect::<Vec<_>>(),
        ["main", "Sprite2D", "Node2D", "CanvasItem", "script"],
        "a part with nothing in it has no stop"
    );
}

#[test]
fn group_rows_lose_the_prefix_godot_strips() {
    let names = ["playback_auto_capture", "playback_auto_capture_duration", "playback_default_blend_time"];
    assert_eq!(super::super::traits_card::group_prefix("Playback Options", &names), "playback_");
    assert_eq!(super::super::traits_card::group_prefix("Offset Transform", &["offset_transform_enabled"]), "offset_transform_");
    assert_eq!(super::super::traits_card::group_prefix("Gravity", &["gravity_space_override", "gravity"]), "gravity_");
}
