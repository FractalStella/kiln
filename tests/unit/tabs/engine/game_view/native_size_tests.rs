    use super::*;

    #[test]
    fn the_game_runs_at_the_size_the_project_asks_for() {
        let dir = std::env::temp_dir().join(format!("kiln-native-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(native_game_size(&dir), (1152, 648));
        std::fs::write(dir.join("project.godot"), "[display]\n\nwindow/size/viewport_width=640\nwindow/size/viewport_height=360\nwindow/size/window_width_override=1280\nwindow/size/window_height_override=720\n").unwrap();
        assert_eq!(native_game_size(&dir), (1280, 720));
        std::fs::write(dir.join("project.godot"), "[display]\n\nwindow/size/viewport_width=320\nwindow/size/viewport_height=180\n").unwrap();
        assert_eq!(native_game_size(&dir), (320, 180));
    }
