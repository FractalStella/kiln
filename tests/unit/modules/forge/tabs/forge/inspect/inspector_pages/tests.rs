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
    let (changed, pinned, everyday) =
        main_rows(&sections, &["light_mask".to_string(), "position".to_string(), "not_here".to_string()], None);
    let names = |v: &[&PropItem]| v.iter().map(|p| p.n.clone()).collect::<Vec<_>>();
    assert_eq!(names(&changed), ["hframes", "position"]);
    assert_eq!(names(&pinned), ["light_mask"]);
    assert_eq!(names(&everyday), ["rotation", "z_index"]);
    let held = ["position".to_string()];
    let (changed, pinned, _) = main_rows(&sections, &["hframes".to_string(), "light_mask".to_string()], Some(&held));
    assert_eq!(names(&changed), ["position"], "while the mouse is down You Changed keeps last frame's rows");
    assert_eq!(names(&pinned), ["hframes", "light_mask"], "a row changed mid-drag stays where it was");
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
    let copy = main_salt("props", "You changed");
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
    assert_eq!(typed(&main_salt("props", "You changed")), "", "the other copy is not focused");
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
