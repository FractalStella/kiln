use super::*;

fn t(c: &str, p: &str, i: bool) -> ClassRow {
    (c.to_string(), p.to_string(), i)
}

/// Every class of the engine under Node, as the host lists them, all of them makeable.
fn engine_tree() -> Vec<ClassRow> {
    let list = include_str!(concat!(env!("OUT_DIR"), "/godot_api/classes.txt"));
    let nodes = list.lines().filter_map(|line| line.split_once(':')).filter(|(class, _)| kinds::is_a(class, "Node"));
    nodes.map(|(class, parent)| t(class, if class == "Node" { "" } else { parent }, true)).collect()
}

fn picks(query: &str, scene3: bool) -> Vec<String> {
    search(query, &engine_tree(), &[], scene3).into_iter().map(|found| found.pick()).collect()
}

#[test]
fn every_node_type_is_found_by_its_godot_name() {
    let tree = engine_tree();
    assert!(tree.len() > 150, "{} classes", tree.len());
    for (class, _, _) in tree.iter().filter(|row| !not_for_games(&row.0)) {
        let first = search(class, &tree, &[], true).first().map(|found| found.class());
        assert_eq!(first, Some(class.as_str()));
    }
}

#[test]
fn a_class_comes_before_the_add_ons_built_on_it() {
    let customs = vec![CustomType { name: "Fox".into(), base: "CharacterBody2D".into(), script: "res://fox.gd".into() }];
    let tree = engine_tree();
    let found: Vec<String> = search("CharacterBody2D", &tree, &customs, true).iter().map(|found| found.pick()).collect();
    assert_eq!(found, ["Mover 2D", "res://fox.gd"]);
    assert_eq!(search("fox", &tree, &customs, true)[0].pick(), "res://fox.gd");
}

#[test]
fn a_kind_and_a_class_of_one_name_stay_apart() {
    let tree = engine_tree();
    let class = |pick: &str| Found::of(pick, &tree, &[]).map(|found| found.class());
    assert_eq!((class("Slider"), class("class:Slider")), (Some("HSlider"), Some("Slider")));
    for row in &tree {
        assert_eq!(class(&Found::Class(row).pick()), Some(row.0.as_str()));
    }
}

#[test]
fn search_puts_the_scenes_own_kind_first_and_reads_plain_words() {
    let (flat, deep) = (picks("camera", false), picks("camera", true));
    assert_eq!((flat[0].as_str(), deep[0].as_str()), ("Camera 2D", "Camera"));
    assert!(flat.contains(&"Camera".to_string()), "the other one is there too: {flat:?}");
    assert_eq!(picks("tile map layer", false)[0], "Tile layer");
    assert_eq!(picks("box", true).iter().find(|pick| *pick == "Cube").map(String::as_str), Some("Cube"), "by its line");
    assert!(picks("editorplugin", true).is_empty() && picks("no such thing", true).is_empty());
}

#[test]
fn a_pick_adds_what_it_shows() {
    let tree = vec![t("Node", "", true), t("CanvasItem", "Node", false), t("GraphEdit", "Control", true)];
    let customs = vec![CustomType { name: "Door".into(), base: "Node2D".into(), script: "res://addons/doors/door.gd".into() }];
    let act = |pick: &str| Found::of(pick, &tree, &customs).map(|found| found.act("Level"));
    let is = |act: Option<Act>, call: &str, args: Value| matches!(act, Some(Act::Call(c, a, _)) if c == call && a == args);
    assert!(is(act("Mesh"), "add_kind", json!(["Level", "MeshInstance3D", "Mesh", {}, ""])));
    assert!(is(act("Cube"), "add_kind", json!(["Level", "MeshInstance3D", "Cube", { "mesh": "new:BoxMesh" }, ""])));
    assert!(is(act("class:GraphEdit"), "add", json!(["Level", "GraphEdit", "GraphEdit"])));
    assert!(is(act("res://addons/doors/door.gd"), "add_custom", json!(["Level", "Node2D", "res://addons/doors/door.gd", "Door"])));
    assert!(act("Gone").is_none());
    assert!(!Found::of("class:CanvasItem", &tree, &customs).unwrap().can_be_made());
}

#[test]
fn the_common_kinds_exist_for_both_kinds_of_scene() {
    let found: Vec<&Kind> = COMMON.iter().map(|name| kinds::KINDS.iter().find(|kind| kind.name == *name).expect(name)).collect();
    for scene3 in [false, true] {
        assert!(found.iter().filter(|kind| kinds::fits(kind, scene3)).count() >= 7);
    }
}

#[test]
fn no_page_runs_text_into_other_text() {
    let tree = engine_tree();
    let recent = vec!["Cube".to_string(), "class:GraphEdit".to_string()];
    let mut pages = vec![Page::Often, Page::All];
    pages.extend(kinds::GROUPS.iter().map(|group| Page::Purpose(group.0)));
    for screen in [vec2(1024.0, 560.0), vec2(1600.0, 900.0)] {
        for page in &pages {
            let ctx = egui::Context::default();
            theme::apply(&ctx);
            let mut view = View { page: *page, open: None };
            let (mut query, mut picked) = (String::new(), String::new());
            for frame in 0..6 {
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, screen)), ..Default::default() };
                let out = theme::run_headless(&ctx, input, |ui| {
                    let mut picker = Picker {
                        parent: "Level/Props",
                        query: &mut query,
                        picked: &mut picked,
                        view: &mut view,
                        tree: &tree,
                        recent: &recent,
                        customs: &[],
                        scene3: true,
                    };
                    assert!(picker.show(ui.ctx()).waiting());
                });
                let bad = theme::text_overlaps(&out);
                assert!(frame < 5 || bad.is_empty(), "{page:?} at {screen:?}: {bad:?}");
            }
        }
    }
}

#[test]
fn abstract_classes_under_node_start_open_so_node2d_and_control_show() {
    let tree = vec![
        t("Node", "", true),
        t("CanvasItem", "Node", false),
        t("Node2D", "CanvasItem", true),
        t("Control", "CanvasItem", true),
        t("Node3D", "Node", true),
        t("Viewport", "Node", false),
        t("SubViewport", "Viewport", true),
        t("Container", "Control", false),
    ];
    let open = first_open(&tree);
    assert!(open.contains("Node"));
    assert!(open.contains("CanvasItem"));
    assert!(open.contains("Viewport"));
    assert!(!open.contains("Node3D"));
    assert!(!open.contains("Container"), "only the first level opens");
}

#[test]
fn an_empty_tree_still_opens_node() {
    assert_eq!(first_open(&[]), ["Node".to_string()].into_iter().collect());
}
