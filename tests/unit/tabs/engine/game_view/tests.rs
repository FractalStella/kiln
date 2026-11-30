    use super::*;

    use eframe::egui::{Event, Key, Modifiers, MouseWheelUnit};

    fn key_event(key: Key, pressed: bool, repeat: bool, modifiers: Modifiers) -> Event {
        Event::Key { key, physical_key: Some(key), pressed, repeat, modifiers }
    }

    #[test]
    fn a_typed_letter_is_one_key_press_carrying_its_character() {
        let out: Vec<KeyOut> = translate_keys(&[key_event(Key::A, true, false, Modifiers::NONE), Event::Text("a".into())]);
        assert_eq!(out.len(), 1);
        assert_eq!((out[0].code, out[0].unicode, out[0].pressed, out[0].mods), (65, 97, true, 0));
    }

    #[test]
    fn space_and_digits_are_never_released_by_their_text() {
        for (key, text, code) in [(Key::Space, " ", 32), (Key::Num1, "1", 49)] {
            let out: Vec<KeyOut> = translate_keys(&[key_event(key, true, false, Modifiers::NONE), Event::Text(text.into())]);
            assert_eq!(out.len(), 1, "{key:?} turned into {} events", out.len());
            assert!(out[0].pressed && out[0].code == code);
        }
    }

    #[test]
    fn a_shifted_letter_does_not_release_the_letter_key() {
        let out: Vec<KeyOut> = translate_keys(&[key_event(Key::A, true, false, Modifiers::SHIFT), Event::Text("A".into())]);
        assert_eq!(out.len(), 1);
        assert_eq!((out[0].code, out[0].unicode, out[0].pressed, out[0].mods), (65, 65, true, 1));
    }

    #[test]
    fn repeats_are_marked_as_echo() {
        let out: Vec<KeyOut> = translate_keys(&[key_event(Key::D, true, true, Modifiers::NONE), Event::Text("d".into())]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].mods & 8, 8);
        let first: Vec<KeyOut> = translate_keys(&[key_event(Key::D, true, false, Modifiers::NONE)]);
        assert_eq!(first[0].mods & 8, 0);
    }

    #[test]
    fn releases_carry_no_character_and_escape_stays_with_the_editor() {
        let out: Vec<KeyOut> = translate_keys(&[key_event(Key::Space, false, false, Modifiers::NONE), key_event(Key::Escape, true, false, Modifiers::NONE), key_event(Key::Escape, false, false, Modifiers::NONE)]);
        assert_eq!(out.len(), 1);
        assert!(!out[0].pressed && out[0].unicode == 0);
    }

    #[test]
    fn text_without_a_key_arrives_as_characters_only() {
        let out: Vec<KeyOut> = translate_keys(&[Event::Text("é".into())]);
        assert_eq!(out.len(), 2);
        assert!(out.iter().all(|k| k.code == 0 && k.unicode == 'é' as u32));
    }

    #[test]
    fn punctuation_keys_are_keys_not_just_text() {
        for (key, text, code) in [(Key::Comma, ",", 44), (Key::Minus, "-", 45), (Key::Period, ".", 46), (Key::Backtick, "`", 96), (Key::OpenBracket, "[", 91), (Key::Semicolon, ";", 59)] {
            let out: Vec<KeyOut> = translate_keys(&[key_event(key, true, false, Modifiers::NONE), Event::Text(text.into())]);
            assert_eq!(out.len(), 1, "{key:?}");
            assert_eq!((out[0].code, out[0].unicode), (code, text.chars().next().unwrap() as u32));
        }
        let shifted: Vec<KeyOut> = translate_keys(&[Event::Key { key: Key::Exclamationmark, physical_key: Some(Key::Num1), pressed: true, repeat: false, modifiers: Modifiers::SHIFT }, Event::Text("!".into())]);
        assert_eq!((shifted[0].code, shifted[0].phys, shifted[0].unicode), (49, 49, 33));
    }

    #[test]
    fn the_physical_key_is_kept_apart_from_the_typed_one() {
        let out: Vec<KeyOut> = translate_keys(&[Event::Key { key: Key::Z, physical_key: Some(Key::W), pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
        assert_eq!((out[0].code, out[0].phys), (90, 87));
    }

    #[test]
    fn a_touchpad_scroll_is_a_fraction_of_a_wheel_notch() {
        assert_eq!(wheel_ticks(MouseWheelUnit::Line, -1.0), 1.0);
        assert!(wheel_ticks(MouseWheelUnit::Point, 4.0) < 0.2);
        assert_eq!(wheel_ticks(MouseWheelUnit::Line, 3.0), 3.0);
    }

    #[test]
    fn fill_uses_the_whole_pane() {
        assert_eq!(fit_size(0, (800.0, 600.0)), (800, 600));
    }

    #[test]
    fn ratios_fit_inside_the_pane() {
        assert_eq!(fit_size(1, (1600.0, 900.0)), (1600, 900));
        let (w, h): (u32, u32) = fit_size(1, (1000.0, 1000.0));
        assert_eq!(w, 1000);
        assert!((h as f32 - 562.5).abs() < 1.0);
        let (pw, ph): (u32, u32) = fit_size(5, (1000.0, 1000.0));
        assert!(ph > pw);
    }

    #[test]
    fn fixed_sizes_ignore_the_pane() {
        assert_eq!(fit_size(6, (300.0, 200.0)), (1280, 720));
        assert_eq!(fit_size(7, (300.0, 200.0)), (1920, 1080));
    }

    #[test]
    fn sizes_are_clamped_for_the_frame_buffer() {
        assert_eq!(fit_size(0, (10.0, 10.0)), (64, 64));
        assert_eq!(fit_size(0, (9000.0, 9000.0)), (4096, 2304));
    }
