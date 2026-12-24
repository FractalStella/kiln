use super::*;

fn project(name: &str, config: &str) -> PathBuf {
    let dir: PathBuf = std::env::temp_dir().join(format!("kiln-home-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("game.kgame"), config).unwrap();
    dir
}

#[test]
fn the_main_scene_comes_from_the_project_file() {
    let dir: PathBuf = project(
        "cfg",
        "config_version=5\n[application]\nrun/main_scene=\"res://scenes/main.tscn\"\n[display]\nwindow/size/viewport_width=1280\nwindow/size/viewport_height=720\n",
    );
    assert_eq!(main_scene(&dir).as_deref(), Some("res://scenes/main.tscn"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_project_without_those_keys_gives_none() {
    let dir: PathBuf = project("bare", "config_version=5\n");
    assert_eq!(main_scene(&dir), None);
    assert_eq!(main_scene(&dir.join("missing")), None);
    let _ = std::fs::remove_dir_all(&dir);
}
