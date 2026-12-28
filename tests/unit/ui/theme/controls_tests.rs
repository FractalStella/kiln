use super::*;
use crate::theme::{self, look, size};
use eframe::egui::{self, pos2, vec2};

/// One control and the name of its row on the sheet.
type Row = (&'static str, fn(&mut egui::Ui) -> egui::Response);

/// Every button, switch and choice of the kit, at rest and on.
const SHEET: &[Row] = &[
    ("normal, plain", |ui| theme::btn(ui, "Quack")),
    ("normal, icon", |ui| theme::btn(ui, "Save")),
    ("normal, keys", |ui| theme::btn(ui, "Save  Ctrl+S")),
    ("normal, arrow", |ui| ui.add(Button::new("Sort ▾"))),
    ("normal, wide", |ui| ui.add(Button::new("Quack").wide(200.0))),
    ("danger", |ui| theme::btn(ui, "Delete")),
    ("main", |ui| theme::primary_button(ui, "", "Export", "")),
    ("quiet", |ui| theme::quiet_button(ui, "Cancel", "")),
    ("framed", |ui| theme::framed_button(ui, "Cancel", "")),
    ("quiet, long", |ui| theme::quiet_button(ui, "Something with a rather long name", "")),
    ("bar, icon and words", |ui| theme::icon_text_button(ui, "gear", "View ▾", false, "")),
    ("bar, chosen", |ui| theme::icon_text_button(ui, "gear", "View", true, "")),
    ("icon", |ui| theme::icon_btn(ui, "close", "Close")),
    ("icon switch", |ui| theme::icon_toggle(ui, &mut true, "eye", "Shown")),
    ("switch, on", |ui| switch(ui, &mut true, "Loop", "")),
    ("switch, off", |ui| switch(ui, &mut false, "Loop", "")),
    ("switch, no label", |ui| switch(ui, &mut true, "", "Loop")),
    ("check box", |ui| checkbox(ui, &mut true, "Loop")),
    ("round choice", |ui| radio(ui, true, "Loop")),
    ("small", |ui| theme::small(ui, "+")),
    ("drop-down", |ui| ComboBox::from_id_salt("sheet").selected_text("Normal").show_ui(ui, |_| ()).response),
];

fn drawn(add: fn(&mut egui::Ui) -> egui::Response, on: bool) -> (Rect, Vec<egui::Shape>) {
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let mut rect = Rect::NOTHING;
    let mut shapes = vec![];
    for _ in 0..2 {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(500.0, 100.0))), ..Default::default() };
        let out = theme::run_headless(&ctx, input, |ui| {
            ui.horizontal(|ui| rect = ui.add_enabled_ui(on, |ui| add(ui)).inner.rect);
        });
        shapes = out.shapes.into_iter().map(|s| s.shape).collect();
    }
    (rect, shapes)
}

#[test]
fn every_control_is_one_height_with_its_label_on_the_middle_line() {
    let mut wrong = vec![];
    for (name, add) in SHEET {
        for on in [true, false] {
            let (rect, shapes) = drawn(*add, on);
            if (rect.height() - size::CONTROL).abs() > 1.0 {
                wrong.push(format!("{name}: {} high, not {}", rect.height(), size::CONTROL));
            }
            for s in &shapes {
                let egui::Shape::Text(t) = s else { continue };
                let middle = t.pos.y + t.galley.size().y / 2.0;
                // The key caps are centred by their own test.
                if t.galley.text().len() > 1 && (middle - rect.center().y).abs() > 1.0 {
                    wrong.push(format!("{name}: \"{}\" is {:.1} off the middle", t.galley.text(), middle - rect.center().y));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_wide_button_has_its_label_in_the_middle() {
    let (rect, shapes) = drawn(|ui| ui.add(Button::new("Quack").wide(200.0)), true);
    let label = shapes.iter().find_map(|s| if let egui::Shape::Text(t) = s { Some(t) } else { None }).unwrap();
    assert_eq!(rect.width(), 200.0);
    assert!((label.pos.x + label.galley.size().x / 2.0 - rect.center().x).abs() <= 1.0);
}

#[test]
fn a_typed_arrow_becomes_the_kits_arrow() {
    assert_eq!(theme::split_arrow("Sort ▾"), ("Sort", true));
    assert_eq!(theme::split_arrow("Sort"), ("Sort", false));
    assert_eq!(theme::split_arrow("▾"), ("▾", false));
    let (_, shapes) = drawn(|ui| ui.add(Button::new("Sort ▾")), true);
    assert!(shapes.iter().all(|s| !matches!(s, egui::Shape::Text(t) if t.galley.text().contains('▾'))));
}

#[test]
fn a_tick_box_is_filled_only_while_on() {
    let fills = |on: bool| {
        let (_, shapes) =
            if on { drawn(|ui| switch(ui, &mut true, "Loop", ""), true) } else { drawn(|ui| switch(ui, &mut false, "Loop", ""), true) };
        shapes.iter().any(|s| matches!(s, egui::Shape::Rect(r) if r.fill == theme::ACCENT_FILL))
    };
    assert!(fills(true) && !fills(false));
}

#[test]
fn a_click_turns_a_switch_over_and_a_segment_on() {
    use egui_kittest::kittest::Queryable;
    let mut h = egui_kittest::Harness::builder().with_size(vec2(400.0, 100.0)).with_context_setup(theme::apply).build_ui_state(
        |ui, (on, mode): &mut (bool, String)| {
            switch(ui, on, "Loop", "");
            segmented_str(ui, mode, &[("a", "First", ""), ("b", "Second", "")]);
        },
        (false, "a".to_string()),
    );
    h.get_by_label("Loop").click();
    h.get_by_label("Second").click();
    h.run();
    assert_eq!(h.state(), &(true, "b".to_string()));
}

#[test]
fn chosen_looks_the_same_for_every_choice() {
    let fill = |add: fn(&mut egui::Ui) -> egui::Response| {
        drawn(add, true).1.iter().any(|s| matches!(s, egui::Shape::Rect(r) if r.fill == look::State::Selected.fill()))
    };
    assert!(fill(|ui| theme::icon_text_button(ui, "gear", "View", true, "")));
    assert!(fill(|ui| theme::icon_toggle(ui, &mut true, "eye", "Shown")));
    assert!(fill(|ui| theme::tool_button(ui, "pen", true, "Pen", "B", "")));
    assert!(fill(|ui| {
        segmented(ui, &mut 0, &[(0, "First", ""), (1, "Second", "")]);
        ui.label("")
    }));
}
