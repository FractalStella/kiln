use super::*;
use crate::modules::scripting::ToCode;

/// Code with `a.txt` in a tab; `b.txt` has none.
fn two_files() -> (Code, tempfile::TempDir, PathBuf, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (dir.path().join("a.txt"), dir.path().join("b.txt"));
    std::fs::write(&a, "old one\n").unwrap();
    std::fs::write(&b, "old two\r\n").unwrap();
    let mut code = Code::new();
    code.take_message(ToCode::Open { root: dir.path().to_path_buf(), file: Some(a.clone()), at: None });
    (code, dir, a, b)
}

fn rename_both(code: &mut Code, a: &Path, b: &Path) {
    let files = vec![code.change_file(a, "new one\n".into()).unwrap(), code.change_file(b, "new two\n".into()).unwrap()];
    code.changed_together(files);
}

#[test]
fn all_files_are_saved_and_undo_together() {
    let (mut code, _dir, a, b) = two_files();
    let on_disk = |file: &Path| std::fs::read_to_string(file).unwrap();
    rename_both(&mut code, &a, &b);
    assert_eq!((on_disk(&a), on_disk(&b)), ("new one\n".into(), "new two\r\n".into()));
    assert!(!code.step_together(true), "nothing to do again yet");
    assert!(code.step_together(false));
    assert_eq!((on_disk(&a), on_disk(&b)), ("old one\n".into(), "old two\r\n".into()));
    assert_eq!(code.docs[0].text, "old one\n");
    assert!(!code.step_together(false), "it is taken back only once");
    assert!(code.step_together(true));
    assert_eq!((on_disk(&a), on_disk(&b)), ("new one\n".into(), "new two\r\n".into()));
}

#[test]
fn later_edits_are_never_lost() {
    let (mut code, _dir, a, b) = two_files();
    rename_both(&mut code, &a, &b);
    std::fs::write(&b, "edited since\n").unwrap();
    assert!(code.step_together(false));
    assert_eq!(std::fs::read_to_string(&b).unwrap(), "edited since\n");
    assert!(code.step_together(true));
    code.docs[0].text.push_str("more\n");
    assert!(!code.step_together(false), "Undo is about the typing now");
    assert_eq!(code.docs[0].text, "new one\nmore\n");
}

#[test]
fn undo_also_works_beside_the_changed_files() {
    let (mut code, dir, a, b) = two_files();
    let other = dir.path().join("other.txt");
    std::fs::write(&other, "other\n").unwrap();
    code.take_message(ToCode::Open { root: dir.path().to_path_buf(), file: Some(other), at: None });
    rename_both(&mut code, &a, &b);
    assert!(code.step_together(false), "another file is open, with nothing written in it since");
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "old one\n");
    let open = code.cur;
    code.docs[open].text.push_str("more\n");
    assert!(!code.step_together(true), "Undo and Redo are about the typing now");
}
