//! What the tests of sharing have in common: people with the same project, a server between them, and drawings.
#![allow(dead_code)] // Each file of tests uses only some of it.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Once;

use kiln_documents::document::{Document, open, save};
use kiln_documents::entries::Entries;
use kiln_git::run::Git;
use kiln_merge::items::Items;
use kiln_project::people::Person;
use kiln_project::project::Project;
use kiln_sharing::shared::{Kind, Shared};
use tempfile::TempDir;

/// The documents of the tests.
pub const KINDS: &[Kind] = &[Kind {
    name: "paint",
    extension: "kpaint",
    items: &[Items { list: "layers", links: &["on"], within: None, counter: None, entries: Some("layers/") }],
    merge: None,
}];

/// Gives git settings of its own, so that those of this computer do not matter.
pub fn settle_git() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let home = std::env::temp_dir().join(format!("kiln-sharing-{}", std::process::id()));
        fs::create_dir_all(&home).unwrap();
        let settings = home.join("settings");
        fs::write(&settings, "[user]\nname = Git\nemail = git@x\n[init]\ndefaultBranch = main\n[core]\nautocrlf = false\n").unwrap();
        // SAFETY: every test comes here first, and waits until this is done.
        unsafe {
            std::env::remove_var("GIT_CONFIG_COUNT");
            std::env::set_var("GIT_CONFIG_NOSYSTEM", "1");
            std::env::set_var("GIT_CONFIG_GLOBAL", &settings);
        }
    });
}

/// Someone with the project on their computer.
pub struct Mate {
    pub project: Project,
    pub me: Person,
}

impl Mate {
    pub fn new(name: &str, project: Project) -> Mate {
        let mut me = Person::default();
        (me.name, me.email) = (name.into(), format!("{name}@x"));
        Mate { project, me }
    }

    pub fn shared(&self) -> Shared<'_> {
        Shared { project: &self.project, me: Some(&self.me), kinds: KINDS, tell: None }
    }

    pub fn at(&self, name: &str) -> PathBuf {
        self.project.folder.join(name)
    }

    pub fn write(&self, name: &str, text: &str) {
        fs::write(self.at(name), text).unwrap();
    }

    pub fn read(&self, name: &str) -> String {
        fs::read_to_string(self.at(name)).unwrap_or_else(|why| panic!("{name}: {why}"))
    }

    /// Commits everything with Kiln.
    pub fn commit(&self, message: &str) {
        let shared = self.shared();
        let git = shared.git();
        let files: Vec<_> = git.changes().unwrap().into_iter().map(|change| change.path).collect();
        git.commit(&files.iter().map(String::as_str).collect::<Vec<_>>(), message).unwrap();
    }

    /// Runs git as in a terminal.
    pub fn terminal(&self, args: &[&str]) -> String {
        Git::at(&self.project.folder, args).text().unwrap_or_else(|why| panic!("{args:?}: {why}"))
    }

    /// Saves a drawing. Each layer has a number and a colour.
    pub fn draw(&self, name: &str, layers: &[(u64, u8)]) {
        save(&self.at(name), &drawing(layers)).unwrap();
    }

    /// Whether a drawing opens with exactly these layers, and nothing is missing.
    pub fn assert_drawn(&self, name: &str, layers: &[(u64, u8)]) {
        assert_drawn(&self.at(name), layers);
    }
}

/// Checks that a drawing opens with exactly these layers, and that nothing is missing.
#[track_caller]
pub fn assert_drawn(path: &Path, layers: &[(u64, u8)]) {
    let opened = open(path).unwrap();
    assert_eq!(opened.missing, [], "{}", path.display());
    let wanted = drawing(layers).entries;
    assert_eq!(opened.document.entries.bytes("layers.json"), wanted.bytes("layers.json"));
    for (id, _) in layers {
        let name = format!("layers/{id}.png");
        assert_eq!(opened.document.entries.picture(&name), wanted.picture(&name), "{name}");
    }
}

/// A drawing with layers of 300 by 20 pixels, which are two squares each.
fn drawing(layers: &[(u64, u8)]) -> Document {
    let mut entries = Entries::default();
    let list: Vec<_> = layers.iter().map(|(id, _)| format!("{{\"id\":{id}}}")).collect();
    entries.add("layers.json", format!("{{\"layers\":[{}]}}", list.join(",")).into());
    for (id, colour) in layers {
        let pixels: Vec<u8> = (0..300 * 20_u32).flat_map(|n| [*colour, *id as u8, (n % 300 / 256) as u8, 255]).collect();
        entries.add_picture(&format!("layers/{id}.png"), 300, 20, &pixels).unwrap();
    }
    Document { kind: "paint".into(), kiln_version: semver::Version::new(1, 0, 0), entries }
}

/// A project in git that is not shared yet.
pub fn alone(at: &Path) -> Mate {
    settle_git();
    let ben = Mate::new("Ben", Project::create_in(at, "Game").unwrap());
    kiln_git::folder::track(&ben.project.folder).unwrap();
    ben.project.keep_out_of_git(None).unwrap();
    ben.shared().prepare().unwrap();
    ben.commit("Start");
    ben
}

/// Two people with the same project, which the first one filled.
pub fn team(fill: impl FnOnce(&Mate)) -> (TempDir, Mate, Mate) {
    let at = tempfile::tempdir().unwrap();
    let ben = alone(at.path());
    fill(&ben);
    let changed = !ben.shared().git().changes().unwrap().is_empty();
    if changed {
        ben.commit("Filled");
    }
    let server = at.path().join("server");
    Git::new(["init", "-q", "--bare", "--"]).args([&server]).bytes().unwrap();
    ben.shared().git().publish(server.to_str().unwrap()).unwrap();
    let ana = clone(at.path(), "Ana");
    (at, ben, ana)
}

/// Gets the project from the server for someone new.
pub fn clone(at: &Path, name: &str) -> Mate {
    let folder = at.join(name);
    Git::new(["clone", "-q", "--"]).args([&at.join("server"), &folder]).bytes().unwrap();
    Mate::new(name, Project::open(&folder).unwrap())
}
