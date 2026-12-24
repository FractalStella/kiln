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

#[test]
fn a_changed_field_shown_twice_takes_each_key_once() {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    let item = PropItem { n: "text".into(), t: 4, r: true, ..Default::default() };
    let copy = main_salt("props");
    let mut h = Harness::builder().with_size(egui::vec2(400.0, 120.0)).with_accessibility_check(false).build_ui(move |ui| {
        let project = std::path::PathBuf::new();
        let pick = super::super::panels::Pk { files: &[], proj: &project, tree: None, sel: "." };
        for salt in [copy.as_str(), "props"] {
            ui.push_id(salt, |ui| {
                let _ = super::super::panels::prop_edit(ui, &item, salt, &HashMap::new(), &mut None, &pick);
            });
        }
    });
    h.run();
    let fields: Vec<_> = h.query_all_by_label("text").collect();
    assert_eq!(fields.len(), 2, "the changed field is shown in You Changed and in its class");
    fields[1].click();
    h.run();
    h.get_all_by_label("text").nth(1).unwrap().type_text("7");
    h.run();
    let typed = |salt: &str| h.ctx.data(|d| d.get_temp::<String>(egui::Id::unique((salt, &"text".to_string())))).unwrap_or_default();
    assert_eq!(typed("props"), "7", "the clicked copy gets the key once");
    assert_eq!(typed(&main_salt("props")), "", "the other copy is not focused");
}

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

#[test]
fn no_field_moves_or_leaves_general_while_it_is_edited() {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    let row =
        |name: &str, t: i64, value: &str, changed: bool| PropItem { n: name.into(), t, s: value.into(), r: changed, ..Default::default() };
    let class = PropItem { cat: "Label".into(), ..Default::default() };
    let mut engine = make();
    engine.sel = "Label".into();
    engine.scene = Some(Scene::default());
    engine.props = vec![class.clone(), row("text", 4, "Hi", false), row("uppercase", 1, "false", false)];
    let mut h = Harness::builder()
        .with_size(egui::vec2(420.0, 700.0))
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
    let rects = |h: &Harness<Engine>| h.query_all_by_label("text").map(|n| n.rect()).collect::<Vec<_>>();
    let before = rects(&h);
    assert_eq!(before.len(), 2, "text shows under Common and in its class");
    assert!(h.query_by_label("You changed").is_none());
    h.get_all_by_label("text").next().unwrap().click();
    h.run();
    h.state_mut().props =
        vec![class.clone(), row("text", 4, "Hi", true), row("label_settings", 24, "", false), row("uppercase", 1, "true", true)];
    h.run();
    h.run();
    assert!(h.get_all_by_label("text").next().unwrap().is_focused(), "the field keeps the keyboard");
    assert_eq!(rects(&h), before, "the field being typed into does not move or change width");
    assert!(h.query_by_label("You changed").is_none(), "nothing joins You changed mid-edit");
    assert!(h.query_all_by_label("Back to the default").next().is_some(), "but the revert button shows at once");
    assert!(h.query_by_label("Common").is_some(), "and nothing leaves Common");
    h.key_press(egui::Key::Escape);
    h.run();
    h.run();
    assert!(h.query_by_label("You changed").is_some(), "the edit is over: changed fields move up");
    assert!(h.query_by_label("Common").is_none(), "text left Common only now");
}
