use super::*;

#[test]
fn poses_saved_by_an_older_kiln_are_read() {
    let folder = std::env::temp_dir().join(format!("kiln-saved-poses-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    assert!(read(&folder).is_empty());
    std::fs::write(folder.join("library.json"), r#"{"wave": [[1.0, 2.0, 3.0]]}"#).unwrap();
    assert_eq!(read(&folder)["wave"], vec![[1.0, 2.0, 3.0]]);
    let _ = std::fs::remove_dir_all(&folder);
}
