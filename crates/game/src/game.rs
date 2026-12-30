//! Finds the game of a project, reads its settings and changes them.

use std::fs;
use std::path::{Component, Path, PathBuf};

use kiln_base::files::{files_in, has_ext, is_not_source, read_or_empty, save_file, slashed};
use kiln_project::project::Project;
use walkdir::{DirEntry, WalkDir};

use crate::error::{Error, Result};
use kiln_godot_files::ids::{id_of_file, listed_by_engine};
use kiln_godot_files::text::Text;

/// The settings file of a game, which makes its folder a game. Kiln's engine reads only this one.
pub const FILE: &str = "game.kgame";
/// The settings file of a game made in stock Godot.
pub const GODOT_FILE: &str = "project.godot";
/// The first line of every settings file. Kiln's engine writes it too.
pub const HEADER: &str = "; Kiln game settings (game.kgame), format 1";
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
        game_in(&project.folder).map(|folder| Game { project, folder })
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
        let folder = || self.folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
        name_in(&self.folder).unwrap_or_else(folder)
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
        let top = |file: &Path| Some(file.strip_prefix(&self.folder).ok()?.iter().next()?.to_string_lossy().into_owned());
        let is_built = |file: &Path| top(file).is_some_and(|name| is_not_source(&name, true));
        files_in(&self.folder, |name| is_not_source(name, false), |file| has_ext(file, exts) && !is_built(file))
    }
}

/// The name that the settings of a game in this folder give it, also of one made in stock Godot.
pub fn name_in(folder: &Path) -> Option<String> {
    let file = [FILE, GODOT_FILE].map(|file| folder.join(file)).into_iter().find(|file| file.is_file())?;
    read(&file).ok()?.get("application/config/name")?.text().filter(|name| !name.trim().is_empty())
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

/// The folder of the Kiln game in a folder: this one, or one in it.
pub fn game_in(folder: &Path) -> Option<PathBuf> {
    folders_with(folder, FILE).into_iter().next()
}

/// The folders of the games made in stock Godot in a folder: this one, or else those that are the least deep in it. For `adopt`.
pub fn godot_games_in(folder: &Path) -> Vec<PathBuf> {
    folders_with(folder, GODOT_FILE)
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
pub fn read(file: &Path) -> Result<Text> {
    let text = read_or_empty(file).map_err(Error::about(file))?;
    Text::read(&text).map_err(|why| Error::Damaged(file.into(), why.to_string()))
}

/// The nearest folders with this file, by name: the folder itself, or those in it that are the least deep, and not too deep.
fn folders_with(folder: &Path, file: &str) -> Vec<PathBuf> {
    let name = |entry: &DirEntry| entry.file_name().to_string_lossy().into_owned();
    let is_wanted = |name: &str, depth| !is_not_source(name, depth == 1);
    let folders = WalkDir::new(folder).max_depth(DEPTH).sort_by_file_name().into_iter();
    let folders = folders.filter_entry(|entry| entry.depth() == 0 || entry.file_type().is_dir() && is_wanted(&name(entry), entry.depth()));
    let games: Vec<_> = folders.flatten().filter(|entry| entry.path().join(file).is_file()).collect();
    let nearest = games.iter().map(DirEntry::depth).min();
    games.into_iter().filter(|entry| Some(entry.depth()) == nearest).map(DirEntry::into_path).collect()
}

/// A path inside a folder. None when it leads out of it.
pub(crate) fn inside(folder: &Path, path: &str) -> Option<PathBuf> {
    let path = path.replace('\\', "/");
    let is_plain = |part| matches!(part, Component::Normal(_) | Component::CurDir);
    // On Linux, `C:` is a plain name. The project also has to open on Windows.
    (Path::new(&path).components().all(is_plain) && !path.contains(':')).then(|| folder.join(path))
}
