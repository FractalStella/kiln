//! What the tests that run git share: folders of their own, and a project in one.
#![allow(dead_code)] // Each file of tests uses only some of it.

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Once;

use kiln_git::folder;
use kiln_git::history::log;
use kiln_git::repo::{Combined, Files, Repo};
use kiln_git::run::{Git, Result};
use tempfile::TempDir;

/// Makes a folder for a test. git reads none of the settings of the computer, goes through no proxy, and home is a folder of the tests.
pub fn place() -> (TempDir, PathBuf) {
    static SET: Once = Once::new();
    let place = tempfile::tempdir().unwrap();
    SET.call_once(|| {
        let home = std::env::temp_dir().join(format!("kiln-git-home-{}", std::process::id()));
        fs::create_dir_all(&home).unwrap();
        let settings = home.join("settings");
        fs::write(&settings, "[user]\nname = Ana\nemail = ana@x\n[init]\ndefaultBranch = main\n[core]\nautocrlf = false\n").unwrap();
        // SAFETY: every test comes here first, and waits until this is done.
        unsafe {
            std::env::remove_var("GIT_CONFIG_COUNT");
            std::env::set_var("no_proxy", "*");
            std::env::set_var("GIT_CONFIG_NOSYSTEM", "1");
            std::env::set_var("GIT_CONFIG_GLOBAL", &settings);
            std::env::set_var("HOME", &home);
            std::env::set_var("USERPROFILE", &home);
        }
    });
    let path = place.path().canonicalize().unwrap();
    // git does not take the `\\?\` that Windows puts before a full path.
    let path = PathBuf::from(path.to_str().unwrap().trim_start_matches(r"\\?\"));
    (place, path)
}

pub fn write(file: PathBuf, text: &str) {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

pub fn git(folder: &Path, args: &[&str]) -> String {
    Git::at(folder, args).text().unwrap_or_else(|e| panic!("git {args:?}: {e}"))
}

pub fn commit(folder: &Path, subject: &str) {
    git(folder, &["add", "-A"]);
    git(folder, &["commit", "-q", "-m", subject]);
}

/// The files of a project in the tests. A `.list` holds a word on each line. The words of both sides are kept, and `x` clashes
/// with any other word. `own/` belongs to Kiln.
#[derive(Default)]
pub struct Words {
    /// The safety copies.
    pub kept: RefCell<Vec<(String, String)>>,
}

impl Files for Words {
    fn own_folders(&self) -> Vec<String> {
        vec!["own".into()]
    }

    fn keep(&self, file: &str, bytes: &[u8]) -> Result<()> {
        self.kept.borrow_mut().push((file.into(), String::from_utf8_lossy(bytes).into()));
        Ok(())
    }

    fn merge(&self, file: &str, base: Option<&[u8]>, mine: &[u8], theirs: &[u8]) -> Option<Combined> {
        file.ends_with(".list").then(|| {
            let [base, mine, theirs] = [base.unwrap_or_default(), mine, theirs].map(|bytes| String::from_utf8_lossy(bytes).into_owned());
            let new: Vec<_> = theirs.lines().filter(|word| !base.contains(word) && !mine.contains(word)).collect();
            let clashes = if mine.contains('x') && new.contains(&"y") { vec!["x or y".into()] } else { vec![] };
            let all: Vec<_> = mine.lines().chain(new.into_iter().filter(|word| clashes.is_empty() || *word != "y")).collect();
            Combined { bytes: format!("{}\n", all.join("\n")).into(), clashes, told: vec![] }
        })
    }
}

impl Words {
    /// The project in a folder.
    pub fn repo<'a>(&'a self, folder: &'a Path) -> Repo<'a> {
        Repo { folder, me: Some(("Ben".into(), "ben@x".into())), files: self }
    }

    /// The files with a safety copy.
    pub fn names(&self) -> Vec<String> {
        self.kept.borrow().iter().map(|(name, _)| name.clone()).collect()
    }
}

/// Makes a repository with one commit that has these files.
pub fn start(files: &[(&str, &str)]) -> (TempDir, PathBuf) {
    let (place, at) = place();
    folder::track(&at).unwrap();
    save(&at, files, "First");
    (place, at)
}

/// Writes files and commits everything.
pub fn save(at: &Path, files: &[(&str, &str)], subject: &str) {
    files.iter().for_each(|(name, text)| write(at.join(name), text));
    commit(at, subject);
}

pub fn read(at: &Path, name: &str) -> String {
    fs::read_to_string(at.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The first lines of the messages, the newest first.
pub fn subjects(at: &Path) -> Vec<String> {
    log(at, &["HEAD"]).unwrap().into_iter().map(|commit| commit.subject).collect()
}

/// What `git status` lists.
pub fn state(at: &Path) -> String {
    git(at, &["status", "--short", "--untracked-files=all"])
}

pub fn said<T: std::fmt::Debug>(result: Result<T>) -> String {
    result.unwrap_err().to_string()
}
