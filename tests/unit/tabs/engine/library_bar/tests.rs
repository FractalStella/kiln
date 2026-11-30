    use super::*;

    #[test]
    fn users_are_found_by_resource_path() {
        let dir = std::env::temp_dir().join(format!("kiln_uses_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let scene = dir.join("player.tscn");
        std::fs::write(&scene, "[ext_resource path=\"res://hero.png\"]").unwrap();
        let files = vec![(scene, 0, false)];
        assert_eq!(users_of(&files, &dir.join("hero.png"), "res://hero.png"), vec!["player".to_string()]);
        assert!(users_of(&files, &dir.join("other.png"), "res://other.png").is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
