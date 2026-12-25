use super::*;

fn followed(dir: &Path) -> (Board, PathBuf) {
    let mut b = Board::fresh();
    b.new_card(0, 0, "first", 0, None);
    b.commit_now();
    let path = dir.join("live.kboard");
    b.go_live(0, &path, vec![]);
    b.commit_now();
    b.live_step(0);
    (b, path)
}

fn in_file(path: &Path) -> usize {
    let mut b = Board::fresh();
    b.import(&crate::project::load_doc(path).unwrap());
    b.doc.boards[1].cards().count()
}

#[test]
fn undo_reaches_the_live_file() {
    let dir = tempfile::tempdir().unwrap();
    let (mut b, path) = followed(dir.path());
    assert_eq!(in_file(&path), 1);
    b.new_card(0, 0, "second", 0, None);
    b.commit_now();
    b.live_step(0);
    assert_eq!(in_file(&path), 2);
    b.step_board(false);
    b.live_step(0);
    assert_eq!((b.doc.boards[0].cards().count(), in_file(&path)), (1, 1), "the file does not bring the card back");
}

#[test]
fn undo_does_not_bring_a_live_file_back() {
    let dir = tempfile::tempdir().unwrap();
    let (mut b, _) = followed(dir.path());
    b.new_card(0, 0, "second", 0, None);
    b.commit_now();
    b.stop_live(0);
    b.new_card(0, 0, "third", 0, None);
    for cards in [2, 1, 0] {
        b.step_board(false);
        assert_eq!((b.doc.boards[0].cards().count(), b.doc.boards[0].link.as_str()), (cards, ""));
    }
    b.step_board(true);
    assert_eq!((b.doc.boards[0].cards().count(), b.doc.boards[0].link.as_str()), (1, ""));
}

#[test]
fn a_board_that_comes_back_has_its_live_file_only_when_it_was_not_stopped() {
    let dir = tempfile::tempdir().unwrap();
    for stopped in [false, true] {
        let mut b = Board::fresh();
        b.run("board");
        b.go_live(1, &dir.path().join("live.kboard"), vec![]);
        b.commit_now();
        if stopped {
            b.stop_live(1);
        }
        b.step_board(false);
        assert_eq!(b.doc.boards.len(), 1);
        b.step_board(true);
        assert_eq!(b.doc.boards[1].link.is_empty(), stopped);
    }
}

#[test]
fn a_file_that_cannot_be_read_is_not_written_over() {
    let dir = tempfile::tempdir().unwrap();
    let (mut b, path) = followed(dir.path());
    std::fs::write(&path, b"half a file").unwrap();
    std::fs::File::options().write(true).open(&path).unwrap().set_modified(SystemTime::now() + Duration::from_secs(60)).unwrap();
    b.new_card(0, 0, "second", 0, None);
    for _ in 0..2 {
        b.live_step(0);
    }
    assert_eq!(std::fs::read(&path).unwrap(), b"half a file");
    assert_eq!(b.doc.boards[0].cards().count(), 2);
    assert_eq!(b.live.told.len(), 1);
}

#[test]
fn only_files_chosen_here_are_followed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("other.kboard");
    let mut b = Board::fresh();
    b.doc.boards[0].link = path.to_string_lossy().to_string();
    b.live_sync(&egui::Context::default());
    assert!(!path.exists());
    let entries = b.entries_of(&[0], true).into_iter().collect();
    let mut c = Board::fresh();
    c.import(&entries);
    assert!(c.doc.boards[1].link.is_empty());
}
