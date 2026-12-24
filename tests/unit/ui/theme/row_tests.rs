use super::*;
use crate::theme::kit;
use eframe::egui::{Shape, epaint::TextShape, pos2};

/// What a panel `width` wide draws after three frames (the row settles the room of what follows a slider).
fn draw(width: f32, mut add: impl FnMut(&mut Ui)) -> Vec<Shape> {
    let ctx = egui::Context::default();
    crate::theme::apply(&ctx);
    let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(width, 600.0));
    let mut out = Vec::new();
    for _ in 0..3 {
        let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
        out = crate::theme::run_headless(&ctx, input, |ui| add(ui)).shapes.into_iter().map(|s| s.shape).collect();
    }
    out
}

fn flat<'a>(shapes: &'a [Shape], out: &mut Vec<&'a Shape>) {
    for s in shapes {
        match s {
            Shape::Vec(inner) => flat(inner, out),
            s => out.push(s),
        }
    }
}

fn texts(shapes: &[Shape]) -> Vec<(String, Rect)> {
    let mut all = Vec::new();
    flat(shapes, &mut all);
    all.iter()
        .filter_map(|s| match s {
            Shape::Text(TextShape { pos, galley, .. }) => Some((galley.text().to_string(), galley.rect.translate(pos.to_vec2()))),
            _ => None,
        })
        .filter(|(t, _)| !t.trim().is_empty())
        .collect()
}

/// Filled rectangles of `colour`.
fn fills(shapes: &[Shape], colour: Color32) -> Vec<Rect> {
    let mut all = Vec::new();
    flat(shapes, &mut all);
    all.iter()
        .filter_map(|s| match s {
            Shape::Rect(r) if r.fill == colour => Some(r.rect),
            _ => None,
        })
        .collect()
}

fn on_one_line(what: &str, shapes: &[Shape], words: &[&str]) {
    let texts = texts(shapes);
    let middles: Vec<f32> = words
        .iter()
        .map(|w| texts.iter().find(|(t, _)| t.contains(w)).unwrap_or_else(|| panic!("{what}: no {w:?} in {texts:?}")).1.center().y)
        .collect();
    let (lo, hi) = middles.iter().fold((f32::MAX, f32::MIN), |(lo, hi), y| (lo.min(*y), hi.max(*y)));
    assert!(hi - lo <= 1.0, "{what}: {words:?} stand at {middles:?}");
}

#[test]
fn every_kind_of_row_keeps_its_words_on_one_line() {
    let mut v = 0.5f32;
    let shapes = draw(300.0, |ui| {
        slider_row(ui, "Opacity", "", false, crate::theme::slider(&mut v, 0.0..=1.0));
    });
    on_one_line("slider", &shapes, &["Opacity", "0.50"]);
    let mut text = "crate".to_string();
    let shapes = draw(300.0, |ui| {
        prop_row(ui, "Label", "", |ui| ui.add(kit::TextEdit::singleline(&mut text)));
    });
    on_one_line("text", &shapes, &["Label", "crate"]);
    let mut empty = String::new();
    let shapes = draw(300.0, |ui| {
        prop_row(ui, "Label", "", |ui| ui.add(kit::TextEdit::search(&mut empty, "Find it")));
    });
    on_one_line("search", &shapes, &["Label", "Find it"]);
    let shapes = draw(300.0, |ui| {
        prop_row(ui, "Height", "", |ui| ui.add(drag_value(&mut v).suffix(" m")));
    });
    on_one_line("number", &shapes, &["Height", "0.5"]);
    let mut xyz = [1.25f32, 2.5, 3.75];
    let shapes = draw(300.0, |ui| {
        VecRow::new("Position", &mut xyz).unit("m").show(ui);
    });
    on_one_line("vector", &shapes, &["Position", "m", "1.25", "2.5", "3.75"]);
    let shapes = draw(300.0, |ui| {
        prop_row(ui, "Follows", "", |ui| kit::ComboBox::from_id_salt("f").selected_text("Straight").show_ui(ui, |_| ()));
    });
    on_one_line("drop-down", &shapes, &["Follows", "Straight"]);
}

#[test]
fn values_start_in_one_column_and_stay_inside_the_panel() {
    for width in [180.0, 260.0, 344.0, 900.0] {
        let (mut a, mut b, mut text) = (0.5f32, 20.0f32, String::new());
        let shapes = draw(width, |ui| {
            slider_row(ui, "One", "", false, crate::theme::slider(&mut a, 0.0..=1.0));
            ui.add(crate::theme::slider(&mut b, 0.0..=100.0).text("A much longer name"));
            prop_row(ui, "Three", "", |ui| ui.add(kit::TextEdit::singleline(&mut text)));
        });
        let bars = fills(&shapes, crate::theme::CONTROL);
        assert!(bars.len() >= 3, "{width}: {bars:?}");
        for bar in &bars {
            assert!((bar.left() - bars[0].left()).abs() <= 1.0, "{width}: fields start at {bars:?}");
            assert!(bar.right() <= width + 0.5, "{width}: {bar:?} is cut");
        }
    }
}

#[test]
fn a_button_after_a_slider_gets_its_room() {
    let mut v = 0.5f32;
    let mut end = 0.0;
    draw(260.0, |ui| {
        prop_row(ui, "Height", "", |ui| {
            ui.add(crate::theme::slider(&mut v, 0.0..=1.0));
            end = ui.add(kit::Button::new("Reset")).rect.right();
        });
    });
    assert!(end <= 260.5, "the button ends at {end} in a panel of 260");
}

#[test]
fn a_vector_row_has_an_edge_in_each_axis_colour() {
    let mut xyz = [0.0f32; 3];
    let shapes = draw(300.0, |ui| {
        VecRow::new("Scale", &mut xyz).show(ui);
    });
    let edges: Vec<f32> = AXES.iter().map(|c| fills(&shapes, *c)[0].left()).collect();
    assert!(edges[0] < edges[1] && edges[1] < edges[2], "{edges:?}");
}

#[test]
fn no_field_is_darker_than_what_it_stands_on() {
    let light = |c: Color32| u32::from(c.r()) + u32::from(c.g()) + u32::from(c.b());
    for ground in [crate::theme::DOCK, crate::theme::BAR, HOVER] {
        assert!(light(crate::theme::FIELD) > light(ground), "{ground:?}");
    }
}

#[test]
fn the_names_give_way_first_in_a_narrow_panel() {
    assert_eq!(label_width(1000.0), LABEL_W);
    assert_eq!(label_width(ROW_VALUE_W + ROW_RAIL_MIN), 0.0);
    assert!(label_width(260.0) > 80.0);
}

#[test]
fn a_changed_setting_wears_a_dot_and_its_value_stays_in_place() {
    let mut dots = vec![];
    let mut bars = vec![];
    for changed in [false, true] {
        let mut v = 0.5f32;
        let shapes = draw(300.0, |ui| {
            PropRow::new("A very long name of a setting").changed(changed).show(ui, |ui| ui.add(crate::theme::slider(&mut v, 0.0..=1.0)));
        });
        let mut all = Vec::new();
        flat(&shapes, &mut all);
        dots.push(all.iter().filter(|s| matches!(s, Shape::Circle(c) if c.radius == DOT_R)).count());
        bars.push(texts(&shapes).iter().find(|(t, _)| t == "0.50").expect("the value").1);
    }
    assert_eq!(dots, [0, 1]);
    assert_eq!(bars[0], bars[1]);
}

#[test]
fn a_settings_row_holds_its_two_lines_and_keeps_to_its_width() {
    let ctx = egui::Context::default();
    ctx.set_fonts(crate::theme::fonts(true));
    crate::theme::apply(&ctx);
    let (mut high, mut past) = (0.0, 0.0);
    for _ in 0..3 {
        let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(400.0, 300.0));
        let _ = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
            let right = ui.max_rect().right();
            let top = ui.cursor().top();
            setting_row(ui, "A name", "A line about it that is long enough to wrap in half of a narrow page", |ui| ui.label("On"));
            high = ui.cursor().top() - top;
            past = ui.min_rect().right() - right;
        });
    }
    assert!(high >= 2.0 * crate::theme::size::CONTROL && past <= 0.5, "{high} high, {past} past");
}

#[test]
fn equal_choices_share_the_room_only_when_the_widest_fits_its_share() {
    assert_eq!(crate::theme::kit::even_widths(&[40.0, 90.0, 60.0], 300.0), [100.0; 3]);
    assert_eq!(crate::theme::kit::even_widths(&[40.0, 140.0, 60.0], 300.0), [40.0, 140.0, 60.0]);
}
