use super::*;

#[test]
fn unsaved_text_comes_back_after_a_crash() {
    let dir = tempfile::tempdir().unwrap();
    let (kept, gone) = (dir.path().join("hero.ember"), dir.path().join("gone.ember"));
    std::fs::write(&kept, "class Hero : Node\n").unwrap();
    let mut code = Code::new();
    code.bring_back(vec![(kept.clone(), "class Hero : Node2D\n".into()), (gone.clone(), "class Gone : Node\n".into())]);
    let unsaved: Vec<&Path> = code.docs.iter().filter(|d| d.dirty()).map(|d| d.path.as_path()).collect();
    assert_eq!(unsaved, [kept.as_path(), gone.as_path()]);
    assert_eq!(std::fs::read_to_string(&kept).unwrap(), "class Hero : Node\n", "the file waits for a save");
    code.save(0).unwrap();
    assert_eq!(std::fs::read_to_string(&kept).unwrap(), "class Hero : Node2D\n");
}
