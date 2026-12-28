use super::*;
use look::State;

#[test]
fn a_row_spans_the_panel_with_its_edge_on_the_left() {
    let row = Rect::from_min_size(pos2(30.0, 10.0), vec2(40.0, 20.0));
    let (fill, edge) = look::row_rects(row, 5.0, 200.0);
    assert_eq!(fill, Rect::from_min_max(pos2(5.0, 10.0), pos2(200.0, 30.0)));
    assert_eq!(edge.min, fill.min);
    assert_eq!(edge.size(), vec2(size::SELECTED_EDGE, fill.height()));
}

#[test]
fn a_row_in_a_tiny_panel_does_not_invert() {
    let row = Rect::from_min_size(pos2(0.0, 0.0), vec2(10.0, 10.0));
    let (fill, edge) = look::row_rects(row, 8.0, 2.0);
    assert_eq!(fill.width(), 0.0);
    assert_eq!(edge.width(), 0.0);
}

/// Every filled or outlined rectangle `add` draws, as (fill, outline).
fn rects(add: impl Fn(&mut egui::Ui)) -> Vec<(Color32, Color32)> {
    let ctx = egui::Context::default();
    apply(&ctx);
    let mut out = None;
    for _ in 0..2 {
        out = Some(ctx.run_ui(egui::RawInput::default(), |ui| add(ui)));
    }
    let shapes = out.unwrap().shapes;
    shapes.iter().filter_map(|c| if let Shape::Rect(r) = &c.shape { Some((r.fill, r.stroke.color)) } else { None }).collect()
}

#[test]
fn a_chosen_label_in_a_list_is_a_quiet_row_with_an_edge() {
    let drawn = rects(|ui| {
        let _ = ui.add(kit::Button::selectable(true, "Chosen"));
    });
    assert!(drawn.iter().any(|r| r.0 == SELECTED), "{drawn:?}");
    assert!(drawn.iter().any(|r| r.0 == SELECTED_EDGE), "{drawn:?}");
    assert!(!drawn.iter().any(|r| r.0 == ACCENT_FILL || r.0 == ACCENT), "{drawn:?}");
}

#[test]
fn a_chosen_label_beside_others_has_no_edge() {
    let drawn = rects(|ui| {
        ui.horizontal(|ui| {
            let _ = ui.add(kit::Button::selectable(true, "Chosen"));
        });
    });
    assert!(drawn.iter().any(|r| r.0 == SELECTED), "{drawn:?}");
    assert!(!drawn.iter().any(|r| r.0 == SELECTED_EDGE), "{drawn:?}");
}

#[test]
fn a_text_selection_has_its_own_colour_and_gives_the_row_colour_back() {
    let ctx = egui::Context::default();
    apply(&ctx);
    let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
        assert_eq!(ui.visuals().selection.bg_fill, SELECTED);
        look::with_text_selection(ui, |ui| assert_eq!(ui.visuals().selection.bg_fill, TEXT_SELECTION));
        assert_eq!(ui.visuals().selection.bg_fill, SELECTED);
    });
}

#[test]
fn every_state_has_its_own_fill_and_the_tool_in_use_its_ember_icon() {
    let bare = [State::Rest, State::Hover, State::Selected].map(State::fill);
    let filled = [State::Rest, State::Hover, State::Selected].map(State::control_fill);
    for set in [bare, filled] {
        assert!(set[0] != set[1] && set[1] != set[2] && set[0] != set[2], "{set:?}");
    }
    assert_eq!(State::Selected.tool_ink(), ACCENT);
    assert_eq!(State::Hover.tool_ink(), TEXT);
    assert_eq!(State::row(true, true), State::Selected);
}

#[test]
fn a_filled_button_that_is_off_is_grey() {
    let drawn = rects(|ui| look::main(ui.painter(), ui.max_rect(), State::Off));
    assert!(drawn.iter().any(|r| r.0 == CONTROL), "{drawn:?}");
}

/// Whether one of the rectangles `add` draws has this outline.
fn outlined(ink: Color32, add: impl Fn(&mut egui::Ui)) -> bool {
    rects(add).iter().any(|r| r.1 == ink)
}

#[test]
fn what_can_be_pressed_has_an_edge_and_a_field_has_none() {
    assert!(outlined(CONTROL_EDGE, |ui| drop(btn(ui, "Save"))), "a button with an icon");
    assert!(outlined(CONTROL_EDGE, |ui| drop(btn_icon(ui, "delete", "Don't save"))), "a choice of a dialog");
    assert!(outlined(CONTROL_EDGE, |ui| drop(ui.add(kit::Button::new("Plain")))), "a button without one");
    assert!(
        outlined(CONTROL_EDGE, |ui| {
            kit::ComboBox::from_id_salt("choice").selected_text("One").show_ui(ui, |_| {});
        }),
        "a drop-down"
    );
    assert!(
        outlined(CONTROL_EDGE, |ui| {
            kit::ComboBox::from_id_salt("choice").selected_text("One").truncate().show_ui(ui, |_| {});
        }),
        "a drop-down that cuts a long choice"
    );
    assert!(outlined(CONTROL_EDGE, |ui| look::press_tile(ui.painter(), ui.max_rect(), State::Rest)), "a tile of Home");
    assert!(!outlined(CONTROL_EDGE, |ui| drop(ui.add(kit::DragValue::new(&mut 1.0_f32)))), "a number");
    assert!(!outlined(CONTROL_EDGE, |ui| drop(ui.add(kit::TextEdit::singleline(&mut String::new())))), "a field");
    assert!(!outlined(CONTROL_EDGE, |ui| drop(quiet_button(ui, "Cancel", ""))), "a quiet button");
    assert!(!outlined(CONTROL_EDGE, |ui| drop(ui.add(kit::Button::new("Bare").frame(false)))), "a button without a frame");
    assert!(!outlined(CONTROL_EDGE, |ui| drop(btn_if(ui, false, "Save"))), "a greyed button");
}

#[test]
fn a_tile_as_light_as_a_button_gets_lighter_under_the_pointer() {
    let drawn = rects(|ui| look::tile(ui.painter(), ui.max_rect(), State::Hover, CONTROL));
    assert!(drawn.iter().any(|r| r.0 == CONTROL_HOVER), "{drawn:?}");
}
