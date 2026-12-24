use super::*;

fn head(class: &str) -> PropItem {
    PropItem { cat: class.into(), ..Default::default() }
}
fn group(name: &str, prefix: &str) -> PropItem {
    PropItem { group: name.into(), hs: prefix.into(), ..Default::default() }
}
fn prop(name: &str) -> PropItem {
    PropItem { n: name.into(), t: 3, ..Default::default() }
}
fn changed(name: &str) -> PropItem {
    PropItem { r: true, ..prop(name) }
}
/// Every row as "Section/Group: Label".
fn lines(props: &[PropItem], class: &str, shown: &Shown) -> Vec<String> {
    let mut out = vec![];
    for section in sections(props, class, shown) {
        for group in &section.groups {
            out.extend(group.rows.iter().map(|row| format!("{}/{}: {}", section.title, group.name, row.label)));
        }
    }
    out
}

/// Heads and rows as the engine lists them, for a light, a camera and a button.
fn kinds_of_nodes() -> [(&'static str, Vec<PropItem>); 3] {
    let node3d = [head("Node3D"), group("Transform", ""), prop("position"), prop("rotation"), prop("scale"), prop("top_level")];
    let node = [head("Node"), group("Process", "process_"), prop("process_mode"), prop("script")];
    let light = [
        vec![head("OmniLight3D"), group("Omni", "omni_"), prop("omni_range"), prop("omni_attenuation")],
        vec![head("Light3D"), group("Light", "light_"), prop("light_color"), prop("light_energy"), prop("light_bake_mode")],
        vec![group("Shadow", "shadow_"), prop("shadow_enabled"), prop("shadow_bias"), head("VisualInstance3D"), prop("layers")],
    ];
    let camera = vec![head("Camera3D"), prop("projection"), prop("current"), prop("fov"), prop("near"), prop("far")];
    let button = [
        vec![head("Button"), prop("text"), prop("flat"), head("BaseButton"), prop("disabled"), head("Control")],
        vec![group("Layout", ""), prop("custom_minimum_size"), group("Transform", ""), prop("size"), prop("position"), prop("scale")],
        vec![group("Focus", "focus_"), prop("focus_mode"), prop("theme_override_colors/font_color")],
        vec![head("CanvasItem"), group("Visibility", ""), prop("visible"), prop("modulate"), prop("light_mask")],
    ];
    [
        ("OmniLight3D", [light.concat(), node3d.to_vec(), node.to_vec()].concat()),
        ("Camera3D", [camera, node3d.to_vec(), node.to_vec()].concat()),
        ("Button", [button.concat(), node.to_vec()].concat()),
    ]
}

#[test]
fn a_light_a_camera_and_a_button_show_every_property_once() {
    for (class, mut props) in kinds_of_nodes() {
        // Changed and everyday rows used to be shown a second time.
        props.iter_mut().for_each(|p| p.r = !p.n.is_empty());
        let shown = sections(&props, class, &Shown::default());
        let mut names: Vec<&str> = shown.iter().flat_map(|s| &s.groups).flat_map(|g| &g.rows).map(|row| row.item.n.as_str()).collect();
        let mut wanted: Vec<&str> = props.iter().map(|p| p.n.as_str()).filter(|n| !n.is_empty() && *n != "script").collect();
        names.sort();
        wanted.sort();
        assert_eq!(names, wanted, "{class}");
        let mut titles: Vec<&str> = shown.iter().map(|s| s.title.as_str()).collect();
        titles.sort();
        titles.dedup();
        assert_eq!(titles.len(), shown.len(), "{class}: each section stands once");
    }
}

#[test]
fn everyday_rows_come_first_and_rare_ones_are_grouped() {
    let [(class, light), _, (button_class, button)] = kinds_of_nodes();
    assert_eq!(
        lines(&light, class, &Shown::default()),
        [
            "Transform/: Position",
            "Transform/: Rotation",
            "Transform/: Scale",
            "Lamp/: Colour",
            "Lamp/: Brightness",
            "Lamp/: Range",
            "Lamp/: Cast shadows",
            "Lamp/Omni: Attenuation",
            "Lamp/Shadow: Bias",
            "Lamp/More: Layers",
            "Light baking/: Bake mode",
            "Advanced/: Top level",
            "Advanced/Running: Mode",
        ]
    );
    let button = lines(&button, button_class, &Shown::default());
    assert_eq!(button[0], "Layout/: Position");
    assert!(button.contains(&"Look/Theme colours: Font color".to_string()), "{button:?}");
    assert!(button.contains(&"Interaction/Focus: Mode".to_string()), "{button:?}");
    assert!(button.contains(&"Look/Visibility: Light mask".to_string()), "{button:?}");
}

#[test]
fn a_script_has_one_section_with_its_own_groups() {
    let props = [
        head("door.gd"),
        prop("speed"),
        group("Sound", ""),
        prop("open_sound"),
        head("base_door.gd"),
        prop("locked"),
        head("Node"),
        prop("metadata/owner"),
    ];
    assert_eq!(
        lines(&props, "Node", &Shown::default()),
        ["Script/: Speed", "Script/Sound: Open sound", "Script/base_door.gd: Locked", "Advanced/Extra data: Owner"]
    );
}

#[test]
fn the_nodes_own_script_comes_before_the_one_it_builds_on() {
    let script = |name: &str, path: &str| PropItem { hs: path.into(), ..head(name) };
    let props = [
        script("Door", "res://door.gd"),
        prop("speed"),
        script("SafeDoor", "res://safe_door.gd"),
        prop("code"),
        head("Node"),
        PropItem { rp: "res://safe_door.gd".into(), ..prop("script") },
    ];
    assert_eq!(lines(&props, "Node", &Shown::default()), ["Script/: Code", "Script/Door: Speed"]);
}

#[test]
fn a_pin_moves_a_row_to_the_top_and_what_others_show_is_left_out() {
    let props = [head("CanvasItem"), prop("visible"), prop("modulate"), changed("light_mask")];
    let pins = ["light_mask".to_string(), "not_here".to_string()];
    let shown = Shown { pins: &pins, elsewhere: &["visible"], ..Default::default() };
    assert_eq!(lines(&props, "Control", &shown), ["Pinned/: Light mask", "Look/: Tint"]);
}

#[test]
fn a_search_finds_both_names_and_what_others_show() {
    let props = [head("Light3D"), prop("light_energy"), prop("light_color"), changed("shadow_enabled"), prop("visible")];
    let find = |find: &str| lines(&props, "OmniLight3D", &Shown { find, elsewhere: &["visible"], ..Default::default() });
    assert_eq!(find("bright"), ["Lamp/: Brightness"]);
    assert_eq!(find("light_en"), ["Lamp/: Brightness"]);
    assert_eq!(find("visible"), ["Lamp/: Visible"]);
    assert!(find("nothing").is_empty());
    assert_eq!(lines(&props, "OmniLight3D", &Shown { changed_only: true, ..Default::default() }), ["Lamp/: Cast shadows"]);
}

#[test]
fn names_read_as_words_without_the_prefix_of_their_group() {
    assert_eq!(shown_name("offset_transform_", "offset_transform_enabled"), "Enabled");
    assert_eq!(shown_name("", "flip_h"), "Flip H");
    assert_eq!(shown_name("gravity_", "gravity_"), "Gravity", "never an empty name");
    assert_eq!(shown_name("", "surface_material_override/0"), "Surface 0");
    assert_eq!(plain_group("Thread Group"), "Threads");
    assert_eq!(plain_group("Container Sizing"), "Container sizing");
}
