    use super::*;
    #[test] #[ignore] fn lists_the_controllers_plugged_in_right_now() { let g = Gilrs::new().expect("gilrs could not start"); let names: Vec<String> = g.gamepads().map(|(_, p)| format!("{} ({:?})", p.name(), p.uuid())).collect(); println!("PADS {names:?}"); assert!(!names.is_empty(), "no controller was seen"); }
    #[test] fn maps_to_godot_indices() {
        assert_eq!(from_press(0, Button::South, true), Some(PadEv::Button(0, 0, true)));
        assert_eq!(from_press(1, Button::DPadLeft, false), Some(PadEv::Button(1, 13, false)));
        assert_eq!(from_axis(0, Axis::LeftStickY, 0.5), Some(PadEv::Axis(0, 1, -0.5)));
        assert_eq!(from_change(0, Button::RightTrigger2, 0.7), Some(PadEv::Axis(0, 5, 0.7)));
        assert_eq!(translate(0, &EventType::Connected), None); assert_eq!(from_press(0, Button::C, true), None);
    }
