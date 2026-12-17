use super::*;

#[test]
fn bar_positions_round_trip_and_stay_in_range() {
    let mut v = 0.0;
    let s = BarSlider::new(&mut v, 0.0..=100.0, "Opacity");
    assert_eq!(s.from_t(0.5), 50.0);
    assert_eq!(s.from_t(-1.0), 0.0);
    assert_eq!(s.from_t(2.0), 100.0);
    assert_eq!(s.to_t(25.0), 0.25);
}

#[test]
fn logarithmic_bar_gives_small_values_more_room() {
    let mut v = 0.0;
    let s = BarSlider::new(&mut v, 1.0..=500.0, "Size").decimals(1).logarithmic();
    assert!(s.from_t(0.5) < 30.0, "half way on a 1 to 500 px bar is a small size");
    assert!((s.to_t(s.from_t(0.3)) - 0.3).abs() < 0.01);
    assert_eq!(s.from_t(1.0), 500.0);
}

#[test]
fn thin_bar_keeps_the_same_value_mapping() {
    let mut v = 0.0;
    let s = BarSlider::new(&mut v, 0.0..=100.0, "Hue").thin();
    assert!(s.thin);
    assert_eq!(s.from_t(0.5), 50.0);
    assert_eq!(s.to_t(25.0), 0.25);
}

#[test]
fn arrow_keys_step_a_hovered_bar() {
    let mut v = 10.0f32;
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(300.0, 60.0)).build_ui(|ui| {
        let _ = ui.add(BarSlider::new(&mut v, 0.0..=100.0, "Hue").thin());
    });
    h.run();
    h.hover_at(egui::pos2(100.0, 15.0));
    h.run();
    h.key_press(egui::Key::ArrowRight);
    h.run();
    drop(h);
    assert_eq!(v, 11.0);
}
