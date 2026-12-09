use super::*;
#[test]
#[ignore = "needs a game controller plugged in"]
fn lists_the_controllers_plugged_in_right_now() {
    let g = Gilrs::new().expect("gilrs could not start");
    let names: Vec<String> = g.gamepads().map(|(_, p)| format!("{} ({:?})", p.name(), p.uuid())).collect();
    println!("PADS {names:?}");
    assert!(!names.is_empty(), "no controller was seen");
}
#[test]
fn maps_to_godot_indices() {
    assert_eq!(from_press(0, Button::South, true), Some(PadEv::Button(0, 0, true)));
    assert_eq!(from_press(1, Button::DPadLeft, false), Some(PadEv::Button(1, 13, false)));
    assert_eq!(from_axis(0, Axis::LeftStickY, 0.5), Some(PadEv::Axis(0, 1, -0.5)));
    assert_eq!(from_change(0, Button::RightTrigger2, 0.7), Some(PadEv::Axis(0, 5, 0.7)));
    assert_eq!(translate(0, &EventType::Connected), None);
    assert_eq!(from_press(0, Button::C, true), None);
}

#[test]
fn rumble_lines_become_weak_and_strong_motor_effects() {
    let asked = parse_rumble("1 0.25 1.5 0.5").unwrap();
    assert_eq!(asked, Rumble { dev: 1, weak: 0.25, strong: 1.0, seconds: 0.5 });
    assert!(parse_rumble("-1 0 0 0").is_none() && parse_rumble("x").is_none());
    let parts = effect_parts(&asked);
    assert_eq!(parts.len(), 2);
    assert!(matches!(parts[0].kind, gilrs::ff::BaseEffectType::Weak { magnitude } if magnitude > 16000 && magnitude < 17000));
    assert!(matches!(parts[1].kind, gilrs::ff::BaseEffectType::Strong { magnitude: u16::MAX }));
    assert_eq!(parts[0].scheduling.play_for, gilrs::ff::Ticks::from_ms(500));
    assert!(effect_parts(&Rumble { dev: 0, weak: 0.0, strong: 0.0, seconds: 0.0 }).is_empty());
}
