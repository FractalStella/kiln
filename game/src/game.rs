//! Finds the game of a project, reads its settings and changes them.

use std::fs;
use std::path::{Component, Path, PathBuf};

use kiln_base::files::{files_in, has_ext, read_or_empty, save_file};
use kiln_project::project::Project;
use walkdir::{DirEntry, WalkDir};

use crate::error::{Error, Result};
use crate::ids::{id_of_file, listed_by_engine};
use crate::text::Text;

/// The settings file of a game, which makes its folder a game. Kiln's engine reads only this one.
pub const FILE: &str = "game.kgame";
/// The settings file of a game made in stock Godot.
pub const GODOT_FILE: &str = "project.godot";
/// The first line of every settings file. Kiln's engine writes it too.
pub const HEADER: &str = "; Kiln game settings (game.kgame), format 1";
/// Folders with builds, but only on top: deeper, they are names that a user can give, such as `art/target`.
const MADE: [&str; 2] = ["builds", "target"];
/// How many folders below the project its game can be.
const DEPTH: usize = 2;

/// The game of a project that is open.
#[derive(Clone, Debug)]
pub struct Game<'p> {
    pub project: &'p Project,
    pub folder: PathBuf,
}

impl<'p> Game<'p> {
    /// The game of a project: its own folder, or one in it. None when it has no game.
    pub fn of(project: &'p Project) -> Option<Game<'p>> {
        folder_with(&project.folder, FILE).map(|folder| Game { project, folder })
    }

    /// The settings, to read them with `get("application/config/name")`.
    pub fn settings(&self) -> Result<Text> {
        read(&self.folder.join(FILE))
    }

    /// Changes the settings, and tells whether that changed anything. A damaged file is an error and stays as it is.
    pub fn change_settings(&self, change: impl FnOnce(&mut Text)) -> Result<bool> {
        let file = self.folder.join(FILE);
        let old = fs::read_to_string(&file).map_err(Error::about(&file))?;
        let mut settings = Text::read(&old).map_err(|why| Error::Damaged(file.clone(), why.to_string()))?;
        change(&mut settings);
        let new = settings.to_string();
        if new == old {
            return Ok(false);
        }
        save_file(&file, with_header(&new)).map_err(Error::about(&file))?;
        Ok(true)
    }

    /// The name of the game. The name of its folder when the settings give none.
    pub fn name(&self) -> String {
        let named = self.settings().ok().and_then(|settings| settings.get("application/config/name")?.text());
        let folder = || self.folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
        named.filter(|name| !name.trim().is_empty()).unwrap_or_else(folder)
    }

    /// The scene that the game starts with, as its `res://` path. The settings can name it by its id: then this looks at
    /// the first line of every scene, so a caller that asks often keeps the answer.
    pub fn main_scene(&self) -> Result<Option<String>> {
        let scene = self.settings()?.get("application/run/main_scene").and_then(|scene| scene.text()).unwrap_or_default();
        if !scene.starts_with("uid://") {
            return Ok(Some(scene).filter(|scene| !scene.is_empty()));
        }
        let has_id = |file: &PathBuf| id_of_file(file).is_some_and(|id| id == scene);
        let found = self.files(&["tscn"]).into_iter().find(has_id).or_else(|| listed_by_engine(&self.folder, &scene));
        Ok(found.map(|file| self.res_path(&file)))
    }

    /// The path of a file as the engine writes it: `res://art/hero.png`.
    pub fn res_path(&self, file: &Path) -> String {
        format!("res://{}", slashed(file.strip_prefix(&self.folder).unwrap_or(file)))
    }

    /// The place of a `res://` path on the disk. None for one that leads out of the game.
    pub fn file_of(&self, res_path: &str) -> Option<PathBuf> {
        inside(&self.folder, res_path.strip_prefix("res://")?)
    }

    /// The files of the game with one of these extensions, without what is made by the engine or by a build.
    pub fn files(&self, exts: &[&str]) -> Vec<PathBuf> {
        let is_built = |file: &Path| MADE.iter().any(|made| file.starts_with(self.folder.join(made)));
        files_in(&self.folder, is_not_source, |file| has_ext(file, exts) && !is_built(file))
    }
}

/// Makes a Kiln game of a game made in stock Godot: its settings file gets Kiln's name and first line. A Kiln game stays
/// as it is.
pub fn adopt(folder: &Path) -> Result<()> {
    let (old, new) = (folder.join(GODOT_FILE), folder.join(FILE));
    if new.is_file() || !old.is_file() {
        return Ok(());
    }
    let text = fs::read_to_string(&old).map_err(Error::about(&old))?;
    save_file(&new, with_header(&text)).map_err(Error::about(&new))?;
    fs::remove_file(&old).map_err(Error::about(&old))
}

/// The folder of a game made in stock Godot: this one, or one in it. For `adopt`.
pub fn godot_game_in(folder: &Path) -> Option<PathBuf> {
    folder_with(folder, GODOT_FILE)
}

/// The text of a settings file with Kiln's first line, in place of the comment that stock Godot writes on top.
fn with_header(text: &str) -> String {
    if text.lines().next().is_some_and(|line| line.trim_end() == HEADER) {
        return text.into();
    }
    let is_top = |line: &&str| line.trim().is_empty() || line.trim_start().starts_with(';');
    let top: usize = text.split_inclusive('\n').take_while(is_top).map(str::len).sum();
    format!("{HEADER}\n\n{}", &text[top..])
}

/// Reads one of the engine's text files.
pub(crate) fn read(file: &Path) -> Result<Text> {
    let text = read_or_empty(file).map_err(Error::about(file))?;
    Text::read(&text).map_err(|why| Error::Damaged(file.into(), why.to_string()))
}

/// The nearest folder with this file: the folder itself, or one that is not too deep in it.
fn folder_with(folder: &Path, file: &str) -> Option<PathBuf> {
    let name = |entry: &DirEntry| entry.file_name().to_string_lossy().into_owned();
    let is_wanted = |name: &str, depth| !is_not_source(name) && !(depth == 1 && MADE.contains(&name));
    let folders = WalkDir::new(folder).max_depth(DEPTH).sort_by_file_name().into_iter();
    let folders = folders.filter_entry(|entry| entry.depth() == 0 || entry.file_type().is_dir() && is_wanted(&name(entry), entry.depth()));
    let games = folders.flatten().filter(|entry| entry.path().join(file).is_file());
    games.min_by_key(DirEntry::depth).map(DirEntry::into_path)
}

/// The names of files and folders that hold nothing the user made: hidden ones, and what other tools make.
fn is_not_source(name: &str) -> bool {
    name.starts_with('.') || matches!(name, "node_modules" | "__pycache__")
}

/// A path with `/` between its parts on every system.
pub(crate) fn slashed(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// A path inside a folder. None when it leads out of it.
pub(crate) fn inside(folder: &Path, path: &str) -> Option<PathBuf> {
    let path = path.replace('\\', "/");
    let is_plain = |part| matches!(part, Component::Normal(_) | Component::CurDir);
    // On Linux, `C:` is a plain name. The project also has to open on Windows.
    (Path::new(&path).components().all(is_plain) && !path.contains(':')).then(|| folder.join(path))
}
