use super::super::scene_ops::NodeEdit;
use super::*;
use std::collections::BTreeSet;

/// Every kind with tools of its own, as the plan's map lists them.
const KINDS: [&str; 41] = [
    "MeshInstance3D",
    "Button",
    "AspectRatioContainer",
    "Sprite2D",
    "AnimatedSprite2D",
    "AnimatedSprite3D",
    "CollisionShape3D",
    "CollisionShape2D",
    "Polygon2D",
    "CollisionPolygon2D",
    "Line2D",
    "LightOccluder2D",
    "StaticBody3D",
    "CharacterBody2D",
    "Path3D",
    "Path2D",
    "Skeleton3D",
    "Skeleton2D",
    "TileMapLayer",
    "GridMap",
    "GPUParticles3D",
    "GPUParticles2D",
    "CPUParticles3D",
    "CPUParticles2D",
    "Camera3D",
    "Camera2D",
    "DirectionalLight3D",
    "OmniLight3D",
    "PointLight2D",
    "NavigationRegion3D",
    "NavigationRegion2D",
    "NavigationObstacle3D",
    "NavigationObstacle2D",
    "MultiMeshInstance3D",
    "LightmapGI",
    "VoxelGI",
    "OccluderInstance3D",
    "CSGBox3D",
    "AudioStreamPlayer3D",
    "AnimationPlayer",
    "AnimationTree",
];

fn engine(nodes: &[(&str, &str)]) -> Engine {
    let mut engine = make();
    let parts: Vec<Value> = nodes.iter().map(|(name, class)| json!({"n": name, "c": class, "p": name, "k": []})).collect();
    let tree = json!({"n": "Main", "c": "Node", "p": ".", "k": parts});
    engine.scene = Some(Scene { path: "res://main.tscn".into(), tree, dirty: false, can_undo: false, can_redo: false, is3d: true });
    engine.sel = nodes.first().map_or(String::new(), |node| node.0.to_string());
    engine
}

#[test]
fn every_kind_of_the_map_has_tools_with_an_icon_each() {
    let ctx = egui::Context::default();
    for class in KINDS {
        let tools = Tool::of(class);
        assert!(!tools.is_empty(), "{class} has no tools");
        let icons: BTreeSet<&str> = tools.iter().map(|tool| tool.face(class).icon).collect();
        assert_eq!(icons.len(), tools.len(), "{class}: two tools show the same icon");
        for icon in icons {
            let mut drawn = false;
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                drawn = theme::has_glyph(ui.painter(), icon);
            });
            out.textures_delta.clear();
            assert!(drawn, "{class}: nothing draws {icon}");
        }
    }
}

#[test]
fn a_node_without_tools_shows_none() {
    assert!(Tool::of("Node").is_empty());
    assert!(engine(&[]).pick_list().is_empty());
}

#[test]
fn several_nodes_show_the_tools_they_share() {
    let mut engine = engine(&[("Box", "MeshInstance3D"), ("Ball", "MeshInstance3D"), ("Eye", "Camera3D")]);
    engine.xf.multi = vec!["Box".into(), "Ball".into()];
    assert_eq!(engine.pick_list(), Tool::of("MeshInstance3D"));
    assert!(engine.why_not(Tool::Uv).is_some(), "the UV of two meshes cannot show");
    assert!(engine.why_not(Tool::Outline).is_none());
    engine.xf.multi = vec!["Box".into(), "Eye".into()];
    assert!(engine.pick_list().is_empty());
}

#[test]
fn a_call_for_several_nodes_is_one_step() {
    let mut engine = engine(&[("Box", "MeshInstance3D"), ("Ball", "MeshInstance3D")]);
    let mut acts = vec![];
    engine.for_picked("mesh_outline", json!([0.05]), &mut acts);
    engine.xf.multi = vec!["Box".into(), "Ball".into()];
    engine.for_picked("mesh_outline", json!([0.05]), &mut acts);
    let calls: Vec<(&str, Value)> = acts
        .into_iter()
        .filter_map(|act| match act {
            Act::Call(method, args, _) => Some((method, args)),
            _ => None,
        })
        .collect();
    assert_eq!(calls, [("mesh_outline", json!(["Box", 0.05])), ("each", json!(["mesh_outline", ["Box", "Ball"], [0.05]]))]);
}

#[test]
fn a_tool_for_points_ends_with_the_selection() {
    let mut engine = engine(&[("Road", "Path3D"), ("Fence", "Path3D")]);
    engine.pick_sync();
    engine.xf.x.poly.tool = PointTool::Remove;
    engine.pick_sync();
    assert_eq!(engine.xf.x.poly.tool, PointTool::Remove);
    engine.sel = "Fence".into();
    engine.pick_sync();
    assert_eq!(engine.xf.x.poly.tool, PointTool::Move);
}

#[test]
fn picking_a_tool_of_the_scene_puts_the_grid_tool_away() {
    let mut engine = engine(&[("Grid", "GridMap")]);
    gm_paint::hold(Some(TileTool::Fill));
    assert!(engine.holds_pick_tool());
    engine.drop_pick_tool();
    assert!(!engine.holds_pick_tool() && gm_paint::painting().is_none());
}

#[test]
fn a_tile_tool_picked_again_stays_in_the_hand() {
    let mut engine = engine(&[("Floor", "TileMapLayer")]);
    for _ in 0..2 {
        engine.use_tool(Tool::Tile(TileTool::Box), &mut vec![]);
        assert!(engine.is_on(Tool::Tile(TileTool::Box)));
    }
    engine.drop_pick_tool();
    assert!(!engine.holds_pick_tool());
}

#[test]
fn thousands_of_picked_nodes_share_their_tools() {
    let names: Vec<String> = (0..5000).map(|i| format!("Coin{i}")).collect();
    let mut nodes: Vec<(&str, &str)> = names.iter().map(|name| (name.as_str(), "Sprite2D")).collect();
    nodes.push(("Label", "Label"));
    let mut engine = engine(&nodes);
    let one = engine.pick_list();
    engine.xf.multi = names.clone();
    let all = engine.pick_list();
    assert!(one.iter().all(|tool| all.contains(tool)));
    engine.xf.multi.push("Label".into());
    assert!(engine.pick_list().iter().all(|tool| Tool::of("Label").contains(tool)));
    engine.xf.multi.push("Gone".into());
    assert!(engine.pick_list().is_empty(), "a node that is not in the scene has no tools");
}

#[test]
fn the_scenes_root_is_never_in_a_container() {
    let mut engine = engine(&[("Name", "Label")]);
    engine.scene.as_mut().unwrap().tree["c"] = "VBoxContainer".into();
    assert!(engine.why_not(Tool::Anchors).is_some() && engine.why_not(Tool::SizeIn).is_none());
    engine.sel = ".".into();
    assert!(engine.why_not(Tool::Anchors).is_none() && engine.why_not(Tool::SizeIn).is_some());
}

#[test]
fn an_edit_of_several_nodes_is_one_call() {
    let mut engine = engine(&[("Box", "Node2D"), ("Boxes", "Node2D"), ("Coin", "Node2D")]);
    let calls = |engine: &Engine, edit: NodeEdit| {
        let mut acts = vec![];
        engine.node_edit(edit, &mut acts);
        let call = |act: Act| if let Act::Call(method, args, _) = act { (method, args) } else { panic!("not a call") };
        acts.into_iter().map(call).collect::<Vec<_>>()
    };
    engine.xf.multi = ["Box/Lid", "Box", "Boxes"].map(String::from).to_vec();
    assert_eq!(calls(&engine, NodeEdit::Delete), [("each", json!(["delete", ["Box", "Boxes"], []]))], "a lid goes with its box");
    engine.xf.multi.clear();
    engine.sel = "Coin".into();
    assert_eq!(calls(&engine, NodeEdit::Duplicate), [("dup", json!(["Coin"]))]);
}

#[test]
fn deleted_nodes_are_picked_no_more() {
    let mut engine = engine(&[("Box", "Node2D"), ("Boxes", "Node2D"), ("Coin", "Node2D")]);
    engine.xf.multi = ["Box/Lid", "Boxes", "Coin"].map(String::from).to_vec();
    engine.sel = "Box/Lid".into();
    engine.handle(Rk::Mut, json!({"ok": true, "live": [["delete", ["Box"]]]}));
    assert_eq!((engine.sel.as_str(), engine.xf.multi.len()), ("Boxes", 2));
    engine.handle(Rk::Mut, json!({"ok": true, "live": [["delete", ["Boxes"]], ["delete", ["Coin"]]]}));
    assert_eq!((engine.sel.as_str(), engine.xf.multi.len()), (".", 0));
}

#[test]
fn copies_of_several_nodes_are_picked() {
    let mut engine = engine(&[("Box", "Node2D"), ("Coin", "Node2D"), ("Box2", "Node2D"), ("Coin2", "Node2D")]);
    engine.xf.multi = ["Box", "Coin"].map(String::from).to_vec();
    engine.handle(Rk::Mut, json!({"ok": true, "picked": ["Box2", "Coin2"]}));
    assert_eq!((engine.sel.as_str(), engine.xf.multi.clone()), ("Box2", vec!["Box2".to_string(), "Coin2".into()]));
}
