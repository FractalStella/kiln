use super::*;

#[test]
fn settings_round_trip_through_json() {
    let mut settings: Settings = Settings::default();
    settings.style = NavStyle::Blender;
    settings.fly_speed = 2.5;
    let back: Settings = Settings::from_json(&settings.to_json());
    assert_eq!(back, settings);
}
