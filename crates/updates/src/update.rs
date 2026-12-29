//! Changes Kiln to a new version, and back when the new one does not start.
//!
//! The old Kiln downloads and checks everything while the user works (`prepare`). The next time it starts, before its
//! window opens, it puts the new one in its place, starts it, and waits for the sign that its window is open (`at_start`).
//! The new one gives the sign (`started`). Without it, the old one comes back.
//!
//! The engine and the Blender scripts have a folder for each version, and each Kiln uses its own. So only the program
//! changes places, after what it needs has arrived.
//!
//! A note on the disk says how far this is, for when the computer goes off in the middle.

use std::env;
use std::ffi::OsString;
use std::fs::{self, File, TryLockError};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use kiln_base::files::{copy_folder, files_in, save_file, save_json};
use kiln_base::text::sha256_hex;
use kiln_downloads::get::{Error, Progress, Result, Source, get};
use kiln_downloads::place::{delete_old, has_old, swap, take_back};
use kiln_downloads::tools::Tool;
use kiln_system::programs::quiet_command;
use semver::Version;
use serde::{Deserialize, Serialize};

/// Tells the new Kiln that the old one is watching it.
const WATCHED: &str = "KILN_UPDATE_WATCHED";
/// The file that the Kiln at work holds.
const LOCK: &str = "lock";
/// How long between two looks for the sign.
const LOOK: Duration = Duration::from_millis(50);

/// The Kiln that runs.
#[derive(Clone, Debug)]
pub struct Kiln {
    pub version: Version,
    /// Its program. Ask the system only once, when Kiln starts: later, another Kiln can have changed the file.
    pub program: PathBuf,
    /// The folder for the engine, the scripts and all tools.
    pub tools: PathBuf,
    /// The folder with what the user chose. A newer Kiln may write it in its own way, so it comes back with the old one.
    pub settings: PathBuf,
}

/// A new version to change to.
#[derive(Clone, Debug)]
pub struct Update {
    pub version: Version,
    pub program: Source,
    /// What it needs beside the program: its scripts, and its engine if the user has one.
    pub tools: Vec<Tool>,
}

/// What Kiln does after `at_start`.
#[derive(Clone, Debug, PartialEq)]
pub enum Start {
    /// It opens its window.
    Open,
    /// It ends without a window, because another Kiln takes over.
    Leave,
    /// It opens its window and says why it was not updated.
    NotUpdated(String),
}

/// How far an update is.
#[derive(Clone, Serialize, Deserialize)]
struct Note {
    from: Version,
    to: Version,
    /// The checksum of the new program.
    sha256: String,
    /// The settings of the old one. The new one can have another folder for its own, when only one of them is a beta.
    settings: PathBuf,
    /// The new one is being put in its place and tried.
    trying: bool,
}

impl Kiln {
    /// Downloads and checks all of a new version. It changes nothing that this Kiln uses: the next start does.
    pub fn prepare(&self, update: &Update, progress: &Progress) -> Result<()> {
        let Some(sha256) = update.program.sha256.clone() else {
            return Err(Error::Failed("The new Kiln has no checksum, so it was not downloaded".into()));
        };
        fs::create_dir_all(self.folder())?;
        let _lock = self.lock().map_err(|e| match e {
            TryLockError::WouldBlock => Error::Failed("Another Kiln is being updated at this moment".into()),
            TryLockError::Error(e) => e.into(),
        })?;
        // Also when the last update could not be put back yet.
        self.put_back()?;
        let missing = || update.tools.iter().filter(|tool| tool.installed(&self.tools).is_none());
        progress.expect(update.program.most + missing().map(|tool| tool.source.most).sum::<u64>());
        get(&update.program, &self.new_program(), progress)?;
        #[cfg(unix)]
        fs::set_permissions(self.new_program(), std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
        for tool in missing() {
            tool.install(&self.tools, progress)?;
        }
        self.write(&Note {
            from: self.version.clone(),
            to: update.version.clone(),
            sha256,
            settings: self.settings.clone(),
            trying: false,
        })?;
        Ok(())
    }

    /// The version that is ready, for the button that restarts Kiln.
    pub fn ready(&self) -> Option<Version> {
        self.note().filter(|note| !note.trying && note.from == self.version).map(|note| note.to)
    }

    /// Call this first when Kiln starts, before its window. When a new version is ready, this puts it in place and starts
    /// it with `arguments`. It has `patience` to open its window.
    pub fn at_start(&self, arguments: &[OsString], patience: Duration) -> Start {
        let on_trial = self.note().is_some_and(|note| note.trying && note.to == self.version) && env::var_os(WATCHED).is_some();
        if on_trial || !self.folder().is_dir() {
            return Start::Open;
        }
        let _lock = match self.lock() {
            Ok(lock) => lock,
            // Another Kiln is changing at this moment, and its window is about to open. It can also be downloading: then
            // there is no note.
            Err(TryLockError::WouldBlock) if self.is_going() => return Start::Leave,
            Err(_) => return Start::Open,
        };
        let Some(note) = self.note().filter(|note| [&note.from, &note.to].contains(&&self.version)) else {
            // Nothing to do, or the user installed another version by hand.
            let _ = self.forget();
            return Start::Open;
        };
        if note.trying {
            return self.go_back(&note, arguments, "Kiln or the computer stopped during the update");
        }
        if note.from != self.version {
            let _ = self.forget();
            return Start::Open;
        }
        match self.change(&note, arguments, patience) {
            Ok(()) => {
                let _ = self.forget();
                Start::Leave
            }
            Err(why) => self.go_back(&note, arguments, &why.to_string()),
        }
    }

    /// Call this when Kiln's window is open. It is the sign that a new version works.
    pub fn started(&self) {
        if self.note().is_some_and(|note| note.trying && note.to == self.version) {
            let _ = fs::remove_file(self.note_file());
        }
    }

    /// Puts the new Kiln in place, starts it and waits for its sign.
    fn change(&self, note: &Note, arguments: &[OsString], patience: Duration) -> Result<()> {
        if !fs::read(self.new_program()).is_ok_and(|bytes| sha256_hex(&bytes) == note.sha256.to_lowercase()) {
            return Err(Error::Damaged);
        }
        // An older one that is left here must never be taken for this one.
        delete_old(&self.program);
        if has_old(&self.program) {
            return Err(Error::Failed("An older Kiln is still open. Close it and try again".into()));
        }
        let kept = self.kept_settings();
        if kept.exists() {
            fs::remove_dir_all(&kept)?;
        }
        fs::create_dir_all(&kept)?;
        if note.settings.is_dir() {
            copy_folder(&note.settings, &kept, |_| false)?;
        }
        self.write(&Note { trying: true, ..note.clone() })?;
        swap(&self.new_program(), &self.program)?;

        let start = || quiet_command(&self.program).args(arguments).env(WATCHED, "1").spawn();
        let mut running = start()?;
        let since = Instant::now();
        loop {
            // The sign can come right before the end, so it is looked for last.
            let ended = running.try_wait()?;
            if !self.is_going() {
                return Ok(());
            }
            if let Some(status) = ended {
                return Err(Error::Failed(format!("Kiln {} ended before its window was open ({status})", note.to)));
            }
            if since.elapsed() > patience {
                let _ = running.kill();
                let _ = running.wait();
                if !self.is_going() {
                    // The sign came at the very last moment.
                    start()?;
                    return Ok(());
                }
                return Err(Error::Failed(format!("Kiln {} did not open its window", note.to)));
            }
            thread::sleep(LOOK);
        }
    }

    /// Forgets the update, with the old Kiln and its settings in their place.
    fn go_back(&self, note: &Note, arguments: &[OsString], why: &str) -> Start {
        // While this is not done, the note stays, and the next start tries again.
        if let Err(e) = self.put_back() {
            return Start::NotUpdated(format!("{why}. The old Kiln could not be put back ({e})"));
        }
        if note.from == self.version {
            return Start::NotUpdated(why.into());
        }
        // This is the new Kiln, which the user started after the old one was cut off.
        match quiet_command(&self.program).args(arguments).spawn() {
            Ok(_) => Start::Leave,
            Err(e) => Start::NotUpdated(format!("{why}. The old Kiln does not start ({e})")),
        }
    }

    /// Puts back what `change` changed, if it came that far.
    fn put_back(&self) -> std::io::Result<()> {
        if let Some(note) = self.note().filter(|note| note.trying) {
            take_back(&self.program)?;
            let kept = self.kept_settings();
            // Without the copies nothing is known about the settings, so they stay.
            if kept.is_dir() {
                let inside = |folder: &Path| -> Vec<PathBuf> {
                    let files = files_in(folder, |_| false, |_| true);
                    files.iter().filter_map(|file| file.strip_prefix(folder).ok().map(Path::to_owned)).collect()
                };
                let old = inside(&kept);
                for file in &old {
                    save_file(note.settings.join(file), fs::read(kept.join(file))?)?;
                }
                for file in inside(&note.settings).iter().filter(|file| !old.contains(file)) {
                    fs::remove_file(note.settings.join(file))?;
                }
            }
        }
        self.forget()
    }

    /// Deletes all that is left of an update. The note goes first: without it, the rest means nothing.
    fn forget(&self) -> std::io::Result<()> {
        if self.is_going() {
            fs::remove_file(self.note_file())?;
        }
        delete_old(&self.program);
        for left in fs::read_dir(self.folder())?.flatten().filter(|left| left.file_name() != LOCK) {
            let _ = if left.path().is_dir() { fs::remove_dir_all(left.path()) } else { fs::remove_file(left.path()) };
        }
        Ok(())
    }

    /// The folder for an update, beside the program: only on the same disk can the two change places.
    fn folder(&self) -> PathBuf {
        let name = self.program.file_name().unwrap_or_default().to_string_lossy();
        self.program.with_file_name(format!(".{name}-update"))
    }

    fn new_program(&self) -> PathBuf {
        self.folder().join("new")
    }

    fn note_file(&self) -> PathBuf {
        self.folder().join("note.json")
    }

    /// Where the settings of the old Kiln are kept during the update.
    fn kept_settings(&self) -> PathBuf {
        self.folder().join("settings")
    }

    /// Tells whether there is an update that is ready or being tried. The new Kiln takes the note away as its sign.
    fn is_going(&self) -> bool {
        self.note_file().exists()
    }

    fn note(&self) -> Option<Note> {
        serde_json::from_slice(&fs::read(self.note_file()).ok()?).ok()
    }

    fn write(&self, note: &Note) -> std::io::Result<()> {
        save_json(self.note_file(), note)
    }

    /// Only one Kiln at a time works on an update. The system frees this when the Kiln that has it ends in any way.
    fn lock(&self) -> std::result::Result<File, TryLockError> {
        let lock = File::options().write(true).create(true).truncate(false).open(self.folder().join(LOCK)).map_err(TryLockError::Error)?;
        lock.try_lock()?;
        Ok(lock)
    }
}
