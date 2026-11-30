    use super::*;

    #[test]
    fn key_values_split_into_numbers_and_back() {
        assert_eq!(parts_of("Vector2(128, 58.5)"), Some(("Vector2".to_string(), vec![128.0, 58.5])));
        assert_eq!(text_of("Vector2", &[128.0, 58.5]), "Vector2(128, 58.5)");
        assert_eq!(parts_of("3.5"), Some((String::new(), vec![3.5])));
        assert_eq!(text_of("", &[0.0]), "0");
        assert_eq!(text_of("Vector2i", &[1.6, 2.0]), "Vector2i(2, 2)");
        assert!(parts_of("\"hello\"").is_none() && parts_of("Rect2(1, 2, 3, 4)").is_none());
    }

    #[test]
    fn track_paths_become_names_and_scene_paths() {
        assert_eq!(track_target("Look:frame", 0), ("Look".to_string(), "frame".to_string()));
        assert_eq!(track_target("Steps", 7).1, "play sound");
        assert_eq!(from_root("Player/Moves", "Look"), "Player/Look");
        assert_eq!(from_root("Player/Moves", "."), "Player");
        assert_eq!(from_root("Moves", ""), ".");
        assert_eq!(from_root("Player/Moves", "../HUD"), "HUD");
    }
