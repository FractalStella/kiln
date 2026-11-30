    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir: PathBuf = std::env::temp_dir().join(format!("kiln-start-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("scenes")).unwrap();
        dir
    }

    #[test]
    fn the_type_comes_from_the_main_scene_root() {
        for (class, expected) in [("Node3D", "3D"), ("Node2D", "2D"), ("Control", "2D"), ("Node", "")] {
            let dir: PathBuf = temp(class);
            std::fs::write(dir.join("project.godot"), "config_version=5\n[application]\nrun/main_scene=\"res://scenes/main.tscn\"\n").unwrap();
            std::fs::write(dir.join("scenes/main.tscn"), format!("[gd_scene format=3]\n\n[node name=\"Main\" type=\"{class}\"]\n\n[node name=\"Kid\" type=\"Node3D\" parent=\".\"]\n")).unwrap();
            assert_eq!(project_kind(&dir), expected, "{class}");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn a_project_without_a_main_scene_has_no_type() {
        let dir: PathBuf = temp("none");
        std::fs::write(dir.join("project.godot"), "config_version=5\n").unwrap();
        assert_eq!(project_kind(&dir), "");
        assert_eq!(project_kind(&dir.join("missing")), "");
        let _ = std::fs::remove_dir_all(&dir);
    }
