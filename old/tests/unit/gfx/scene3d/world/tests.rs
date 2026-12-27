use super::*;

#[test]
fn colours_read_as_hex_codes() {
    assert_eq!(hex_of([1.0, 0.0, 0.5]), "#FF0080");
    assert_eq!(hex_of([2.0, -1.0, 0.0]), "#FF0000");
}

#[test]
fn the_sun_angle_is_its_height_above_the_horizon() {
    assert_eq!(sun_angle(-50.0), 50.0);
    assert_eq!(sun_pitch(sun_angle(-35.0)), -35.0);
    assert_eq!(sun_angle(10.0), 0.0);
    assert_eq!(sun_pitch(120.0), -89.0);
}

#[test]
fn the_environment_rows_change_nothing_until_used() {
    let ctx = egui::Context::default();
    let mut e = Env::default();
    let before = format!("{:?}", e.sun);
    let mut changed = false;
    let _ = crate::theme::run_headless(&ctx, egui::RawInput::default(), |ui| changed |= env_rows(ui, &mut e));
    assert!(!changed);
    assert_eq!(format!("{:?}", e.sun), before);
}
