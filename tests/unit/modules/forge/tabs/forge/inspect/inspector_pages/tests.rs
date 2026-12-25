use super::*;
#[test]
fn a_number_field_selects_its_value_then_takes_a_click_between_digits() {
    use egui_kittest::Harness;
    struct State {
        value: f64,
        rect: egui::Rect,
        one: f32,
    }
    let id = egui::Id::unique("spin_select_test");
    let mut h = Harness::builder().with_size(egui::vec2(300.0, 80.0)).with_accessibility_check(false).build_ui_state(
        move |ui, s: &mut State| {
            s.one = ui.painter().layout_no_wrap("1".into(), egui::FontId::proportional(crate::theme::text::BODY), theme::TEXT).size().x;
            s.rect = super::super::panels::spin(ui, id, &mut s.value, None, 1.0, 0, "", None, 160.0).rect;
        },
        State { value: 130.0, rect: egui::Rect::NOTHING, one: 0.0 },
    );
    h.run();
    let click = |h: &mut Harness<State>, at: egui::Pos2| {
        h.drag_at(at);
        h.run();
        h.drop_at(at);
        h.run();
    };
    let middle = h.state().rect.center();
    click(&mut h, middle);
    h.event(egui::Event::Text("7".into()));
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(h.state().value, 7.0, "the first click selects the whole value, so typing replaces it (QA-0111)");
    h.state_mut().value = 130.0;
    h.run();
    click(&mut h, middle);
    let between = egui::pos2(h.state().rect.left() + 8.0 + h.state().one + 1.0, middle.y);
    click(&mut h, between);
    h.event(egui::Event::Text("5".into()));
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(h.state().value, 1530.0, "a second click places the cursor between the digits (QA-0130)");
}

#[test]
fn rows_held_during_an_edit_keep_their_place_and_mark_but_show_new_values() {
    let row = |name: &str, value: &str, changed: bool| PropItem { n: name.into(), s: value.into(), r: changed, ..Default::default() };
    let before = vec![row("position", "(0, 0)", false), row("rotation", "0", false), row("flip_h", "false", true)];
    let fresh = vec![row("rotation", "0.5", true), row("position", "(3, 0)", true), row("offset", "(0, 0)", false)];
    let names = |v: &[PropItem]| v.iter().map(|p| (p.n.clone(), p.s.clone(), p.r)).collect::<Vec<_>>();
    assert_eq!(names(&hold_rows(&fresh, None)), names(&fresh), "with no edit running the host's rows show as they are");
    assert_eq!(
        names(&hold_rows(&fresh, Some(&before))),
        [("position".into(), "(3, 0)".into(), true), ("rotation".into(), "0.5".into(), true), ("flip_h".into(), "false".into(), true)],
        "mid-edit: same rows, same order; values and changed marks are live; a row the host added waits, a dropped one stays"
    );
    let held = hold_rows(&fresh, Some(&before));
    assert_eq!(held.iter().map(PropItem::listed).collect::<Vec<_>>(), [false, false, true], "and each row stays in the section it was in");
}

#[test]
fn an_edit_runs_while_a_field_in_the_inspector_has_the_keyboard() {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    let mut h = Harness::builder().with_size(egui::vec2(400.0, 200.0)).with_accessibility_check(false).build_ui_state(
        |ui, s: &mut (String, String, bool, bool)| {
            let inside = ui.allocate_ui(egui::vec2(400.0, 60.0), |ui| ui.text_edit_singleline(&mut s.0).on_hover_text("in")).response.rect;
            ui.add_space(40.0);
            ui.add(egui::TextEdit::singleline(&mut s.1).hint_text("out"));
            s.2 = editing(ui.ctx(), inside);
            s.3 = editing(ui.ctx(), egui::Rect::NOTHING);
        },
        (String::new(), String::new(), false, false),
    );
    h.run();
    assert!(!h.state().2, "nothing focused, nothing held: no edit");
    h.get_all_by_role(egui::accesskit::Role::TextInput).next().unwrap().click();
    h.run();
    h.run();
    assert!(h.state().2, "the field in the inspector has the keyboard");
    assert!(!h.state().3, "a focused field outside the inspector does not hold it");
    h.key_press(egui::Key::Enter);
    h.run();
    h.run();
    assert!(!h.state().2, "Enter ends the edit");
}

fn row(name: &str, t: i64, value: &str, changed: bool) -> PropItem {
    PropItem { n: name.into(), t, s: value.into(), r: changed, ..Default::default() }
}

fn head(class: &str) -> PropItem {
    PropItem { cat: class.into(), ..Default::default() }
}

/// The Properties panel for a node of `class` with these rows.
fn panel(class: &str, props: Vec<PropItem>) -> egui_kittest::Harness<'static, Engine> {
    let mut engine = make();
    engine.sel = "Thing".into();
    let tree = json!({"n": "Main", "p": ".", "c": "Node", "k": [{"n": "Thing", "p": "Thing", "c": class, "k": []}]});
    engine.scene = Some(Scene { tree, ..Default::default() });
    engine.props_cls = class.into();
    engine.props = props;
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(344.0, 700.0))
        .with_accessibility_check(false)
        .with_context_setup(|c| theme::apply(c))
        .build_ui_state(
            |ui, e: &mut Engine| {
                let mut acts = vec![];
                e.traits_body(ui, NodePage::Properties, &mut acts);
            },
            engine,
        );
    h.run();
    h
}

#[test]
fn no_field_moves_while_it_is_edited_or_after() {
    use egui_kittest::kittest::Queryable;
    let class = head("Label");
    let mut h = panel("Label", vec![class.clone(), row("text", 4, "Hi", false), row("uppercase", 1, "false", false)]);
    let before = h.get_by_label("text").rect();
    h.get_by_label("text").click();
    h.run();
    h.state_mut().props =
        vec![class.clone(), row("label_settings", 24, "", false), row("text", 4, "Hi", true), row("uppercase", 1, "true", true)];
    h.run();
    h.run();
    assert!(h.get_by_label("text").is_focused(), "the field keeps the keyboard");
    assert_eq!(h.get_by_label("text").rect(), before, "the field being typed into does not move or change width");
    assert!(h.query_all_by_label("Back to the default").next().is_some(), "but its reset arrow shows at once");
    h.key_press(egui::Key::Escape);
    h.run();
    h.run();
    assert_eq!(h.get_by_label("text").rect(), before, "nor does it once the edit is over: a changed row keeps its place");
}

#[test]
fn the_reset_arrow_works_on_a_value_that_stands_under_its_name() {
    use egui_kittest::kittest::Queryable;
    use std::cell::RefCell;
    use std::rc::Rc;
    let mut engine = make();
    engine.sel = "Thing".into();
    engine.scene = Some(Scene::default());
    engine.props_cls = "Label".into();
    engine.props = vec![head("Label"), PropItem { d: "[]".into(), ..row("tab_stops", 28, "[1, 2]", true) }];
    let done = Rc::new(RefCell::new(vec![]));
    let seen = done.clone();
    let mut h = egui_kittest::Harness::builder()
        .with_context_setup(|c| theme::apply(c))
        .with_size(egui::vec2(344.0, 700.0))
        .with_accessibility_check(false)
        .build_ui(move |ui| {
            let mut acts = vec![];
            engine.traits_body(ui, NodePage::Properties, &mut acts);
            seen.borrow_mut().extend(acts.into_iter().filter_map(|act| match act {
                Act::SetProp(name, value) => Some((name, value)),
                _ => None,
            }));
        });
    h.run();
    h.get_by_label("Back to the default").click();
    h.run();
    assert_eq!(*done.borrow(), [("tab_stops".to_string(), "[]".to_string())]);
}

#[test]
fn a_search_and_only_what_you_changed_leave_the_rows_they_ask_for() {
    use egui_kittest::kittest::Queryable;
    let props = vec![head("Label"), row("text", 4, "Hi", true), row("uppercase", 1, "false", false)];
    let mut h = panel("Label", props);
    assert!(h.query_by_label("uppercase").is_some());
    h.state_mut().xf.x.insp.changed_only = true;
    h.run();
    assert!(h.query_by_label("text").is_some() && h.query_by_label("uppercase").is_none());
    h.state_mut().xf.x.insp.changed_only = false;
    h.state_mut().prop_filter = "upper".into();
    h.run();
    assert!(h.query_by_label("text").is_none() && h.query_by_label("uppercase").is_some());
}

#[test]
fn collapse_all_closes_the_sections_and_expand_all_opens_the_rare_ones() {
    use egui_kittest::kittest::Queryable;
    let props = vec![head("Label"), row("uppercase", 1, "false", false), head("Node"), row("process_priority", 2, "0", false)];
    let mut h = panel("Label", props);
    assert!(h.query_by_label("uppercase").is_some() && h.query_by_label("process priority").is_none());
    h.state_mut().fold_all(true);
    h.run();
    assert!(h.query_by_label("process priority").is_some(), "Advanced opens with the rest");
    h.state_mut().fold_all(false);
    h.run();
    assert!(h.query_by_label("uppercase").is_none() && h.query_by_label("process priority").is_none());
}

/// The panel at the width of the right column, for a look at it: a mesh, a light, a camera, a button and a sprite.
#[test]
#[ignore = "screenshots: run by hand and look at the pictures"]
fn shots_inspector() {
    let Ok(dir) = std::env::var("KILN_SHOTS") else { return };
    let (_gpu, rs) = crate::shell::dogfood::headless_rs();
    let group = |name: &str, prefix: &str| PropItem { group: name.into(), hs: prefix.into(), ..Default::default() };
    let hint =
        |name: &str, t: i64, h: i64, hs: &str, value: &str, changed: bool| PropItem { h, hs: hs.into(), ..row(name, t, value, changed) };
    let place = vec![
        head("Node3D"),
        group("Transform", ""),
        hint("position", 9, 0, "suffix:m", "Vector3(0, 1.25, -3)", true),
        hint("rotation", 9, 0, "radians_as_degrees", "Vector3(0, 0.7853982, 0)", true),
        row("scale", 9, "Vector3(1, 1, 1)", false),
        hint("rotation_edit_mode", 2, 2, "Euler,Quaternion,Basis", "0", false),
        row("top_level", 1, "false", false),
        group("Visibility", ""),
        row("visible", 1, "true", false),
        head("Node"),
        group("Process", "process_"),
        hint("process_mode", 2, 2, "Inherit,Pausable,When Paused,Always,Disabled", "0", true),
        row("process_priority", 2, "0", false),
        row("script", 24, "", false),
    ];
    let mesh = vec![
        head("MeshInstance3D"),
        PropItem { res: "BoxMesh".into(), ..hint("mesh", 24, 17, "Mesh", "[BoxMesh]", true) },
        hint("skin", 24, 17, "Skin", "", false),
        head("GeometryInstance3D"),
        group("Geometry", ""),
        hint("material_override", 24, 17, "BaseMaterial3D,ShaderMaterial", "", false),
        hint("transparency", 3, 1, "0,1,0.01", "0", false),
        hint("cast_shadow", 2, 2, "Off,On,Double-Sided,Shadows Only", "1", false),
        hint("lod_bias", 3, 1, "0.001,128,0.001", "1", false),
        group("Global Illumination", "gi_"),
        hint("gi_mode", 2, 2, "Disabled,Static,Dynamic", "1", false),
        group("Visibility Range", "visibility_range_"),
        hint("visibility_range_begin", 3, 1, "0,4096,0.01,or_greater,suffix:m", "0", false),
        hint("visibility_range_end", 3, 1, "0,4096,0.01,or_greater,suffix:m", "220", true),
        head("VisualInstance3D"),
        hint("layers", 2, 8, "", "1", false),
    ];
    let light = vec![
        head("OmniLight3D"),
        group("Omni", "omni_"),
        hint("omni_range", 3, 1, "0,4096,0.001,or_greater,suffix:m", "5", false),
        hint("omni_attenuation", 3, 1, "-10,10,0.001", "1", false),
        head("Light3D"),
        group("Light", "light_"),
        row("light_color", 20, "Color(1, 0.8, 0.5, 1)", true),
        hint("light_energy", 3, 1, "0,16,0.001,or_greater", "2.5", true),
        hint("light_specular", 3, 1, "0,1,0.01", "0.5", false),
        hint("light_bake_mode", 2, 2, "Disabled,Static,Dynamic", "2", false),
        group("Shadow", "shadow_"),
        row("shadow_enabled", 1, "true", true),
        hint("shadow_bias", 3, 1, "0,10,0.001", "0.1", false),
    ];
    let camera = vec![
        head("Camera3D"),
        hint("projection", 2, 2, "Perspective,Orthogonal,Frustum", "0", false),
        row("current", 1, "true", true),
        hint("fov", 3, 1, "1,179,0.1", "75", false),
        hint("near", 3, 1, "0.001,10,0.001,or_greater,exp,suffix:m", "0.05", false),
        hint("far", 3, 1, "0.01,4000,0.01,or_greater,exp,suffix:m", "4000", false),
        hint("cull_mask", 2, 8, "", "1048575", false),
    ];
    let button = vec![
        head("Button"),
        row("text", 4, "Start game", true),
        hint("icon", 24, 17, "Texture2D", "", false),
        row("flat", 1, "false", false),
        head("BaseButton"),
        row("disabled", 1, "false", false),
        row("toggle_mode", 1, "false", false),
        head("Control"),
        group("Layout", ""),
        row("clip_contents", 1, "false", false),
        hint("custom_minimum_size", 5, 0, "suffix:px", "Vector2(0, 0)", false),
        hint("anchors_preset", 2, 2, "Custom:-1,Full Rect:15,Center:8", "8", true),
        group("Transform", ""),
        hint("size", 5, 0, "suffix:px", "Vector2(120, 31)", false),
        hint("position", 5, 0, "suffix:px", "Vector2(580, 340)", true),
        group("Mouse", "mouse_"),
        hint("mouse_filter", 2, 2, "Stop,Pass (Propagate Up),Ignore", "0", false),
        group("Theme Overrides", "theme_override_"),
        row("theme_override_colors/font_color", 20, "Color(1, 1, 1, 1)", false),
        head("CanvasItem"),
        group("Visibility", ""),
        row("visible", 1, "true", false),
        row("modulate", 20, "Color(1, 1, 1, 1)", false),
        row("light_mask", 2, "1", false),
        head("Node"),
        group("Process", "process_"),
        row("process_priority", 2, "0", false),
        row("script", 24, "", false),
    ];
    let with_place = |own: Vec<PropItem>| own.into_iter().chain(place.iter().cloned()).collect::<Vec<_>>();
    let kids = json!([
        {"n": "Mesh", "p": "Generator/Mesh", "c": "MeshInstance3D"},
        {"n": "Collider", "p": "Generator/Collider", "c": "CollisionShape3D"},
        {"n": "Status light", "p": "Generator/Light", "c": "OmniLight3D"},
        {"n": "Camera", "p": "Generator/Camera", "c": "Camera3D"},
        {"n": "Start", "p": "Generator/Start", "c": "Button"},
    ]);
    let tree = json!({"n": "Hangar", "p": ".", "c": "Node3D", "k": [
        {"n": "Generator", "p": "Generator", "c": "RigidBody3D", "s": true, "sg": "body_entered", "k": kids}]});
    let material = json!({"has": true, "std": true, "name": "painted_metal", "props": [
        {"n": "albedo_color", "s": "Color(0.82, 0.6, 0.11, 1)"}, {"n": "metallic", "s": "0.1"}, {"n": "roughness", "s": "0.42"},
        {"n": "albedo_texture", "s": "res://metal_yellow.png"}, {"n": "cull_mode", "s": "0"}]});
    let signals = json!({"groups": ["machines"], "signals": [
        {"n": "pressed", "c": [{"to": "Generator", "m": "open", "f": 6, "b": "", "sc": ""},
            {"to": ".", "m": "_on_start_pressed", "f": 2, "b": "", "sc": "res://hangar.gd"}]},
        {"n": "toggled", "c": []}, {"n": "button_down", "c": []}, {"n": "mouse_entered", "c": []}, {"n": "ready", "c": []}]});
    let one = |name: &str, node: &str, class: &str, props: Vec<PropItem>, page: NodePage| {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut engine = make();
        engine.sel = format!("Generator/{node}");
        engine.scene = Some(Scene { tree: tree.clone(), ..Default::default() });
        engine.props_cls = class.into();
        engine.props = props;
        engine.groups = signals.clone();
        if class == "MeshInstance3D" {
            engine.xf.x.material = material.clone();
        }
        let path = Path::new(&dir).join(format!("inspector_{name}.png"));
        super::super::shots::png(&rs, &ctx, (344, 900), &path, |ui| {
            egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::DOCK).inner_margin(egui::Margin::same(4))).show(ui, |ui| {
                engine.traits_body(ui, page, &mut vec![]);
            });
        });
    };
    one("mesh", "Mesh", "MeshInstance3D", with_place(mesh), NodePage::Properties);
    one("light", "Light", "OmniLight3D", with_place(light), NodePage::Properties);
    one("camera", "Camera", "Camera3D", with_place(camera), NodePage::Properties);
    one("button", "Start", "Button", button.clone(), NodePage::Properties);
    one("links", "Start", "Button", button.clone(), NodePage::Links);
    one("groups", "Start", "Button", button, NodePage::Groups);
}
