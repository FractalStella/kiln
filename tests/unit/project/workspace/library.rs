use super::*;

#[test]
fn a_project_library_starts_as_a_copy_and_then_stays_its_own() {
    let root = std::env::temp_dir().join(format!("kiln-library-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (shared, one, two) = (root.join("shared"), root.join("one"), root.join("two"));
    std::fs::create_dir_all(shared.join("inner")).unwrap();
    std::fs::write(shared.join("inner/brush.json"), "a").unwrap();
    let mine = library_for(&one, &shared, "brushes");
    assert_eq!(std::fs::read_to_string(mine.join("inner/brush.json")).unwrap(), "a");
    std::fs::write(mine.join("inner/brush.json"), "changed").unwrap();
    assert_eq!(library_for(&one, &shared, "brushes"), mine);
    assert_eq!(std::fs::read_to_string(mine.join("inner/brush.json")).unwrap(), "changed");
    let other = library_for(&two, &shared, "brushes");
    assert_eq!(std::fs::read_to_string(other.join("inner/brush.json")).unwrap(), "a");
    let _ = std::fs::remove_dir_all(&root);
}
