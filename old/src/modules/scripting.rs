//! What Forge and Code tell each other about a game's scripts. Neither calls the other: they send these messages through
//! `modules::mailbox`, and read the two small shared states at the bottom (what the engine is doing, which scripts have unsaved text).

use super::mailbox;
pub use crate::gdscript::engine_answers::Point;
use crate::lang::debug::Breakpoint;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Messages Code takes. Forge sends most of them; any module can ask Code to open a file.
#[derive(Clone, Debug)]
pub enum ToCode {
    /// Open a folder, and a file in it at a (line, column) counted from 0.
    Open {
        root: PathBuf,
        file: Option<PathBuf>,
        at: Option<(usize, usize)>,
    },
    /// Give an open file this text and save it. Send it through [`write`].
    Write {
        file: PathBuf,
        text: String,
        /// Forge undoes or redoes a step. It comes back in [`ToForge::Saved`].
        undo: bool,
    },
    SaveAll,
    /// Put the code that reaches this node at the caret of the open script.
    DropNode(NodeDrop),
    /// A file or folder moved, or was deleted when there is no new place.
    Moved {
        from: PathBuf,
        to: Option<PathBuf>,
    },
    FindInFiles,
    /// Open the class reference, at a page when there is one.
    Reference(Option<crate::gdscript::docs::Target>),
    /// The game stopped at a line, or runs again.
    Paused {
        root: PathBuf,
        at: Option<Paused>,
    },
    /// The engine's reply to the question with this number.
    Answer {
        id: u64,
        reply: Value,
    },
}

/// A message for the Forge that has this game open. Forge can be open twice, with two games.
struct ForGame {
    root: PathBuf,
    message: ToForge,
}

pub fn tell_forge(root: &Path, message: ToForge) {
    mailbox::send(ForGame { root: root.to_path_buf(), message });
}
/// The messages waiting for the Forge that has this game open.
pub fn for_forge(root: &Path) -> Vec<ToForge> {
    mailbox::receive_if(|m: &ForGame| m.root == root).into_iter().map(|m| m.message).collect()
}

/// Messages Forge takes: everything that needs the running Godot.
#[derive(Clone, Debug)]
pub enum ToForge {
    Ask {
        id: u64,
        question: Question,
    },
    /// A script was written: reload it in the engine and in the running game, and remember it in the history.
    Saved {
        file: PathBuf,
        before: String,
        after: String,
        /// Not a new step: Forge asked for this text to undo or redo one.
        undo: bool,
    },
    /// Every breakpoint of the project.
    Breakpoints(HashMap<PathBuf, Vec<Breakpoint>>),
    Step(Step),
    /// Of the paused game: show this call of the stack.
    ShowCall(usize),
    /// Of the paused game: the value of an expression, which comes back in [`Paused::answer`].
    Evaluate(String),
    /// A name changed in the scripts: change it in the scenes too.
    Renamed(Renamed),
    /// Code moved a file or folder on the disk, or deleted it when there is no new place.
    Moved {
        from: PathBuf,
        to: Option<PathBuf>,
    },
    Play,
    Stop,
}

/// A renamed variable, function or signal. Its scripts are already written.
#[derive(Clone, Debug, PartialEq)]
pub struct Renamed {
    pub old: String,
    pub new: String,
    /// The res:// path of the script whose scenes change, or none for the scenes of every script.
    pub script: Option<String>,
    /// The res:// paths of the scripts that export it as a property, whose saved values take the new name.
    pub exported_by: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Continue,
    Over,
    Into,
    Out,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Question {
    Complete(Point),
    Hint(Point),
    Lookup(Point, String),
    Lint {
        source: String,
        res: String,
    },
    /// What a class has: its base, functions, properties, signals and constants.
    ClassInfo(String),
    /// Work out an expression such as `60 * 60`.
    Evaluate(String),
    /// Run a script's `_run()` on the open scene.
    EditorScript(String),
    /// Draw this shader on a small picture. The answer has the picture's `file` and the engine's `errors`.
    Shader(String),
    /// Run a script's `run()` and answer with the text it returns as `result`.
    Run(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Paused {
    pub file: PathBuf,
    /// Counted from 0.
    pub line: u32,
    /// Names and values in the function the game stopped in.
    pub vars: Vec<(String, String)>,
    pub error: String,
    /// The functions that led here, the last one called first, each with its number in the engine.
    pub calls: Vec<(usize, String)>,
    /// The number of the one that is shown.
    pub call: usize,
    /// The value of the last expression that was asked for, or what is wrong with it.
    pub answer: String,
}

/// What the engine behind Forge is doing. Forge writes it; Code reads it before asking anything.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EngineState {
    pub ready: bool,
    pub playing: bool,
    /// When the game's warning settings the engine checks scripts with were saved. None until it knows them.
    pub warnings: Option<std::time::SystemTime>,
}

static ENGINES: Mutex<Vec<(PathBuf, EngineState)>> = Mutex::new(Vec::new());

/// A game open in a Forge. While this lives, Code sees its engine; dropping it (another game, a closed tab) takes the engine away.
pub struct OpenGame {
    pub root: PathBuf,
}
impl OpenGame {
    pub fn publish(&self, state: EngineState) {
        if let Ok(mut all) = ENGINES.lock() {
            match all.iter_mut().find(|(root, _)| *root == self.root) {
                Some((_, old)) => *old = state,
                None => all.push((self.root.clone(), state)),
            }
        }
    }
}
impl Drop for OpenGame {
    fn drop(&mut self) {
        if let Ok(mut all) = ENGINES.lock() {
            all.retain(|(root, _)| *root != self.root);
        }
        for_forge(&self.root);
    }
}
/// The game open in a Forge that this file belongs to. Code can still hold files of a game it showed before.
pub fn game_of(file: &Path) -> Option<PathBuf> {
    let all = ENGINES.lock().ok()?;
    all.iter().map(|(root, _)| root).filter(|root| file.starts_with(root)).max_by_key(|root| root.components().count()).cloned()
}
/// The engine of the Forge that has this game open, or none when no Forge has.
pub fn engine(root: &Path) -> Option<EngineState> {
    ENGINES.lock().ok()?.iter().find(|(open, _)| open == root).map(|(_, state)| state.clone())
}

static UNSAVED: Mutex<Option<HashMap<PathBuf, String>>> = Mutex::new(None);
/// Code tells which files have text that is not on disk yet.
pub fn publish_unsaved(files: HashMap<PathBuf, String>) {
    if let Ok(mut u) = UNSAVED.lock() {
        *u = Some(files);
    }
}
pub fn has_unsaved(root: &Path) -> bool {
    UNSAVED.lock().is_ok_and(|u| u.as_ref().is_some_and(|m| m.keys().any(|p| p.starts_with(root))))
}
/// The text being edited in Code, when it is not on disk yet.
pub fn unsaved_text(file: &Path) -> Option<String> {
    UNSAVED.lock().ok().and_then(|u| u.as_ref().and_then(|m| m.get(file).cloned()))
}
/// Tells Code that a file or folder moved. A text being edited there is found at its new path from now on, before Code
/// has read the message.
pub fn moved(from: &Path, to: &Path) {
    if let Ok(mut u) = UNSAVED.lock()
        && let Some(texts) = u.take()
    {
        *u = Some(texts.into_iter().map(|(p, text)| (moved_path(&p, from, to).unwrap_or(p), text)).collect());
    }
    mailbox::send(ToCode::Moved { from: from.to_path_buf(), to: Some(to.to_path_buf()) });
}
/// Where `path` is after `from`, a file or folder, became `to`; None when it is not in it.
pub fn moved_path(path: &Path, from: &Path, to: &Path) -> Option<PathBuf> {
    let rest = path.strip_prefix(from).ok()?;
    Some(if rest.as_os_str().is_empty() { to.to_path_buf() } else { to.join(rest) })
}
/// A script as the user sees it now: the text being edited in Code, or else the file.
pub fn text_of(file: &Path) -> Option<String> {
    unsaved_text(file).or_else(|| std::fs::read_to_string(file).ok())
}
/// Changes a script without losing text being edited in Code: Code writes it when it has unsaved changes, otherwise it goes to disk and Code reads it again.
/// `undo` when the text undoes or redoes a step.
pub fn write(file: &Path, text: String, undo: bool) -> anyhow::Result<()> {
    if unsaved_text(file).is_some() {
        mailbox::send(ToCode::Write { file: file.to_path_buf(), text, undo });
        return Ok(());
    }
    Ok(crate::util::files::save_file(file, text)?)
}

/// Brings Code to the front with this file open.
pub fn open_in_code(root: &Path, file: &Path, at: Option<(usize, usize)>) {
    mailbox::send(ToCode::Open { root: root.to_path_buf(), file: Some(file.to_path_buf()), at });
    super::request_tab("code");
}

/// A node of the open scene, dragged from Forge's scene tree.
#[derive(Clone, Debug, PartialEq)]
pub struct NodeDrop {
    pub path: String,
    pub name: String,
    pub class: String,
    pub from: String,
}

/// The code that reaches a dropped node: `$Path`, or with `declare` a whole variable line.
pub fn node_drop_text(drop: &NodeDrop, file: &std::path::Path, declare: bool) -> String {
    let path = if drop.path.is_empty() { ".".to_string() } else { drop.path.clone() };
    let csharp = file.extension().is_some_and(|e| e == "cs");
    let ember = crate::lang::dot_ember::is_ember(file);
    let plain = path.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '/' || c == '%');
    let fetch = if csharp {
        format!("GetNode<{}>(\"{path}\")", if drop.class.is_empty() { "Node" } else { &drop.class })
    } else if path.starts_with('%') && plain {
        path.clone()
    } else if plain {
        format!("${path}")
    } else if ember {
        format!("$'{path}'")
    } else {
        format!("$\"{path}\"")
    };
    if !declare {
        return fetch;
    }
    let chars: Vec<char> = drop.name.chars().collect();
    let mut var = String::new();
    for (i, &c) in chars.iter().enumerate() {
        let prev = if i > 0 { Some(chars[i - 1]) } else { None };
        let next = chars.get(i + 1).copied();
        if !c.is_alphanumeric() {
            if !var.ends_with('_') {
                var.push('_');
            }
            continue;
        }
        let gap = match prev {
            Some(p) if c.is_uppercase() => p.is_lowercase() || (p.is_uppercase() && next.is_some_and(|n| n.is_lowercase())),
            Some(p) if c.is_ascii_digit() => p.is_alphabetic(),
            _ => false,
        };
        if gap && !var.ends_with('_') {
            var.push('_');
        }
        var.extend(c.to_lowercase());
    }
    let var = var.trim_matches('_').to_string();
    let var = if var.is_empty() || var.starts_with(|c: char| c.is_ascii_digit()) { format!("node_{var}") } else { var };
    if csharp {
        format!("{} {} => {fetch};", if drop.class.is_empty() { "Node" } else { &drop.class }, var)
    } else if ember {
        format!("{} {var} = {fetch};", if drop.class.is_empty() { "Node" } else { &drop.class })
    } else if drop.class.is_empty() {
        format!("@onready var {var} = {fetch}")
    } else {
        format!("@onready var {var}: {} = {fetch}", drop.class)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/modules/scripting/tests.rs"]
mod tests;
