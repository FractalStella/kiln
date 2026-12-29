//! Keeps the files of a game pointing at each other: what uses a file, and what to change when a file, a function or a
//! variable gets another name.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use kiln_base::files::save_file;

use crate::error::Result;
use crate::game::{Game, read};
use crate::send::move_beside;
use kiln_godot_files::scene::{NodeScript, Scene, node_path, parent_of};
use kiln_godot_files::text::Text;

/// The files that can hold a `res://` path.
const WITH_PATHS: [&str; 15] =
    ["tscn", "tres", "gd", "ember", "cs", "cfg", "kgame", "json", "inkjson", "import", "gdshader", "gdshaderinc", "md", "txt", "csv"];
/// How many scenes can be placed in one another before this stops looking.
const DEEPEST: usize = 32;

/// What a rename did in the other files.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Changes {
    pub changed: Vec<PathBuf>,
    /// The files that still have the old name in them, and why.
    pub failed: Vec<(PathBuf, String)>,
}

/// What a name in a script stands for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Named {
    Function,
    Variable,
}

impl Game<'_> {
    /// The files that point at a file, or at something in a folder. Files in that folder do not count.
    pub fn users_of(&self, target: &Path) -> Vec<PathBuf> {
        let path = self.res_path(target);
        let is_folder = target.is_dir();
        let uses = |file: &PathBuf| {
            let is_other = !file.starts_with(target) && !file.extension().is_some_and(|ext| ext == "import");
            is_other && fs::read(file).is_ok_and(|bytes| replace_path(&String::from_utf8_lossy(&bytes), &path, "", is_folder).is_some())
        };
        self.files(&WITH_PATHS).into_iter().filter(uses).collect()
    }

    /// After a file or folder was moved or renamed on the disk: moves what the engine keeps beside it, and changes every
    /// path to it. It reads all the files of the game.
    pub fn moved(&self, old: &Path, new: &Path) -> Changes {
        let mut changes = Changes::default();
        if let Err(why) = move_beside(old, new) {
            changes.failed.push((new.into(), why.to_string()));
        }
        let (old, new_path, is_folder) = (self.res_path(old), self.res_path(new), new.is_dir());
        for file in self.files(&WITH_PATHS) {
            let bytes = match fs::read(&file) {
                Ok(bytes) => bytes,
                Err(why) => {
                    changes.failed.push((file, why.to_string()));
                    continue;
                }
            };
            let Some(text) = replace_path(&String::from_utf8_lossy(&bytes), &old, &new_path, is_folder) else { continue };
            if std::str::from_utf8(&bytes).is_err() {
                changes.failed.push((file, "it is not saved as UTF-8".into()));
                continue;
            }
            changes.save(file, &text);
        }
        changes
    }

    /// After a function or variable of these scripts got another name: changes it in the scenes, where signals call the
    /// function or nodes hold a value for the variable. `scripts` are `res://` paths: the script, and those that extend it.
    /// Nodes that get the script from a placed scene count too.
    pub fn renamed(&self, what: Named, scripts: &[String], old: &str, new: &str) -> Changes {
        let mut changes = Changes::default();
        let scenes = Scenes { game: self, read: RefCell::default() };
        let is_theirs = |scene: &Scene, node: &str| scenes.script_of(scene, node, DEEPEST).is_some_and(|script| scripts.contains(&script));
        self.change_scenes(&mut changes, |text| {
            let scene = Scene::of(text);
            for section in &mut text.sections {
                match (what, section.name.as_str()) {
                    (Named::Function, "connection") => {
                        let is_it = section.field_text("method").as_deref() == Some(old);
                        if is_it && section.field_text("to").is_some_and(|node| is_theirs(&scene, &node)) {
                            section.set_field("method", new);
                        }
                    }
                    (Named::Variable, "node") if section.get(old).is_some() && is_theirs(&scene, &node_path(section)) => {
                        section.rename(old, new);
                    }
                    _ => {}
                }
            }
        });
        changes
    }

    /// After a function got another name everywhere, whatever script it is in: changes it in every signal that calls it.
    pub fn renamed_everywhere(&self, old: &str, new: &str) -> Changes {
        let mut changes = Changes::default();
        self.change_scenes(&mut changes, |text| {
            for call in text.sections.iter_mut().filter(|section| section.name == "connection") {
                if call.field_text("method").as_deref() == Some(old) {
                    call.set_field("method", new);
                }
            }
        });
        changes
    }

    /// Changes every scene of the game, and saves those that are different then.
    fn change_scenes(&self, changes: &mut Changes, change: impl Fn(&mut Text)) {
        for file in self.files(&["tscn"]) {
            match read(&file) {
                Ok(mut text) => {
                    let old = text.to_string();
                    change(&mut text);
                    if text.to_string() != old {
                        changes.save(file, &text.to_string());
                    }
                }
                Err(why) => changes.failed.push((file, why.to_string())),
            }
        }
    }
}

impl Changes {
    fn save(&mut self, file: PathBuf, text: &str) {
        match save_file(&file, text) {
            Ok(()) => self.changed.push(file),
            Err(why) => self.failed.push((file, why.to_string())),
        }
    }
}

/// The scenes that were read so far, to look into those that are placed in others.
struct Scenes<'g> {
    game: &'g Game<'g>,
    read: RefCell<HashMap<String, Option<Rc<Scene>>>>,
}

impl Scenes<'_> {
    /// The script that a node of a scene has, also when it comes from a scene that is placed there.
    fn script_of(&self, scene: &Scene, path: &str, depth: usize) -> Option<String> {
        if depth == 0 {
            return None;
        }
        match scene.node(path).map(|node| &node.script) {
            Some(NodeScript::File(script)) => return Some(script.clone()),
            Some(NodeScript::NoFile) => return None,
            _ => {}
        }
        // The nearest node that is a placed scene, from this one up, holds it.
        let mut over = Some(path);
        while let Some(at) = over {
            if let Some(placed) = scene.node(at).and_then(|node| node.scene.as_deref()) {
                let inside = match at {
                    _ if at == path => ".",
                    "." => path,
                    _ => &path[at.len() + 1..],
                };
                let placed = self.open(placed)?;
                return self.script_of(&placed, inside, depth - 1);
            }
            over = parent_of(at);
        }
        None
    }

    /// Reads a scene by its `res://` path. None when it is not there or damaged.
    fn open(&self, path: &str) -> Option<Rc<Scene>> {
        if let Some(known) = self.read.borrow().get(path) {
            return known.clone();
        }
        let text: Option<Result<Text>> = self.game.file_of(path).filter(|file| file.is_file()).map(|file| read(&file));
        let scene = text.and_then(|text| text.ok()).map(|text| Rc::new(Scene::of(&text)));
        self.read.borrow_mut().insert(path.into(), scene.clone());
        scene
    }
}

/// The text with another path in place of `old`, or None when it is not in there. For a folder that is the path itself and
/// all that is in it, and never what only begins with the same name: `res://player.gd` stays when `res://player` moves.
fn replace_path(text: &str, old: &str, new: &str, is_folder: bool) -> Option<String> {
    let goes_on = |next: char| match is_folder {
        // A name can have any other letter in it.
        true => !matches!(next, '/' | '"' | '\'' | '\\' | '\r' | '\n'),
        false => next.is_alphanumeric() || next == '_' || next == '-',
    };
    let mut out = String::new();
    let mut done = 0;
    for (at, _) in text.match_indices(old) {
        let end = at + old.len();
        if !text[end..].starts_with(goes_on) {
            out += &text[done..at];
            out += new;
            done = end;
        }
    }
    (done > 0).then(|| out + &text[done..])
}
