use super::*;

#[test]
fn an_autosave_under_our_own_process_number_is_offered_and_never_written_over() {
    let data = tempfile::tempdir().unwrap();
    let dir = data.path().join("autosave");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("{}.kiln", std::process::id())), "work of a Kiln that crashed").unwrap();
    let (session, found) = Session::start(data.path());
    let session = session.unwrap();
    assert!(!session.own.exists(), "our autosave starts empty");
    assert_eq!(found.len(), 1);
    assert_eq!(std::fs::read(&found[0]).unwrap(), b"work of a Kiln that crashed");
}

#[test]
fn an_autosave_knows_whose_work_it_holds() {
    use super::saving::holds;
    assert!(holds("code/unsaved.json", "code"));
    assert!(holds("copy/paint~2/paint/doc.json", "paint"));
    assert!(!holds("shared.json", "code"));
    assert!(!holds("codex/doc.json", "code"));
}
