//! Puts in the game what the user makes in Kiln: saving a drawing also writes its pictures there.
//!
//! What Kiln wrote is listed in `kiln/game-files.jsonl`, which goes to teammates. Git leaves the files themselves out,
//! because each Kiln makes them again, so the list also keeps what the engine knows about each: its id and import settings.
//! The list has a line for each file, and git keeps the lines of both sides when two people add some.
//!
//! A file that the user changed by hand stays. To know that, Kiln notes in `.kiln/state/` what it wrote last.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::path::{Path, PathBuf};

use kiln_base::files::{edit_text, has_ext, read_or_empty, save_file, save_json, slashed};
use kiln_base::text::sha256_hex;
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::folders::kind;
use crate::game::{Game, inside};
use kiln_godot_files::ids::{has_own_id, id_in, id_of_file, own_id, with_id, without_id};

/// The shared list, in the folder of the project.
pub const LIST: &str = "kiln/game-files.jsonl";
/// Who owns the notes and safety copies in `.kiln/`.
const OWNER: &str = "game";
/// What the engine writes beside a file: how to import it, and its id.
const BESIDE: [&str; 2] = [".import", ".uid"];
/// Around the lines in `.gitignore` that Kiln writes again each time.
const BEGIN: &str = "# Kiln generated files: begin (made again from your work in Kiln)";
const END: &str = "# Kiln generated files: end";
/// Tells git to keep the lines of both sides.
const KEEP_BOTH: &str = "/kiln/game-files.jsonl merge=union";

/// A file for the game.
#[derive(Clone, Debug, PartialEq)]
pub struct GameFile {
    /// The key of its kind in `folders`, which gives its folder. Empty for a place in the game that `name` says in full.
    pub kind: String,
    pub name: String,
    pub bytes: Vec<u8>,
}

/// What `send` did, as paths in the project.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sent {
    /// New or changed.
    pub written: Vec<String>,
    /// The user changed these, or made them without Kiln, so they stay as they are.
    pub kept: Vec<String>,
    /// Written, but Kiln could not tell whether the user had changed them: the version from before is in `.kiln/backups/`.
    pub backed_up: Vec<String>,
}

/// A line of the shared list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Listed {
    file: String,
    /// The document that Kiln makes it from.
    from: String,
    /// The id of a scene or resource.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    /// The text of the files that the engine keeps beside it, by their ending.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    beside: BTreeMap<String, String>,
}

/// What Kiln noted on this computer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Notes {
    /// The fingerprint of each document when its files were made.
    documents: BTreeMap<String, String>,
    /// The fingerprint of each file as Kiln wrote it.
    files: BTreeMap<String, String>,
    /// The fingerprint of each file of the engine beside them, as it was last seen here.
    beside: BTreeMap<String, String>,
}

/// The list and the notes, while nobody else changes them.
struct Books {
    list: BTreeMap<String, Listed>,
    notes: Notes,
    list_file: PathBuf,
    notes_file: PathBuf,
    /// Held until the end.
    _lock: File,
}

impl Game<'_> {
    /// Writes the files that a document makes for the game. `document` is its path.
    pub fn send(&self, document: &Path, files: &[GameFile]) -> Result<Sent> {
        let from = self.in_project(document).ok_or_else(|| Error::Failed(format!("{} is not in the project", document.display())))?;
        if files.is_empty() {
            return Ok(Sent::default());
        }
        let mut books = self.books()?;
        self.keep_engine_files(&mut books)?;
        let mut made = BTreeSet::new();
        let sent = self.write_files(files, &mut books, &mut made);
        // What an earlier save made and this one did not, such as the picture of a layer that is hidden now, is not listed
        // any more: Kiln could not make it again, so git has to keep it. The notes still know it as Kiln's own.
        books.list.retain(|name, listed| listed.from != from || made.contains(name) || sent.is_err());
        for name in made {
            let new = Listed { file: name.clone(), from: from.clone(), id: None, beside: BTreeMap::new() };
            books.list.entry(name).or_insert(new).from = from.clone();
        }
        if sent.is_ok() {
            books.notes.documents.insert(from, sha256_hex(&fs::read(document).map_err(Error::about(document))?));
            self.keep_engine_files(&mut books)?;
        }
        // Also when a file failed: without a note, the next save would take those before it for the user's own.
        self.save(&mut books)?;
        sent
    }

    /// Writes the files of one document, notes each, and adds to `made` those that are Kiln's.
    fn write_files(&self, files: &[GameFile], books: &mut Books, made: &mut BTreeSet<String>) -> Result<Sent> {
        let mut sent = Sent::default();
        for file in files {
            let path = self.place_for(file)?;
            let name = self.in_project(&path).ok_or_else(|| Error::Failed(format!("{} is not in the project", path.display())))?;
            // The engine's own settings for a file belong to the user from the moment they are there.
            if BESIDE.iter().any(|ending| name.ends_with(ending)) {
                if !path.exists() {
                    save_file(&path, &file.bytes).map_err(Error::about(&path))?;
                }
                continue;
            }
            let new = fingerprint(&path, &file.bytes);
            let there = fs::read(&path).ok();
            if path.exists() && there.is_none() {
                return Err(Error::Failed(format!("{} cannot be read", path.display())));
            }
            if let Some(there) = &there {
                let now = fingerprint(&path, there);
                let wrote = books.notes.files.get(&name);
                let is_known = wrote.is_some() || books.list.contains_key(&name);
                if now != new && (!is_known || wrote.is_some_and(|wrote| *wrote != now)) {
                    if is_known {
                        made.insert(name.clone());
                    }
                    sent.kept.push(name);
                    continue;
                }
                if now != new && wrote.is_none() {
                    self.project.back_up(OWNER, &path).map_err(Error::about(&path))?;
                    sent.backed_up.push(name.clone());
                }
                if now == new {
                    books.notes.files.insert(name.clone(), new);
                    made.insert(name);
                    continue;
                }
            }
            let listed_id = || books.list.get(&name).and_then(|listed| listed.id.clone());
            let id = there.as_deref().and_then(own_id).map(str::to_string).or_else(listed_id);
            let bytes = match id.filter(|_| has_own_id(&path) && own_id(&file.bytes).is_none()) {
                Some(id) => with_id(&file.bytes, &id),
                None => file.bytes.clone(),
            };
            save_file(&path, bytes).map_err(Error::about(&path))?;
            books.notes.files.insert(name.clone(), new);
            made.insert(name.clone());
            sent.written.push(name);
        }
        Ok(sent)
    }

    /// Notes the ids and import settings that the engine gave to Kiln's files, and puts back those that were lost. The
    /// answer is what it put back. Forge calls it from time to time, and before the engine opens the game.
    pub fn keep_ids(&self) -> Result<Vec<String>> {
        let mut books = self.books()?;
        let restored = self.keep_engine_files(&mut books)?;
        self.save(&mut books)?;
        Ok(restored)
    }

    /// The documents whose files in the game are missing or older than they are, after a pull for example.
    pub fn outdated(&self) -> Result<Vec<PathBuf>> {
        let books = self.books()?;
        let mut documents: BTreeMap<&str, bool> = BTreeMap::new();
        for listed in books.list.values() {
            *documents.entry(&listed.from).or_default() |= !self.project.folder.join(&listed.file).is_file();
        }
        let is_old = |(from, is_missing): (&str, bool)| {
            let path = self.project.folder.join(from);
            let bytes = fs::read(&path).ok()?;
            (is_missing || books.notes.documents.get(from) != Some(&sha256_hex(&bytes))).then_some(path)
        };
        Ok(documents.into_iter().filter_map(is_old).collect())
    }

    /// Takes the files of deleted documents off the list, so that git keeps them. Tells whether there were any.
    pub fn forget_deleted(&self) -> Result<bool> {
        let mut books = self.books()?;
        let before = books.list.len();
        books.list.retain(|_, listed| self.project.folder.join(&listed.from).is_file());
        let is_less = books.list.len() < before;
        self.save(&mut books)?;
        Ok(is_less)
    }

    /// Gives the files of a document its new name after it was renamed or moved. The answer is the pairs of old and new
    /// paths, for `moved`.
    pub fn document_moved(&self, old: &Path, new: &Path) -> Result<Vec<(PathBuf, PathBuf)>> {
        let (Some(from), Some(to)) = (self.in_project(old), self.in_project(new)) else { return Ok(vec![]) };
        let stem = |path: &Path| path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let (old_stem, new_stem) = (stem(old), stem(new));
        let mut books = self.books()?;
        self.keep_engine_files(&mut books)?;
        let names: Vec<String> = books.list.values().filter(|listed| listed.from == from).map(|listed| listed.file.clone()).collect();
        let mut moved = vec![];
        for name in names {
            let Some(mut listed) = books.list.remove(&name) else { continue };
            listed.from = to.clone();
            let (folder, file) = name.rsplit_once('/').map_or(("", name.as_str()), |(folder, file)| (folder, file));
            // `hero.png` and `hero sword.png` follow `hero`, and `heroes.png` does not.
            let rest = file.strip_prefix(&old_stem).filter(|rest| rest.starts_with(['.', '_', ' ']));
            let next = rest.map(|rest| format!("{folder}{}{new_stem}{rest}", if folder.is_empty() { "" } else { "/" }));
            let [path, target] = [&name, next.as_ref().unwrap_or(&name)].map(|name| self.project.folder.join(name));
            if let Some(next) = next.filter(|_| path.is_file() && (!target.exists() || is_same_file(&path, &target))) {
                fs::rename(&path, &target).map_err(Error::about(&path))?;
                move_beside(&path, &target).map_err(Error::about(&path))?;
                let [old_name, new_name] = [&path, &target].map(|path| path.file_name().unwrap_or_default().to_string_lossy());
                for (ending, text) in &mut listed.beside {
                    *text = text.replace(&format!("/{old_name}"), &format!("/{new_name}"));
                    save_file(beside(&target, ending), &text).map_err(Error::about(&target))?;
                    books.notes.beside.insert(format!("{next}{ending}"), sha256_hex(text.as_bytes()));
                }
                if let Some(wrote) = books.notes.files.remove(&name) {
                    books.notes.files.insert(next.clone(), wrote);
                }
                listed.file = next;
                moved.push((path, target));
            }
            books.list.insert(listed.file.clone(), listed);
        }
        if let Some(print) = books.notes.documents.remove(&from) {
            books.notes.documents.insert(to, print);
        }
        self.save(&mut books)?;
        Ok(moved)
    }

    /// The folder for a kind of file, as the engine writes it: `res://assets/sprites`. None when the user chose one that
    /// is not in the game.
    pub fn res_folder(&self, kind: &str) -> Option<String> {
        let folder = self.folder_for(kind).ok()?;
        let inside = slashed(folder.strip_prefix(&self.folder).ok()?);
        Some(if inside.is_empty() { "res:/".into() } else { format!("res://{inside}") })
    }

    /// Where a file goes.
    fn place_for(&self, file: &GameFile) -> Result<PathBuf> {
        let folder = self.folder_for(&file.kind)?;
        let is_named = !file.name.trim_matches(['/', '.']).is_empty();
        inside(&folder, &file.name)
            .filter(|_| is_named)
            .ok_or_else(|| Error::Failed(format!("\"{}\" is not a name for a file in the game", file.name)))
    }

    /// The folder for a kind of file: the one that the user chose in the project, or else the usual one in the game.
    fn folder_for(&self, key: &str) -> Result<PathBuf> {
        if key.is_empty() {
            return Ok(self.folder.clone());
        }
        let about = &self.project.about;
        let own = about.own_kinds.iter().find(|(name, _)| name == key).map(|(_, folder)| folder);
        let chosen = about.folders.get(key).or(own).map(|folder| folder.trim().trim_matches('/')).filter(|folder| !folder.is_empty());
        let chosen = chosen.and_then(|folder| inside(&self.project.folder, folder));
        Ok(chosen.unwrap_or_else(|| self.folder.join(kind(key).map_or("assets", |kind| kind.folder))))
    }

    /// The path of a file in the project, with `/` on every system.
    fn in_project(&self, path: &Path) -> Option<String> {
        path.strip_prefix(&self.project.folder).ok().map(slashed)
    }

    /// Opens the list and the notes. It waits while another Kiln changes them.
    fn books(&self) -> Result<Books> {
        let state = self.project.state(OWNER)?;
        let lock = File::options().write(true).create(true).truncate(false).open(state.join("send.lock"))?;
        lock.lock()?;
        let list_file = self.project.folder.join(LIST);
        let notes_file = state.join("sent.json");
        let mut list: BTreeMap<String, Listed> = BTreeMap::new();
        // The marks that git leaves when it cannot merge are no lines of the list, so both sides stay.
        for line in read_or_empty(&list_file).map_err(Error::about(&list_file))?.lines() {
            let Ok(listed) = serde_json::from_str::<Listed>(line) else { continue };
            if inside(&self.project.folder, &listed.file).is_some() && inside(&self.project.folder, &listed.from).is_some() {
                list.entry(listed.file.clone()).or_insert(listed);
            }
        }
        // Without its notes Kiln makes a safety copy before it writes over anything.
        let notes = fs::read(&notes_file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
        Ok(Books { list, notes, list_file, notes_file, _lock: lock })
    }

    /// Saves the list and the notes when they changed, and tells git which files to leave out.
    fn save(&self, books: &mut Books) -> Result<()> {
        let in_git = self.project.about.game_files_in_git;
        let is_there = |name: &String| self.project.folder.join(name).is_file();
        books.notes.files.retain(|name, _| is_there(name));
        books.notes.beside.retain(|name, _| is_there(name));
        let mut lines = String::new();
        for listed in books.list.values() {
            lines += &serde_json::to_string(listed).map_err(|why| Error::Failed(why.to_string()))?;
            lines += "\n";
        }
        edit_text(&books.list_file, |_| lines).map_err(Error::about(&books.list_file))?;
        save_json(&books.notes_file, &books.notes).map_err(Error::about(&books.notes_file))?;
        if !kiln_git::folder::tracked(&self.project.folder) {
            return Ok(());
        }
        self.project.keep_out_of_git(Some(&self.folder))?;
        let made = books.list.values().filter(|listed| !in_git && self.project.folder.join(&listed.from).is_file());
        let made: Vec<&str> = made.map(|listed| listed.file.as_str()).collect();
        let file = self.project.folder.join(".gitignore");
        edit_text(&file, |old| with_made(old, &made)).map_err(Error::about(&file))?;
        if !books.list.is_empty() {
            let file = self.project.folder.join(".gitattributes");
            let add = |old: &str| {
                let gap = if old.is_empty() || old.ends_with('\n') { "" } else { "\n" };
                if old.lines().any(|line| line.trim() == KEEP_BOTH) { old.into() } else { format!("{old}{gap}{KEEP_BOTH}\n") }
            };
            edit_text(&file, add).map_err(Error::about(&file))?;
        }
        Ok(())
    }

    /// Notes what the engine wrote beside each listed file and the ids in the scenes, and puts back what is gone. When the
    /// files themselves are in git, so is all this, and there is nothing to do.
    fn keep_engine_files(&self, books: &mut Books) -> Result<Vec<String>> {
        let mut restored = vec![];
        if self.project.about.game_files_in_git {
            books.list.values_mut().for_each(|listed| (listed.id, listed.beside) = (None, BTreeMap::new()));
            return Ok(restored);
        }
        for listed in books.list.values_mut() {
            let file = self.project.folder.join(&listed.file);
            if !file.is_file() {
                continue;
            }
            for ending in BESIDE {
                let path = beside(&file, ending);
                let name = format!("{}{ending}", listed.file);
                let now = read_or_empty(&path).map_err(Error::about(&path))?;
                let saved = listed.beside.get(ending).cloned().unwrap_or_default();
                if now != saved {
                    // A teammate changed it when it is still here as it was last seen, and only the list is different.
                    let is_seen = books.notes.beside.get(&name) == Some(&sha256_hex(now.as_bytes()));
                    let has_other_id = !saved.is_empty() && id_in(&saved).is_some() && id_in(&saved) != id_in(&now);
                    if !saved.is_empty() && (now.is_empty() || is_seen || has_other_id) {
                        save_file(&path, &saved).map_err(Error::about(&path))?;
                        restored.push(name.clone());
                    } else {
                        listed.beside.insert(ending.into(), now);
                    }
                }
                if let Some(text) = listed.beside.get(ending) {
                    books.notes.beside.insert(name, sha256_hex(text.as_bytes()));
                }
            }
            if has_own_id(&file) {
                let now = id_of_file(&file);
                match &listed.id {
                    None => listed.id = now,
                    Some(saved) if now.as_ref() != Some(saved) => {
                        let bytes = fs::read(&file).map_err(Error::about(&file))?;
                        save_file(&file, with_id(&bytes, saved)).map_err(Error::about(&file))?;
                        restored.push(listed.file.clone());
                    }
                    Some(_) => {}
                }
            }
        }
        Ok(restored)
    }
}

/// Whether two names stand for one file. On Windows, `hero.png` and `Hero.png` do.
fn is_same_file(a: &Path, b: &Path) -> bool {
    a != b && fs::canonicalize(a).is_ok_and(|a| fs::canonicalize(b).is_ok_and(|b| a == b))
}

/// The file that the engine keeps beside another one.
fn beside(file: &Path, ending: &str) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(ending);
    name.into()
}

/// Moves what the engine keeps beside a file to where the file is now.
pub(crate) fn move_beside(old: &Path, new: &Path) -> std::io::Result<()> {
    for ending in BESIDE {
        if beside(old, ending).is_file() {
            fs::rename(beside(old, ending), beside(new, ending))?;
        }
    }
    Ok(())
}

/// Tells two versions of a file apart. The id that the engine adds to a scene is no change by the user.
fn fingerprint(file: &Path, bytes: &[u8]) -> String {
    if has_ext(file, &["tscn", "tres"]) { sha256_hex(&without_id(bytes)) } else { sha256_hex(bytes) }
}

/// The text of `.gitignore` with these files in the part that Kiln writes, and the rest as it is.
fn with_made(old: &str, made: &[&str]) -> String {
    let mut in_part = false;
    let is_own = |line: &&str| {
        in_part |= *line == BEGIN;
        let is_own = !in_part;
        in_part &= *line != END;
        is_own
    };
    // Without its last line the part has no end that can be trusted, and the lines below it could be the user's.
    let is_whole = old.lines().filter(|line| *line == BEGIN).count() == old.lines().filter(|line| *line == END).count();
    let own: Vec<&str> =
        if is_whole { old.lines().filter(is_own).collect() } else { old.lines().filter(|l| ![BEGIN, END].contains(l)).collect() };
    let mut own = own.join("\n").trim_end().to_string();
    if made.is_empty() {
        return if own.is_empty() { own } else { own + "\n" };
    }
    if !own.is_empty() {
        own += "\n\n";
    }
    // These mean something in `.gitignore`.
    let lines: String = made.iter().map(|file| format!("/{}\n", file.replace(['\\', '*', '?', '['], "?"))).collect();
    format!("{own}{BEGIN}\n{lines}{END}\n")
}
