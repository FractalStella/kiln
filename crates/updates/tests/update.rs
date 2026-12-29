//! Tests of changing to a new Kiln and back. The new Kiln in them is this test program itself, started with the name of
//! one of the ignored tests at the end.

mod common;

use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use common::serve;
use kiln_base::text::sha256_hex;
use kiln_downloads::get::{Error, Progress, Source};
use kiln_downloads::tools::Tool;
use kiln_updates::update::{Kiln, Start, Update};
use semver::Version;

/// More than enough for a program to start.
const LONG: Duration = Duration::from_secs(60);

/// The Kiln at this place. Its folder holds all it has.
fn kiln(program: PathBuf, version: u64) -> Kiln {
    let folder = program.parent().unwrap();
    Kiln { version: Version::new(0, version, 0), tools: folder.join("tools"), settings: folder.join("settings"), program }
}

/// An old Kiln in a folder of its own.
struct Old {
    folder: tempfile::TempDir,
    kiln: Kiln,
    /// On Linux, a program that starts at this moment can hold on to a file that another test writes. So one at a time.
    _alone: MutexGuard<'static, ()>,
}

impl Old {
    fn new() -> Old {
        static ALONE: Mutex<()> = Mutex::new(());
        let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
        let folder = tempfile::tempdir().unwrap();
        let kiln = kiln(folder.path().join("kiln.exe"), 1);
        fs::write(&kiln.program, "the old Kiln").unwrap();
        fs::create_dir_all(folder.path().join("settings/favourites")).unwrap();
        fs::write(folder.path().join("settings/prefs.json"), "old settings").unwrap();
        fs::write(folder.path().join("settings/favourites/a.json"), "old stars").unwrap();
        Old { folder, kiln, _alone }
    }

    /// Prepares an update to this program.
    fn prepare(&self, program: Vec<u8>) {
        self.kiln.prepare(&update(program), &Progress::default()).unwrap();
    }

    /// Starts the old Kiln, with a new one that does what this ignored test does.
    fn start(&self, new: &str, patience: Duration) -> Start {
        self.kiln.at_start(&arguments(new), patience)
    }

    fn read(&self, file: &str) -> Option<String> {
        fs::read(self.folder.path().join(file)).ok().map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
    }

    /// Checks that nothing of the update is left, and that the old Kiln is as it was.
    fn check_unchanged(&self) {
        assert_eq!(self.read("kiln.exe").unwrap(), "the old Kiln");
        assert_eq!((self.read("settings/prefs.json").unwrap().as_str(), self.read("settings/later.json")), ("old settings", None));
        assert_eq!(self.read("settings/favourites/a.json").unwrap(), "old stars");
        assert_eq!((names(&self.update_folder()), self.kiln.ready()), (vec!["lock".into()], None));
        assert!(!self.folder.path().join("kiln.exe.old").exists());
    }

    fn update_folder(&self) -> PathBuf {
        self.folder.path().join(".kiln.exe-update")
    }

    /// Writes how far an update from 1 to 2 is.
    fn note(&self, trying: bool) {
        let note = serde_json::json!({
            "from": "0.1.0", "to": "0.2.0", "sha256": "", "settings": self.kiln.settings, "trying": trying,
        });
        fs::create_dir_all(self.update_folder()).unwrap();
        fs::write(self.update_folder().join("note.json"), note.to_string()).unwrap();
    }

    /// Keeps the settings, as an update does before the programs change places.
    fn keep_settings(&self) {
        kiln_base::files::copy_folder(&self.kiln.settings, &self.update_folder().join("settings"), |_| false).unwrap();
    }
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(folder).unwrap().map(|file| file.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

/// This test program.
fn itself() -> Vec<u8> {
    fs::read(env::current_exe().unwrap()).unwrap()
}

/// What makes this test program run one ignored test.
fn arguments(test: &str) -> Vec<OsString> {
    ["--ignored", "--exact", test].map(OsString::from).to_vec()
}

fn source(bytes: Vec<u8>) -> Source {
    Source { sha256: Some(sha256_hex(&bytes)), most: bytes.len() as u64 + 1, url: serve(bytes) }
}

fn update(program: Vec<u8>) -> Update {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    zip.start_file("bake.py", zip::write::SimpleFileOptions::default()).unwrap();
    let scripts = Tool {
        name: "scripts".into(),
        version: "2".into(),
        source: source(zip.finish().unwrap().into_inner()),
        program: "bake.py".into(),
        unused: vec![],
        trial: None,
    };
    Update { version: Version::new(0, 2, 0), program: source(program), tools: vec![scripts] }
}

#[test]
fn a_new_kiln_that_opens_stays() {
    let old = Old::new();
    assert_eq!(old.start("opens", LONG), Start::Open, "nothing is ready");
    let progress = Progress::default();
    old.kiln.prepare(&update(itself()), &progress).unwrap();
    assert!(progress.fraction().unwrap() > 0.99 && old.kiln.ready() == Some(Version::new(0, 2, 0)));
    assert_eq!(old.read("kiln.exe").unwrap(), "the old Kiln", "nothing changes while the user works");
    assert!(old.read("tools/scripts/2/bake.py").is_some());

    assert_eq!(old.start("opens", LONG), Start::Leave);
    assert!(fs::read(&old.kiln.program).unwrap() == itself());
    assert_eq!(old.read("settings/prefs.json").unwrap(), "new settings");
    assert_eq!(names(&old.update_folder()), ["lock"]);
    assert!(!old.folder.path().join("kiln.exe.old").exists());
}

#[test]
fn the_old_kiln_comes_back_when_the_new_one_does_not_open() {
    let old = Old::new();
    for (new, patience, why) in [("breaks", LONG, "ended before"), ("hangs", Duration::from_secs(10), "did not open its window")] {
        old.prepare(itself());
        let start = old.start(new, patience);
        assert!(matches!(&start, Start::NotUpdated(said) if said.contains(why)), "{start:?}");
        assert_eq!(old.read("ran").as_deref(), Some(new), "it did start");
        old.check_unchanged();
        assert_eq!(old.start(new, patience), Start::Open, "it is not tried again");
    }
    old.prepare(b"not a program".to_vec());
    assert!(matches!(old.start("opens", LONG), Start::NotUpdated(_)));
    old.check_unchanged();
}

#[test]
fn a_download_that_changed_on_the_disk_is_not_used() {
    let old = Old::new();
    old.prepare(itself());
    fs::write(old.update_folder().join("new"), "half").unwrap();
    assert_eq!(old.start("opens", LONG), Start::NotUpdated(Error::Damaged.to_string()));
    old.check_unchanged();
}

#[test]
fn nothing_is_ready_until_all_of_it_is_here() {
    let old = Old::new();
    old.prepare(itself());
    let mut without_scripts = update(itself());
    without_scripts.tools[0].version = "3".into();
    without_scripts.tools[0].source.url = "http://127.0.0.1:1/".into();
    assert!(old.kiln.prepare(&without_scripts, &Progress::default()).is_err());
    assert_eq!((old.start("opens", LONG), old.kiln.ready()), (Start::Open, None));
    old.check_unchanged();

    let mut unchecked = update(itself());
    unchecked.program.sha256 = None;
    assert!(old.kiln.prepare(&unchecked, &Progress::default()).is_err());
}

#[test]
fn an_update_that_was_cut_off_is_taken_back() {
    let old = Old::new();
    // The computer went off right before the programs changed places, and right after.
    for changed in [false, true] {
        old.note(true);
        old.keep_settings();
        fs::write(old.folder.path().join("settings/prefs.json"), "new settings").unwrap();
        fs::write(old.folder.path().join("settings/later.json"), "new settings").unwrap();
        fs::write(old.folder.path().join("settings/favourites/a.json"), "new stars").unwrap();
        if changed {
            fs::rename(&old.kiln.program, old.folder.path().join("kiln.exe.old")).unwrap();
            fs::write(&old.kiln.program, "the new Kiln").unwrap();
        }
        assert!(matches!(old.start("opens", LONG), Start::NotUpdated(why) if why.contains("stopped during the update")));
        old.check_unchanged();
    }
}

#[test]
fn a_finished_kiln_that_fails_gives_the_beta_its_own_settings_back() {
    let old = Old::new();
    old.note(true);
    old.keep_settings();
    fs::write(old.folder.path().join("settings/prefs.json"), "new settings").unwrap();
    let others = old.folder.path().join("other");
    fs::create_dir_all(&others).unwrap();
    fs::write(others.join("prefs.json"), "of the finished one").unwrap();
    // The new one runs, and keeps its settings elsewhere.
    fs::write(old.folder.path().join("kiln.exe.old"), "the old Kiln").unwrap();
    let new = Kiln { settings: others, ..kiln(old.kiln.program.clone(), 2) };
    assert!(matches!(new.at_start(&[], LONG), Start::NotUpdated(_)), "the old one is no real program");
    assert_eq!(old.read("other/prefs.json").unwrap(), "of the finished one");
    old.check_unchanged();
}

#[test]
fn a_new_download_first_puts_the_old_kiln_back() {
    let old = Old::new();
    old.note(true);
    old.keep_settings();
    fs::rename(&old.kiln.program, old.folder.path().join("kiln.exe.old")).unwrap();
    fs::write(&old.kiln.program, "the new Kiln").unwrap();
    old.prepare(itself());
    assert_eq!(old.read("kiln.exe").unwrap(), "the old Kiln");
}

#[test]
fn the_new_kiln_takes_an_update_back_when_nobody_watches_it() {
    let old = Old::new();
    old.note(true);
    old.keep_settings();
    // The old one is this test program, so that it can start.
    fs::write(old.folder.path().join("kiln.exe.old"), itself()).unwrap();
    #[cfg(unix)]
    {
        let runs = std::os::unix::fs::PermissionsExt::from_mode(0o755);
        fs::set_permissions(old.folder.path().join("kiln.exe.old"), runs).unwrap();
    }
    fs::write(&old.kiln.program, "the new Kiln").unwrap();
    let new = kiln(old.kiln.program.clone(), 2);
    assert_eq!(new.at_start(&arguments("breaks"), LONG), Start::Leave);
    let since = Instant::now();
    while old.read("ran").as_deref() != Some("breaks") && since.elapsed() < LONG {
        thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(old.read("ran").as_deref(), Some("breaks"), "the old one starts");
    assert!(fs::read(&old.kiln.program).unwrap() == itself());
}

#[test]
fn a_version_that_was_installed_by_hand_stays() {
    let old = Old::new();
    for (version, trying) in [(2, false), (3, false), (3, true)] {
        old.note(trying);
        let by_hand = kiln(old.kiln.program.clone(), version);
        assert_eq!(by_hand.at_start(&[], LONG), Start::Open);
        old.check_unchanged();
    }
}

#[test]
fn only_one_kiln_at_a_time_updates() {
    let old = Old::new();
    old.note(true);
    let lock = fs::File::create(old.update_folder().join("lock")).unwrap();
    lock.lock().unwrap();
    assert_eq!(old.start("opens", LONG), Start::Leave, "another one is about to open");
    assert!(old.kiln.prepare(&update(itself()), &Progress::default()).is_err());
    fs::remove_file(old.update_folder().join("note.json")).unwrap();
    assert_eq!(old.start("opens", LONG), Start::Open, "another one is downloading");
}

/// What every new Kiln does first: it starts, changes the settings, and tells which one it is.
fn new_kiln(name: &str) -> Kiln {
    let new = kiln(env::current_exe().unwrap(), 2);
    let folder = new.program.parent().unwrap();
    // `cargo test -- --ignored` runs these by themselves, where there is no update.
    if new.settings.exists() {
        fs::write(folder.join("ran"), name).unwrap();
        if new.at_start(&[], LONG) == Start::Open {
            ["prefs.json", "later.json"].iter().for_each(|file| fs::write(new.settings.join(file), "new settings").unwrap());
        }
    }
    new
}

#[test]
#[ignore = "a new Kiln for the other tests: it opens"]
fn opens() {
    new_kiln("opens").started();
}

#[test]
#[ignore = "a new Kiln for the other tests: it ends too early"]
fn breaks() {
    new_kiln("breaks");
}

#[test]
#[ignore = "a new Kiln for the other tests: its window never opens"]
fn hangs() {
    if new_kiln("hangs").settings.exists() {
        thread::sleep(LONG);
    }
}
