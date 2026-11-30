    use super::*;

    #[test]
    fn settings_round_trip_through_json() {
        let mut settings: Settings = Settings::default();
        settings.style = NavStyle::Blender;
        settings.fly_speed = 2.5;
        settings.keys.insert("tool_move".into(), "G".into());
        let back: Settings = Settings::from_json(&settings.to_json());
        assert_eq!(back, settings);
    }

    #[test]
    fn keys_fall_back_to_the_defaults() {
        let mut settings: Settings = Settings::default();
        assert_eq!(settings.key("tool_move"), egui::Key::W);
        assert_eq!(settings.key("ortho"), egui::Key::Num5);
        settings.keys.insert("tool_move".into(), "G".into());
        assert_eq!(settings.key("tool_move"), egui::Key::G);
    }

    #[test]
    fn every_default_key_name_is_a_real_key() {
        for (action, _, name) in ACTIONS {
            assert!(egui::Key::from_name(name).is_some(), "{action} uses {name}");
        }
    }
