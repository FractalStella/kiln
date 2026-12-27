use super::*;
use eframe::egui::{Pos2, pos2};

fn scene() -> Scene {
    let tree = json!({"p": ".", "n": "Hangar", "c": "Node3D", "v": true, "k": [
        {"p": "Sun", "n": "Sun", "c": "DirectionalLight3D", "v": true, "w": ["No shadow"]},
        {"p": "Crates", "n": "Crates", "c": "Node3D", "v": true, "l": true, "k": [
            {"p": "Crates/A", "n": "A", "c": "MeshInstance3D", "v": false},
            {"p": "Crates/B", "n": "B", "c": "Node3D", "v": true, "k": [{"p": "Crates/B/C", "n": "C", "c": "Timer"}]}]},
        {"p": "AGeneratorWithAVeryLongNameThatNeedsAllTheRoom", "n": "AGeneratorWithAVeryLongNameThatNeedsAllTheRoom",
            "c": "RigidBody3D", "v": true, "s": true, "i": true, "g": true, "sg": "pressed", "gr": "doors", "w": ["No shape"]}]});
    Scene { path: "res://hangar.tscn".into(), tree, dirty: false, can_undo: false, can_redo: false, is3d: true }
}

struct Panel {
    ctx: egui::Context,
    engine: Engine,
    width: f32,
    frame: usize,
}

impl Panel {
    fn new(width: f32) -> Panel {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut engine = make();
        engine.scene = Some(scene());
        engine.expanded.insert(".".into());
        let mut panel = Panel { ctx, engine, width, frame: 0 };
        for _ in 0..3 {
            panel.draw(vec![]);
        }
        panel
    }

    fn draw(&mut self, events: Vec<egui::Event>) -> (Vec<Act>, egui::FullOutput) {
        self.frame += 1;
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(self.width, 500.0));
        // Quick enough between press and release for a click, too slow from one to the next for a double click.
        let time = Some(self.frame as f64 * 0.4);
        let mut acts = vec![];
        let input = egui::RawInput { screen_rect: Some(screen), time, events, ..Default::default() };
        let out = theme::run_headless(&self.ctx, input, |ui| self.engine.parts_body(ui, &mut acts));
        (acts, out)
    }

    /// Where the row of `path` is: its middle.
    fn row(&self, path: &str) -> Rect {
        self.ctx.read_response(row_id(path)).expect(path).rect
    }

    fn click(&mut self, at: Pos2) -> Vec<Act> {
        let button =
            |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        self.draw(vec![egui::Event::PointerMoved(at)]);
        let mut acts = self.draw(vec![button(true)]).0;
        acts.extend(self.draw(vec![button(false)]).0);
        acts
    }
}

fn calls(acts: &[Act]) -> Vec<(&str, &Value)> {
    acts.iter().filter_map(|act| if let Act::Call(name, args, _) = act { Some((*name, args)) } else { None }).collect()
}

#[test]
fn a_group_says_how_many_nodes_it_holds_and_a_node_what_it_is() {
    let tree = scene().tree;
    let kids = tree["k"].as_array().unwrap();
    assert_eq!(type_text(&tree), "3D scene");
    assert_eq!(kids.iter().map(type_text).collect::<Vec<_>>(), ["Sun", "3 nodes", "Physical"]);
    assert_eq!((glyph(&tree), glyph(&kids[1])), (Glyph::Scene, Glyph::Folder));
    let scripted = json!({"p": "X", "c": "Node3D", "s": true, "k": [{"p": "X/Y", "c": "Timer"}]});
    assert_eq!(type_text(&scripted), "Empty", "a node with a script does more than hold others");
}

#[test]
fn a_node_is_found_by_its_name_its_plain_type_and_its_godot_name() {
    let tree = scene().tree;
    for q in ["crates", "mesh", "timer", "directionallight3d", "physical"] {
        assert!(subtree_matches(&tree, q), "{q}");
    }
    assert!(!subtree_matches(&tree, "camera"));
}

#[test]
fn a_row_selects_its_arrow_opens_and_its_eye_and_lock_switch() {
    let mut panel = Panel::new(size::DOCK_SIDE.default);
    let row = panel.row("Crates");
    let acts = panel.click(row.center());
    assert!(matches!(acts.as_slice(), [Act::Select(path)] if path == "Crates"));
    let arrow = pos2(row.left() + 2.0 * size::GAP_S + crate::ui::tree_list::INDENT + size::ICON / 2.0, row.center().y);
    let acts = panel.click(arrow);
    assert!(matches!(acts.as_slice(), [Act::Toggle(path)] if path == "Crates"));
    let eye = pos2(row.right() - size::GAP_S - EYE.x / 2.0, row.center().y);
    let acts = panel.click(eye);
    assert_eq!(calls(&acts), [("set", &json!(["Crates", [], "visible", "false"]))]);
    let lock = pos2(eye.x - EYE.x / 2.0 - size::GAP_S - TYPE_W - size::GAP_S - 10.0, row.center().y);
    let acts = panel.click(lock);
    assert_eq!(calls(&acts), [("lock", &json!(["Crates", false]))]);
}

#[test]
fn the_type_column_needs_room_and_nothing_overlaps() {
    for (width, types) in [(size::DOCK_MEDIUM.min, false), (size::DOCK_MEDIUM.default, false), (size::DOCK_SIDE.default, true)] {
        let mut panel = Panel::new(width);
        panel.engine.expanded.extend(["Crates".to_string(), "Crates/B".to_string()]);
        panel.engine.sel = "Sun".into();
        panel.draw(vec![]);
        let (_, out) = panel.draw(vec![]);
        let bad = theme::text_overlaps(&out);
        assert!(bad.is_empty(), "{width}: {bad:?}");
        let shown = |text: &str| out.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == text));
        assert_eq!(shown("Type"), types, "{width}");
        assert_eq!(shown("3 nodes"), types, "{width}");
        assert!(shown("Crates") && shown("Sun"), "{width}");
    }
}

#[test]
fn shift_picks_everything_between_two_nodes_and_ctrl_one_at_a_time() {
    let mut engine = make();
    engine.scene = Some(scene());
    engine.expanded.extend([".".to_string(), "Crates".to_string()]);
    let mut click = |path: &str, range: bool| {
        engine.run(Act::Multi { path: path.into(), range });
        (engine.xf.multi.clone(), engine.sel.clone())
    };
    let all = |paths: &[&str]| paths.iter().map(|p| p.to_string()).collect::<Vec<_>>();
    click("Sun", false);
    assert_eq!(click("Crates/B", true), (all(&["Crates", "Crates/A", "Crates/B", "Sun"]), "Crates/B".into()));
    // A second Shift-click starts from the same node.
    assert_eq!(click("Crates", true), (all(&["Crates", "Sun"]), "Crates".into()));
    assert_eq!(click("Crates/A", false), (all(&["Crates", "Crates/A", "Sun"]), "Crates/A".into()));
    // Taken out again: another one of the picked nodes is the main one.
    assert_eq!(click("Crates/A", false), (all(&["Crates", "Sun"]), "Crates".into()));
}

#[test]
fn a_script_dropped_on_a_node_becomes_its_script() {
    let mut panel = Panel::new(400.0);
    let at = panel.row("Sun").center();
    let mut drop = |file: &str| {
        egui::DragAndDrop::set_payload(&panel.ctx, file.to_string());
        let button =
            |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        panel.draw(vec![egui::Event::PointerMoved(at), button(true)]);
        panel.draw(vec![]);
        panel.draw(vec![button(false)]).0
    };
    let acts = drop("res://scripts/sun.ember");
    assert_eq!(calls(&acts), [("set", &json!(["Sun", [], "script", "res://scripts/sun.ember"]))]);
    let acts = drop("res://art/sun.png");
    assert_eq!(calls(&acts), [("add_image", &json!(["Sun", "res://art/sun.png"]))]);
    let acts = drop("res://props/crate.obj");
    assert_eq!(calls(&acts), [("instance", &json!(["Sun", "res://props/crate.obj"]))], "the same files as in the view");
    assert!(calls(&drop("res://notes.md")).is_empty(), "no node takes a text file");
}
