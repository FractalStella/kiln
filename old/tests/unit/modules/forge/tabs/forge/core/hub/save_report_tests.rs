#[test]
fn a_forge_data_save_that_fails_says_so() {
    let dir = std::env::temp_dir().join(format!("kiln-hubsave-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("cast.json")).unwrap();
    assert!(format!("{:#}", super::write_json(&dir.join("cast.json"), &serde_json::json!([])).unwrap_err()).contains("Could not save"));
    assert!(super::write_json(&dir.join("moments.json"), &serde_json::json!([1])).is_ok() && dir.join("moments.json").is_file());
    let _ = std::fs::remove_dir_all(&dir);
}
