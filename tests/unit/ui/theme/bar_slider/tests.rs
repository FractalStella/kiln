use super::*;

#[test]
fn bar_positions_round_trip_and_stay_in_range() {
    let mut v = 0.0;
    let s = BarSlider::new(&mut v, 0.0..=100.0, "Opacity").0;
    assert_eq!(s.from_t(0.5), 50.0);
    assert_eq!(s.from_t(-1.0), 0.0);
    assert_eq!(s.from_t(2.0), 100.0);
    assert_eq!(s.to_t(25.0), 0.25);
}

#[test]
fn logarithmic_bar_gives_small_values_more_room() {
    let mut v = 0.0;
    let s = BarSlider::new(&mut v, 1.0..=500.0, "Size").decimals(1).logarithmic().0;
    assert!(s.from_t(0.5) < 30.0, "half way on a 1 to 500 px bar is a small size");
    assert!((s.to_t(s.from_t(0.3)) - 0.3).abs() < 0.01);
    assert_eq!(s.from_t(1.0), 500.0);
}

#[test]
fn arrow_keys_step_a_hovered_bar() {
    let mut v = 10.0f32;
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(300.0, 60.0)).build_ui(|ui| {
        let _ = ui.add(BarSlider::new(&mut v, 0.0..=100.0, "Hue"));
    });
    h.run();
    h.hover_at(egui::pos2(100.0, 15.0));
    h.run();
    h.key_press(egui::Key::ArrowRight);
    h.run();
    drop(h);
    assert_eq!(v, 11.0);
}

#[test]
fn decimals_follow_the_range() {
    let decimals = |lo: f64, hi: f64| Slider::from_get_set(lo..=hi, |_| 0.0).own_decimals();
    assert_eq!(decimals(0.0, 1.0), 2);
    assert_eq!(decimals(0.0, 0.9), 2);
    assert_eq!(decimals(0.0, 10.0), 1);
    assert_eq!(decimals(0.0, 100.0), 0);
    assert_eq!(decimals(5.0, 5.0), 0, "an empty range does not divide by zero");
}

#[test]
fn steps_count_from_the_start_and_stay_in_range() {
    let s = Slider::from_get_set(0.5..=2.0, |_| 0.0).step_by(0.25);
    assert_eq!(s.rounded(0.6), 0.5);
    assert_eq!(s.rounded(0.8), 0.75);
    assert_eq!(s.rounded(9.0), 2.0);
}

/// A press alone is a whole drag: the callers that store one undo step wait for its end.
#[test]
fn a_click_sets_the_value_and_ends_a_drag() {
    let mut v = 0.0f32;
    let mut ends = 0;
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(300.0, 60.0)).build_ui(|ui| {
        ui.spacing_mut().slider_width = 200.0;
        ends += i32::from(ui.add(Slider::new(&mut v, 0.0..=1.0).named("Flow")).drag_stopped());
    });
    h.run();
    let at = egui::pos2(110.0, 20.0);
    h.hover_at(at);
    h.drag_at(at);
    h.run();
    h.drop_at(at);
    h.run();
    drop(h);
    // The app's own panic hook keeps the message out of the test output, so it is printed first.
    println!("value {v}, drags ended {ends}");
    assert!(v > 0.2 && v < 0.8, "{v}");
    assert_eq!(ends, 1);
}

/// The brush settings open "Back to default" from a right click on the bar.
#[test]
fn a_right_click_opens_a_menu_and_keeps_the_value() {
    let mut v = 0.25f32;
    let mut clicks = 0;
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(300.0, 60.0)).build_ui(|ui| {
        clicks += i32::from(ui.add(BarSlider::new(&mut v, 0.0..=1.0, "Flow")).secondary_clicked());
    });
    h.run();
    let pos = egui::pos2(200.0, 16.0);
    h.hover_at(pos);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE });
    }
    h.run();
    drop(h);
    println!("value {v}, right clicks {clicks}");
    assert_eq!((v, clicks), (0.25, 1));
}

#[test]
fn a_range_through_zero_fills_from_zero() {
    let ctx = egui::Context::default();
    crate::theme::apply(&ctx);
    let mut v = 0.0f32;
    let out = crate::theme::run_headless(&ctx, egui::RawInput::default(), |ui| {
        ui.add(Slider::new(&mut v, -1.0..=1.0));
    });
    let filled = out.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Rect(r) if r.fill == SLIDER_FILL && r.rect.width() > 0.5));
    assert!(!filled, "nothing is filled at zero");
}

#[test]
fn the_handle_stays_inside_the_bar() {
    let bar = Rect::from_min_size(pos2(10.0, 10.0), vec2(80.0, 18.0));
    let tall = Rect::from_min_size(pos2(10.0, 10.0), vec2(22.0, 80.0));
    for t in [0.0, 0.5, 1.0] {
        assert!(bar.contains_rect(thumb(bar, t, false)), "{t}");
        assert!(tall.contains_rect(thumb(tall, t, true)), "{t}");
    }
    assert!(thumb(bar, 0.0, false).left() < thumb(bar, 1.0, false).left());
    assert!(thumb(tall, 0.0, true).top() > thumb(tall, 1.0, true).top(), "an upright bar fills from the bottom");
}
