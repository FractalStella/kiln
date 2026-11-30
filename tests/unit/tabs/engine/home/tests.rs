    use super::*;

    fn project(name: &str, config: &str) -> PathBuf {
        let dir: PathBuf = std::env::temp_dir().join(format!("kiln-home-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("project.godot"), config).unwrap();
        dir
    }

    #[test]
    fn the_window_size_and_main_scene_come_from_the_project_file() {
        let dir: PathBuf = project("cfg", "config_version=5\n[application]\nrun/main_scene=\"res://scenes/main.tscn\"\n[display]\nwindow/size/viewport_width=1280\nwindow/size/viewport_height=720\n");
        assert_eq!(window_size(&dir), Some((1280, 720)));
        assert_eq!(main_scene(&dir).as_deref(), Some("res://scenes/main.tscn"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_project_without_those_keys_gives_none() {
        let dir: PathBuf = project("bare", "config_version=5\n");
        assert_eq!(window_size(&dir), None);
        assert_eq!(main_scene(&dir), None);
        assert_eq!(window_size(&dir.join("missing")), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scripts_are_newest_first_and_addons_are_left_out() {
        let dir: PathBuf = project("scripts", "");
        std::fs::create_dir_all(dir.join("addons/kit")).unwrap();
        let old: PathBuf = dir.join("old.gd");
        let new: PathBuf = dir.join("new.kn");
        let kit: PathBuf = dir.join("addons/kit/save.gd");
        for file in [&old, &new, &kit] { std::fs::write(file, "x").unwrap(); }
        std::fs::File::options().write(true).open(&old).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(600)).unwrap();
        let files: Vec<(PathBuf, usize, bool)> = vec![(old.clone(), 0, false), (new.clone(), 0, false), (kit, 0, false), (dir.join("addons"), 0, true), (dir.join("scene.tscn"), 0, false)];
        let found: Vec<PathBuf> = script_files(&files).into_iter().map(|(_, path)| path).collect();
        assert_eq!(found, vec![new, old]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_started_markers_live_under_the_kiln_folder() {
        assert_eq!(started_marker(Path::new("/g"), "played"), PathBuf::from("/g/kiln/played"));
    }
