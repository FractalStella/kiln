use super::*;

fn temp(name: &str) -> PathBuf {
    let dir: PathBuf = std::env::temp_dir().join(format!("kiln-start-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("scenes")).unwrap();
    dir
}

#[test]
fn the_type_comes_from_the_scenes_root() {
    for (class, expected) in [("Node3D", "3D"), ("Node2D", "2D"), ("Control", "2D"), ("Node", "")] {
        let dir: PathBuf = temp(class);
        std::fs::write(
            dir.join("scenes/main.tscn"),
            format!("[gd_scene format=3]\n\n[node name=\"Main\" type=\"{class}\"]\n\n[node name=\"Kid\" type=\"Node3D\" parent=\".\"]\n"),
        )
        .unwrap();
        assert_eq!(scene_kind(&dir, "res://scenes/main.tscn"), expected, "{class}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_missing_scene_has_no_type() {
    let dir: PathBuf = temp("none");
    assert_eq!(scene_kind(&dir, "res://scenes/main.tscn"), "");
    let _ = std::fs::remove_dir_all(&dir);
}
