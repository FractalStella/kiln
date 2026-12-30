use super::*;

impl Board {
    /// One look at the file of board `k`, from start to end.
    fn live_step(&mut self, k: usize) {
        let found = self.job(k).run();
        self.found(self.doc.boards[k].link.clone(), found);
    }
}

/// Another program writes the file, a minute from now so that its time is another one.
fn write(path: &Path, bytes: &[u8]) {
    std::fs::write(path, bytes).unwrap();
    std::fs::File::options().write(true).open(path).unwrap().set_modified(SystemTime::now() + Duration::from_secs(60)).unwrap();
}

fn followed(dir: &Path) -> (Board, PathBuf) {
    let mut b = Board::fresh();
    b.new_card(0, 0, "first", 0, None);
    b.commit_now();
    let path = dir.join("live.kboard");
    b.go_live(0, &path, None);
    b.commit_now();
    b.live_step(0);
    (b, path)
}

fn in_file(path: &Path) -> usize {
    let mut b = Board::fresh();
    b.import(files::read_file(path, &b.imgs).unwrap().1);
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
fn a_file_without_the_field_does_not_show_hidden_cards() {
    let dir = tempfile::tempdir().unwrap();
    let (mut b, path) = followed(dir.path());
    let mut other = b.doc.boards[0].clone();
    other.name = "Theirs".into();
    let id = other.columns[0].cards[0].id;
    b.hide_cards(0, &[id], true);
    crate::project::save_doc(&path, &files::own_file(other, 0, &HashMap::new())).unwrap();
    std::fs::File::options().write(true).open(&path).unwrap().set_modified(SystemTime::now() + Duration::from_secs(60)).unwrap();
    b.live_step(0);
    assert_eq!((b.doc.boards[0].name.as_str(), b.doc.boards[0].columns[0].cards[0].hidden), ("Theirs", true));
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
        b.go_live(1, &dir.path().join("live.kboard"), None);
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
    write(&path, b"half a file");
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
    let entries = b.all_entries().into_iter().collect();
    let mut c = Board::fresh();
    c.import(files::read_boards(&entries, &c.imgs).unwrap());
    assert!(c.doc.boards[1].link.is_empty());
}

#[test]
fn what_another_program_writes_comes_in_beside_the_window() {
    let dir = tempfile::tempdir().unwrap();
    let (mut b, path) = followed(dir.path());
    let mut other = Board::fresh();
    for title in ["one", "two", "three"] {
        other.new_card(0, 0, title, 0, None);
    }
    let theirs = dir.path().join("theirs.kboard");
    crate::project::save_doc(&theirs, &files::own_file(other.doc.boards[0].clone(), 0, &other.imgs)).unwrap();
    write(&path, &std::fs::read(theirs).unwrap());
    let ctx = egui::Context::default();
    let link = b.doc.boards[0].link.clone();
    b.live_sync(&ctx);
    assert!(b.live.looks.contains_key(&link), "a look only starts here: nothing waits for the file");
    for _ in 0..500 {
        std::thread::sleep(Duration::from_millis(10));
        b.live_sync(&ctx);
        if b.doc.boards[0].cards().count() == 3 {
            break;
        }
    }
    assert_eq!((b.doc.boards[0].cards().count(), b.doc.boards[0].link.as_str()), (3, link.as_str()));
    b.step_board(false);
    assert_eq!(b.doc.boards[0].cards().count(), 1, "undo brings back what the file replaced");
}

#[test]
fn a_look_from_before_the_file_was_stopped_does_not_count() {
    let dir = tempfile::tempdir().unwrap();
    let (mut b, path) = followed(dir.path());
    write(&path, b"not a board");
    b.look(0);
    b.stop_live(0);
    // Chosen again for the board, which is now written over whatever the file holds.
    b.go_live(0, &path, None);
    while !b.live.looks.is_empty() {
        std::thread::sleep(Duration::from_millis(5));
        assert!(!b.take_looks());
    }
    assert!(b.live.told.is_empty());
    b.live_step(0);
    assert_eq!(in_file(&path), 1);
}

#[test]
fn a_file_is_the_live_file_of_one_board() {
    let dir = tempfile::tempdir().unwrap();
    let (mut b, path) = followed(dir.path());
    b.import(files::read_file(&path, &b.imgs).unwrap().1);
    b.active = 1;
    assert!(b.show_live(&path) && b.active == 0, "opening it again shows the board that has it");
    b.go_live(1, &path, None);
    let links: Vec<_> = b.doc.boards.iter().map(|bd| bd.link.as_str()).collect();
    assert_eq!(links, ["", path.to_str().unwrap()]);
}
