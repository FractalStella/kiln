use super::*;

#[test]
fn a_scene_is_not_offered_inside_itself() {
    let dir: PathBuf = std::env::temp_dir().join(format!("kiln-without-loops-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let holds = |other: &str| format!("[ext_resource type=\"PackedScene\" path=\"res://{other}\" id=\"1\"]\n");
    std::fs::write(dir.join("main.tscn"), "").unwrap();
    std::fs::write(dir.join("wraps.tscn"), holds("main.tscn")).unwrap();
    std::fs::write(dir.join("outer.tscn"), holds("wraps.tscn")).unwrap();
    std::fs::write(dir.join("coin.tscn"), "").unwrap();
    let all = ["coin", "main", "outer", "wraps"].map(|n| format!("res://{n}.tscn")).to_vec();
    assert_eq!(without_loops(&dir, "res://main.tscn", all.clone()), vec!["res://coin.tscn".to_string()]);
    assert_eq!(without_loops(&dir, "", all.clone()), all);
    let _ = std::fs::remove_dir_all(&dir);
}
