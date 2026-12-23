//! GDScript and Ember scripts of a Godot game: Kiln's own help with them, and the messages to and from the running engine in Forge
//! (`modules::scripting`). Everything here still works, with less detail, when no engine runs.

mod ask;
mod edit;
mod rename;
mod show;

use super::Code;
use crate::ember::ide::Db;
use crate::ember::{Diag, project, script_checks};
use crate::modules::scripting::{self, EngineState, Paused, ToCode, ToForge};
use crate::modules::{Level, mailbox, notify, request_tab};
use crate::ui::code::reference::Reference;
use crate::ui::code::shader_preview::ShaderPreview;
use crate::ui::code::text::hash_of;
use crate::ui::code::widget::Lang;
use crate::ui::code::{drag, spelling};
use eframe::egui;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// Checking waits until typing pauses this long.
const CHECK_AFTER: Duration = Duration::from_millis(250);

#[derive(Default)]
pub struct Godot {
    db: Db,
    /// The global classes the project's scripts define.
    classes: Vec<String>,
    /// The project `db` was read from; none asks for a fresh read.
    read_for: Option<PathBuf>,
    asks: ask::Asks,
    checked: HashMap<PathBuf, u64>,
    /// The engine's warning settings of the last checks.
    checked_with: Option<SystemTime>,
    check_at: Option<Instant>,
    pub paused: Option<Paused>,
    /// The project whose Forge has the breakpoints, and what they were.
    sent_breakpoints: Option<(PathBuf, u64)>,
    /// The text being saved undoes a step of Forge.
    undoing: bool,
    /// Which files Kiln wrote from Ember, read once until a file changes.
    pub(super) generated: RefCell<HashMap<PathBuf, bool>>,
    sent_unsaved: u64,
    pub reference: Reference,
    pub rename: Option<rename::RenameAsk>,
    preview: ShaderPreview,
    pub preview_open: bool,
    preview_errors: Vec<String>,
}

impl Code {
    /// The folder of the open Godot game.
    pub(super) fn game(&self) -> Option<PathBuf> {
        self.root.clone().filter(|r| crate::project::godot::is_game(r))
    }

    /// The open file is a script Godot runs, so Kiln helps with it itself instead of a language server.
    pub(super) fn script_here(&self) -> bool {
        self.current().is_some_and(|d| project::is_script(&d.path))
    }

    /// Forge has this very project open, so it can run it.
    fn forge_has_this(&self) -> bool {
        self.root.as_ref().is_some_and(|root| scripting::engine(root).is_some())
    }

    /// What the engine of this project does; nothing when no Forge has the project open.
    pub(super) fn engine(&self) -> EngineState {
        self.root.as_ref().and_then(|root| scripting::engine(root)).unwrap_or_default()
    }

    pub(super) fn tell_forge(&self, message: ToForge) {
        if let Some(root) = self.root.as_ref().filter(|_| self.forge_has_this()) {
            scripting::tell_forge(root, message);
        }
    }

    pub(super) fn game_playing(&self) -> bool {
        self.engine().playing
    }

    /// Whether running the open file means playing the game: it is a script or a shader of one.
    pub(super) fn is_games(&self) -> bool {
        self.game().is_some_and(|root| match self.current() {
            Some(d) => project::is_script(&d.path) || d.path.extension().is_some_and(|e| e == "gdshader" || e == "gdshaderinc"),
            None => super::run::find_csproj_for(&root, None).is_none(),
        })
    }

    /// Run and Debug in a Godot game start it in Forge, except from a C# file: those have their own debugger here.
    /// False when this is not such a file.
    pub(super) fn play_game(&mut self) -> bool {
        let ours = self.is_games();
        if ours && self.forge_has_this() {
            self.save_all();
            self.tell_forge(ToForge::Play);
            request_tab("engine");
        } else if ours {
            self.say("Open this game in Forge first: it runs the game");
        }
        ours
    }

    pub(super) fn stop_game(&mut self) {
        if self.game_playing() {
            self.tell_forge(ToForge::Stop);
        }
    }

    /// Before the open file is drawn: its spelling marks and how undo groups typing.
    pub(super) fn prepare_doc(&mut self, ctx: &egui::Context) {
        let Some(d) = self.docs.get_mut(self.cur) else { return };
        drag::undo_steps(ctx, d.id(), self.settings.undo_pause);
        let lang = d.lang();
        let checked = self.settings.spell_check && matches!(lang, Lang::Gd | Lang::Kn | Lang::Cs);
        d.spelling = if checked { spelling::spelling_marks(ctx, &d.text, lang.style(&d.text)) } else { vec![] };
    }

    /// Runs every frame, also while another module is on screen.
    pub(super) fn pump_godot(&mut self) {
        for message in mailbox::receive::<ToCode>() {
            self.take_message(message);
        }
        self.tell_unsaved();
        self.tell_breakpoints();
    }

    fn take_message(&mut self, message: ToCode) {
        match message {
            ToCode::Open { root, file, at } => self.open_asked(root, file, at),
            ToCode::Write { file, text, undo } => {
                self.godot.undoing = undo;
                if let Some(i) = self.docs.iter().position(|d| d.path == file) {
                    self.docs[i].text = text;
                    self.save_or_tell(i);
                } else if let Err(e) = self.write_closed(&file, text) {
                    self.say(format!("Could not save {}: {e:#}", file.display()));
                }
                self.godot.undoing = false;
            }
            ToCode::SaveAll => self.save_all(),
            ToCode::DropNode(node) => self.drop_node(&node),
            ToCode::Moved { from, to } => self.file_moved(&from, to.as_deref()),
            ToCode::FindInFiles => {
                self.find_everywhere();
            }
            ToCode::Reference(Some(page)) => self.godot.reference.open_at(page),
            ToCode::Reference(None) => self.godot.reference.open = true,
            ToCode::Paused { root, at: None } => {
                if self.root.as_ref() == Some(&root) {
                    self.godot.paused = None;
                }
            }
            ToCode::Paused { root, at: Some(at) } => {
                // The values can come a moment after the place: only a new place moves the caret.
                if self.godot.paused.as_ref().is_none_or(|old| (&old.file, old.line) != (&at.file, at.line)) {
                    self.open_asked(root, Some(at.file.clone()), Some((at.line as usize, 0)));
                }
                self.godot.paused = Some(at);
            }
            ToCode::Answer { id, reply } => self.take_answer(id, &reply),
        }
    }

    fn open_asked(&mut self, root: PathBuf, file: Option<PathBuf>, at: Option<(usize, usize)>) {
        if self.root.as_ref() != Some(&root) {
            // Files with unsaved text keep their tabs.
            self.open_folder(root);
        }
        if let Some(file) = file {
            // Forge may have just written it: the line is one of the new text.
            self.stamp_at = None;
            self.watch_disk();
            if !self.open_file(&file, at) {
                notify(Level::Error, format!("{} could not be opened as text", file.display()));
            }
        }
    }

    /// Follows a file or folder that Forge moved or deleted.
    fn file_moved(&mut self, from: &Path, to: Option<&Path>) {
        let Some(to) = to else {
            // Text not saved yet stays open, so deleting a file never loses it.
            let gone = |d: &crate::ui::code::widget::CodeDoc| d.path.starts_with(from) && !d.dirty();
            while let Some(i) = self.docs.iter().position(gone) {
                self.close(i);
            }
            self.dbg.bps.retain(|p, _| !p.starts_with(from));
            return;
        };
        let moved =
            |p: &Path| p.strip_prefix(from).ok().map(|rest| if rest.as_os_str().is_empty() { to.to_path_buf() } else { to.join(rest) });
        for d in &mut self.docs {
            if let Some(new) = moved(&d.path) {
                d.path = new;
            }
        }
        self.dbg.bps = std::mem::take(&mut self.dbg.bps).into_iter().map(|(p, b)| (moved(&p).unwrap_or(p), b)).collect();
        self.refresh_tree();
    }

    fn tell_unsaved(&mut self) {
        let dirty = || self.docs.iter().filter(|d| d.dirty());
        let now = hash_of(&dirty().map(|d| format!("{}:{};", d.path.display(), hash_of(&d.text))).collect::<String>());
        if now != self.godot.sent_unsaved {
            scripting::publish_unsaved(dirty().map(|d| (d.path.clone(), d.text.clone())).collect());
            self.godot.sent_unsaved = now;
        }
    }

    /// Sends the breakpoints when they changed, and all of them to a Forge that just opened the project.
    fn tell_breakpoints(&mut self) {
        if !self.forge_has_this() {
            // The Forge that ran the paused game is gone.
            self.godot.paused = None;
            self.godot.sent_breakpoints = None;
            return;
        }
        let root = self.root.clone().unwrap_or_default();
        let scripts: HashMap<_, _> = self
            .dbg
            .bps
            .iter()
            .filter(|(p, _)| project::is_script(p) && p.starts_with(&root))
            .map(|(p, b)| (p.clone(), b.clone()))
            .collect();
        let mut sorted: Vec<_> = scripts.iter().collect();
        sorted.sort_by_key(|(p, _)| p.as_path());
        let now = Some((root, hash_of(&format!("{sorted:?}"))));
        if now != self.godot.sent_breakpoints {
            self.godot.sent_breakpoints = now;
            self.tell_forge(ToForge::Breakpoints(scripts));
        }
    }

    /// Reads the project's classes again before the next use.
    pub(super) fn classes_changed(&mut self) {
        self.godot.read_for = None;
        self.godot.generated.get_mut().clear();
    }

    fn read_classes(&mut self) {
        let Some(root) = self.root.clone() else { return };
        if self.godot.read_for.as_ref() == Some(&root) {
            return;
        }
        if self.godot.db.parents.is_empty() {
            self.godot.db = Db::new();
        }
        self.godot.classes = project::scan(&root, &mut self.godot.db);
        self.godot.read_for = Some(root);
        self.godot.checked.clear();
    }

    /// Checks the open scripts whose text changed since the last check.
    pub(super) fn check_scripts(&mut self, ctx: &egui::Context) {
        if !self.docs.iter().any(|d| project::is_script(&d.path)) {
            return;
        }
        self.read_classes();
        self.ask_classes();
        // The engine started, stopped or has other warning settings: every script is checked again.
        let warnings = Some(self.engine()).filter(|e| e.ready).and_then(|e| e.warnings);
        if self.godot.checked_with != warnings {
            self.godot.checked_with = warnings;
            self.godot.checked.clear();
        }
        let stale: Vec<usize> = (0..self.docs.len())
            .filter(|i| {
                let d = &self.docs[*i];
                project::is_script(&d.path) && self.godot.checked.get(&d.path) != Some(&hash_of(&d.text))
            })
            .collect();
        if stale.is_empty() {
            self.godot.check_at = None;
            return;
        }
        let since = *self.godot.check_at.get_or_insert_with(Instant::now);
        if since.elapsed() < CHECK_AFTER {
            ctx.request_repaint_after(CHECK_AFTER);
            return;
        }
        self.godot.check_at = None;
        for i in stale {
            let (path, text) = (self.docs[i].path.clone(), self.docs[i].text.clone());
            self.godot.checked.insert(path.clone(), hash_of(&text));
            // While the engine works on its answer the last problems stay, so they do not flicker.
            if !self.ask_check(&path, &text) {
                self.docs[i].diags = self.quick_check(&path, &text);
            }
        }
    }

    fn quick_check(&self, path: &Path, text: &str) -> Vec<Diag> {
        script_checks::quick_check(self.root.as_deref(), path, text, &self.godot.db, &self.godot.classes)
    }

    /// After a file is written: the GDScript of an Ember file, the classes, and the engine's copy.
    pub(super) fn script_saved(&mut self, i: usize, before: String) {
        let (path, after) = (self.docs[i].path.clone(), self.docs[i].text.clone());
        if let Some(d) = self.script_written(path, before, after) {
            self.docs[i].diags = vec![d];
        }
    }

    /// What follows from a file written by Code, with or without a tab. The game is the file's own: it can be another one than the open folder.
    pub(super) fn script_written(&mut self, file: PathBuf, before: String, after: String) -> Option<Diag> {
        let running = scripting::game_of(&file);
        if running.is_none() && self.game().is_none() {
            return None;
        }
        let mut problem = None;
        if file.extension().is_some_and(|e| e == "kn")
            && let Err(d) = project::compile_to_disk(&file, &after)
        {
            self.say(format!("Saved {}, but line {} stops it from running: {}", edit::name_of(&file), d.line + 1, d.msg));
            problem = Some(d);
        }
        if project::is_script(&file) {
            self.classes_changed();
        }
        if let Some(root) = running {
            scripting::tell_forge(&root, ToForge::Saved { file, before, after, undo: self.godot.undoing });
        }
        problem
    }

    /// Written by Kiln from an Ember file: shown, never edited.
    pub(super) fn is_generated(&self, path: &Path) -> bool {
        self.root.is_some() && *self.godot.generated.borrow_mut().entry(path.to_path_buf()).or_insert_with(|| project::is_generated(path))
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/code/tabs/code/godot/tests.rs"]
mod tests;
