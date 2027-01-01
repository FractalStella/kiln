//! Safety copies: what is there after a crash, also when that came in the middle of a copy.
use kiln_documents::document::Document;
use kiln_documents::entries::Entries;
use kiln_nodes::id::Id;
use kiln_window::copies::{Copies, Left, Unsaved, left_in};
use kiln_window::open::{Mark, Marks};
use std::fs;
use std::io::Error;
use std::path::Path;
use std::sync::LazyLock;
use std::sync::mpsc::channel;
use std::time::Duration;

fn document(text: &str) -> Document {
    let mut entries = Entries::default();
    entries.add("text", text.into());
    Document { kind: "draw".into(), kiln_version: "1.0.0".parse().unwrap(), entries }
}

/// An id that is the same each time.
fn id_of(number: u64) -> Id {
    static IDS: LazyLock<[Id; 3]> = LazyLock::new(|| [(); 3].map(|()| Id::random()));
    IDS[number as usize]
}

fn unsaved(id: u64, changes: u64, text: &'static str) -> Unsaved {
    let work = Box::new(move || if text == "broken" { Err(Error::other("no")) } else { Ok(document(text)) });
    let changes = Marks::from([(Mark::Board(id_of(id)), changes)]);
    Unsaved { id: id_of(id), changes, kind: "draw".into(), name: format!("{id}.kdraw"), file: None, work }
}

/// Copies and waits. The answer is what could not be copied.
fn keep(copies: &mut Copies, works: Vec<Unsaved>) -> std::io::Result<Vec<String>> {
    assert!(copies.keep(works, Some(Path::new("/moss")), || ()));
    loop {
        if let Some(done) = copies.finished() {
            return done;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// The names and the texts of what was left.
fn texts(left: &Left) -> Vec<(String, String)> {
    let text = |work| String::from_utf8(left.read(work).unwrap().entries.bytes("text").unwrap().to_vec()).unwrap();
    left.works.iter().map(|work| (work.name.clone(), text(work))).collect()
}

/// As a crash does: the lock goes, the files stay.
fn crash(copies: Copies) {
    drop(copies);
}

#[test]
fn a_crash_leaves_the_last_copies_and_a_running_kiln_is_left_alone() {
    let at = tempfile::tempdir().unwrap();
    let mut copies = Copies::begin(at.path()).unwrap();
    let _other = Copies::begin(at.path()).unwrap();
    assert!(keep(&mut copies, vec![unsaved(1, 1, "one"), unsaved(2, 1, "two")]).unwrap().is_empty());
    assert!(keep(&mut copies, vec![unsaved(1, 2, "one more"), unsaved(2, 1, "not asked again")]).unwrap().is_empty());
    assert!(left_in(at.path()).is_empty(), "both still run");
    crash(copies);
    let left = left_in(at.path());
    assert_eq!(left.len(), 1);
    assert_eq!(texts(&left[0]), [("1.kdraw".into(), "one more".into()), ("2.kdraw".into(), "two".into())]);
    assert_eq!(left[0].project.as_deref(), Some(Path::new("/moss")));
    assert!(left_in(at.path()).is_empty(), "two Kilns never offer the same");
    left.into_iter().for_each(Left::forget);
    assert!(left_in(at.path()).is_empty());
}

#[test]
fn a_crash_in_the_middle_of_a_copy_leaves_the_one_before() {
    let at = tempfile::tempdir().unwrap();
    let mut copies = Copies::begin(at.path()).unwrap();
    keep(&mut copies, vec![unsaved(1, 1, "one"), unsaved(2, 1, "two")]).unwrap();
    // The first is written, and then it stands still, as when the power goes.
    let (_go, wait) = channel::<()>();
    let (reached, is_reached) = channel();
    let stuck = Unsaved {
        work: Box::new(move || {
            reached.send(()).unwrap();
            let _ = wait.recv();
            Err(Error::other("never"))
        }),
        ..unsaved(2, 2, "")
    };
    assert!(copies.keep(vec![unsaved(1, 2, "one more"), stuck], None, || ()));
    is_reached.recv().unwrap();
    assert!(!copies.keep(vec![], None, || ()), "the last one is not finished");
    // The files as they are at that moment.
    let after = tempfile::tempdir().unwrap();
    kiln_base::files::copy_folder(at.path(), after.path(), |_| false).unwrap();
    let left = left_in(after.path());
    assert_eq!(texts(&left[0]), [("1.kdraw".into(), "one".into()), ("2.kdraw".into(), "two".into())]);
}

#[test]
fn what_cannot_be_copied_is_said_and_keeps_its_older_copy() {
    let at = tempfile::tempdir().unwrap();
    let mut copies = Copies::begin(at.path()).unwrap();
    keep(&mut copies, vec![unsaved(1, 1, "one")]).unwrap();
    let failed = keep(&mut copies, vec![unsaved(1, 2, "broken"), unsaved(2, 1, "two")]).unwrap();
    assert_eq!(failed, ["1.kdraw: no"]);
    crash(copies);
    assert_eq!(texts(&left_in(at.path())[0]), [("1.kdraw".into(), "one".into()), ("2.kdraw".into(), "two".into())]);
}

#[test]
fn saved_work_leaves_nothing() {
    let at = tempfile::tempdir().unwrap();
    let mut copies = Copies::begin(at.path()).unwrap();
    keep(&mut copies, vec![unsaved(1, 1, "one")]).unwrap();
    keep(&mut copies, vec![]).unwrap();
    crash(copies);
    assert!(left_in(at.path()).is_empty());
    assert_eq!(fs::read_dir(at.path()).unwrap().count(), 0, "empty ones are tidied away");
    let mut copies = Copies::begin(at.path()).unwrap();
    keep(&mut copies, vec![unsaved(1, 1, "one")]).unwrap();
    copies.end();
    assert_eq!(fs::read_dir(at.path()).unwrap().count(), 0);
}

#[test]
fn a_list_that_cannot_be_read_is_not_deleted() {
    let at = tempfile::tempdir().unwrap();
    fs::create_dir(at.path().join("7")).unwrap();
    fs::write(at.path().join("7.lock"), "").unwrap();
    fs::write(at.path().join("7/list.json"), "{ of another version").unwrap();
    assert!(left_in(at.path()).is_empty());
    assert!(at.path().join("7/list.json").exists());
}
