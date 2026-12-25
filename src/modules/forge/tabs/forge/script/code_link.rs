//! Forge's side of the talk with Code (`modules::scripting`): the engine answers Code's questions, the running game stops at its breakpoints,
//! and links to scripts open there.

use super::*;
use crate::gdscript::project;
use crate::lang::debug::Breakpoint;
use crate::lang::dot_ember;
use crate::modules::mailbox;
use crate::modules::scripting::{self, EngineState, OpenGame, Paused, Question, Renamed, Step, ToCode, ToForge};
use crate::ui::code::external;

// How long Play and a build wait for Code to save its open files.
const SAVE_WAIT: Duration = Duration::from_secs(2);
// Forge is hidden and Code asks nothing any more: the engine rests again.
const REST_AFTER: Duration = Duration::from_secs(5);
const SHADER_ERRORS: usize = 3;

type Places = HashMap<(String, i64), String>;

#[derive(Default)]
pub(crate) struct CodeLink {
    /// Scripts running for Code (its tests), by the number of its question.
    runs: Vec<(u64, mpsc::Receiver<String>)>,
    breakpoints: HashMap<PathBuf, Vec<Breakpoint>>,
    /// Where the engine stops (res:// path, line from 1), with the condition or an empty text.
    places: Places,
    /// Where the game stopped, as the file and line a person edits.
    pub stopped: Option<(PathBuf, u32)>,
    shown: Option<Paused>,
    /// When Code was asked to save before a play or a build.
    saving: Option<Instant>,
    play_when_saved: Option<Option<String>>,
    asked_at: Option<Instant>,
    /// The game Code knows is open here.
    open: Option<OpenGame>,
}

/// The engine places of these breakpoints. A line that writes no GDScript has none.
fn places_of(
    root: &Path,
    breakpoints: &HashMap<PathBuf, Vec<Breakpoint>>,
    text_of: impl Fn(&Path) -> Option<String>,
    ember: Option<&crate::lang::dot_ember::Game>,
) -> Places {
    let mut places = Places::new();
    for (path, points) in breakpoints.iter().filter(|(path, _)| path.starts_with(root)) {
        let Some(text) = text_of(path) else { continue };
        let lines: Vec<u32> = points.iter().map(|point| point.line).collect();
        for (point, at) in points.iter().zip(project::engine_places(root, path, &text, &lines, ember)) {
            if let Some(at) = at {
                places.insert(at, point.condition.trim().to_string());
            }
        }
    }
    places
}

/// What the debugger must change: each place, and whether it stops there now.
fn place_changes(before: &Places, now: &Places) -> Vec<((String, i64), bool)> {
    let gone = before.keys().filter(|at| !now.contains_key(*at)).map(|at| (at.clone(), false));
    let new = now.keys().filter(|at| !before.contains_key(*at)).map(|at| (at.clone(), true));
    gone.chain(new).collect()
}

fn debug_command(step: Step) -> &'static str {
    match step {
        Step::Continue => "continue",
        Step::Over => "next",
        Step::Into => "step",
        Step::Out => "out",
    }
}

fn no_answer(why: &str) -> Value {
    json!({"ok": false, "err": why})
}

impl Engine {
    pub(super) fn hear_code(&mut self) {
        let Some(root) = self.project() else { return };
        for message in scripting::for_forge(&root) {
            match message {
                ToForge::Ask { id, question } => self.ask_engine(id, question),
                ToForge::Saved { file, before, after, undo } => {
                    if !undo {
                        self.record_text(&file, &before, &after);
                    }
                    self.script_written(&file, &after);
                }
                ToForge::Breakpoints(all) => {
                    self.xf.x.code.breakpoints = all;
                    self.place_breakpoints();
                }
                ToForge::Step(step) => self.run(Act::Debug(debug_command(step))),
                ToForge::Renamed(renamed) => self.name_changed(&renamed),
                ToForge::Moved { from, to: Some(to) } => {
                    self.after_rename(&root, &from, &to);
                    self.record_rename(&from, &to);
                }
                ToForge::Moved { from, to: None } => {
                    self.forget_deleted(&from);
                    self.scan_files();
                }
                ToForge::Play if self.host.as_ref().is_some_and(|h| h.is_ready()) => self.play(None),
                ToForge::Play => self.pending_play = Some(None),
                ToForge::Stop => self.stop_playing(),
            }
        }
    }

    /// While Code or another module is on screen.
    pub(super) fn run_hidden(&mut self, ctx: &egui::Context) {
        if self.host.is_some() || self.starting.is_some() {
            self.pump(ctx);
        } else {
            self.hear_code();
            self.tell_code(ctx);
        }
        if self.xf.x.code.asked_at.is_some_and(|at| at.elapsed() > REST_AFTER) {
            self.xf.x.code.asked_at = None;
            self.rest(true);
        } else if self.xf.x.code.asked_at.is_some() {
            ctx.request_repaint_after(REST_AFTER);
        }
    }

    /// Runs after the engine's news of the frame: where the game stopped, what the engine does, and a Play that waited for Code to save.
    pub(super) fn tell_code(&mut self, ctx: &egui::Context) {
        self.ember_tick();
        self.answer_runs(ctx);
        self.tell_paused();
        let root = self.project();
        if self.xf.x.code.open.as_ref().map(|game| &game.root) != root.as_ref() {
            self.xf.x.code.open = root.map(|root| OpenGame { root });
        }
        let state = EngineState {
            ready: self.host.as_ref().is_some_and(|h| h.is_ready()),
            playing: self.playing,
            warnings: self.xf.x.lint.settings_stamp.filter(|_| self.xf.x.lint.settings_sent),
        };
        if let Some(game) = &self.xf.x.code.open {
            game.publish(state);
        }
        if self.xf.x.code.play_when_saved.is_some()
            && self.code_saved(ctx)
            && let Some(path) = self.xf.x.code.play_when_saved.take()
        {
            self.play_saved(path);
        }
    }

    fn code_unsaved(&self) -> bool {
        self.project().is_some_and(|root| scripting::has_unsaved(&root))
    }

    /// True once Code has nothing left to save, or did not manage in time. Until then it asks Code to save, so call it again next frame.
    pub(super) fn code_saved(&mut self, ctx: &egui::Context) -> bool {
        let late = self.xf.x.code.saving.is_some_and(|since| since.elapsed() > SAVE_WAIT);
        if late || !self.code_unsaved() {
            self.xf.x.code.saving = None;
            return true;
        }
        if self.xf.x.code.saving.is_none() {
            self.xf.x.code.saving = Some(Instant::now());
            self.save_code();
        }
        ctx.request_repaint();
        false
    }

    /// Code has text that is not on disk: play once it is saved. False when there is nothing to wait for.
    pub(super) fn save_code_then_play(&mut self, path: &Option<String>) -> bool {
        let wait = self.code_unsaved();
        if wait {
            self.xf.x.code.play_when_saved = Some(path.clone());
        }
        wait
    }

    /// Asks Code to save this game's files.
    pub(super) fn save_code(&self) {
        if self.code_unsaved() {
            mailbox::send(ToCode::SaveAll);
        }
    }

    fn ask_engine(&mut self, id: u64, question: Question) {
        let Some(host) = self.host.as_mut().filter(|h| h.is_ready()) else {
            mailbox::send(ToCode::Answer { id, reply: no_answer("The engine is not running yet") });
            return;
        };
        self.xf.x.code.asked_at = Some(Instant::now());
        let shader = matches!(question, Question::Shader(_));
        let (method, args) = match question {
            Question::Complete(p) => ("complete", json!([p.source, p.res, p.line, p.column])),
            Question::Hint(p) => ("hint", json!([p.source, p.res, p.line, p.column])),
            Question::Lookup(p, symbol) => ("lookup", json!([p.source, p.res, p.line, p.column, symbol])),
            Question::Lint { source, res } => ("lint", json!([source, res])),
            Question::ClassInfo(class) => ("class_info", json!([class])),
            Question::Evaluate(text) => ("evaluate", json!([text])),
            Question::Shader(code) => ("shader_preview", json!([code])),
            Question::EditorScript(source) => {
                let Some(script) = addons::editor_script(&source) else {
                    mailbox::send(ToCode::Answer { id, reply: no_answer("This script does not extend EditorScript") });
                    return;
                };
                self.need_refresh = true;
                ("editor_script", json!([script]))
            }
            Question::Run(source) => {
                let reply = host.eval(&source);
                self.xf.x.code.runs.push((id, reply));
                return;
            }
        };
        // A resting engine draws, and answers, only a few times a second.
        self.rest(false);
        self.call(method, args, Rk::ForCode { id, shader });
    }

    pub(super) fn answer_code(&mut self, id: u64, shader: bool, mut reply: Value) {
        if shader && let Some(answer) = reply.as_object_mut() {
            let mut errors: Vec<String> =
                self.visible_log().into_iter().rev().filter(|l| l.starts_with("SHADER ERROR")).take(SHADER_ERRORS).collect();
            errors.reverse();
            answer.insert("errors".into(), json!(errors));
        }
        mailbox::send(ToCode::Answer { id, reply });
    }

    fn answer_runs(&mut self, ctx: &egui::Context) {
        self.xf.x.code.runs.retain(|(id, run)| {
            let reply = match run.try_recv() {
                Ok(text) => json!({"ok": true, "result": text}),
                Err(mpsc::TryRecvError::Disconnected) => no_answer("The engine stopped"),
                Err(mpsc::TryRecvError::Empty) => return true,
            };
            mailbox::send(ToCode::Answer { id: *id, reply });
            false
        });
        if !self.xf.x.code.runs.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    /// The engine stops: whoever waits for it gets an answer.
    pub(super) fn drop_questions(&mut self) {
        let asked = self.pending.iter().filter_map(|(_, k)| if let Rk::ForCode { id, .. } = k { Some(*id) } else { None });
        let runs = self.xf.x.code.runs.iter().map(|(id, _)| *id);
        for id in asked.chain(runs) {
            mailbox::send(ToCode::Answer { id, reply: no_answer("The engine stopped") });
        }
        self.xf.x.code.runs.clear();
    }

    /// Godot named a line (res:// path, counted from 1): Code shows it as where the game stopped.
    pub(super) fn show_stop(&mut self, res: &str, line: i64) {
        let Some(root) = self.project() else { return };
        self.xf.x.code.stopped = Some(project::source_place(&root, res, line, scripting::text_of));
        self.xf.x.code.shown = None;
        crate::modules::request_tab("code");
    }

    fn tell_paused(&mut self) {
        if self.paused.is_none() {
            self.xf.x.code.stopped = None;
        }
        let now = self.paused.as_ref().filter(|p| p.cond.is_none()).zip(self.xf.x.code.stopped.as_ref()).map(|(p, (file, line))| {
            // They arrive one message each: tell them together.
            let vars = if p.vars.len() < p.want_vars || !p.boxed.is_empty() {
                vec![]
            } else {
                p.vars.iter().map(|v| (v.0.clone(), v.2.clone())).collect()
            };
            Paused { file: file.clone(), line: *line, vars, error: p.error.clone() }
        });
        if now != self.xf.x.code.shown {
            self.xf.x.code.shown = now.clone();
            if let Some(root) = self.project() {
                mailbox::send(ToCode::Paused { root, at: now });
            }
        }
    }

    /// The condition of the breakpoint at this engine place.
    pub(super) fn stop_condition(&self, res: &str, line: i64) -> Option<String> {
        self.xf.x.code.places.get(&(res.to_string(), line)).filter(|c| !c.is_empty()).cloned()
    }

    fn send_breakpoint(&self, (res, line): (String, i64), on: bool) {
        if let Some(d) = self.dbg.as_ref().filter(|d| d.is_connected()) {
            d.send("breakpoint", vec![dbg::Var::Str(res), dbg::Var::Int(line), dbg::Var::Bool(on)]);
        }
    }

    pub(super) fn place_breakpoints(&mut self) {
        let Some(root) = self.project() else { return };
        let now = places_of(&root, &self.xf.x.code.breakpoints, scripting::text_of, self.xf.x.ember.game.as_ref());
        for (at, on) in place_changes(&self.xf.x.code.places, &now) {
            self.send_breakpoint(at, on);
        }
        self.xf.x.code.places = now;
    }

    /// A game just connected to the debugger: it knows no breakpoint yet.
    pub(super) fn sync_breakpoints(&mut self) {
        if let Some(d) = &self.dbg {
            d.send("set_skip_breakpoints", vec![dbg::Var::Bool(false)]);
        }
        self.xf.x.code.places.clear();
        self.place_breakpoints();
    }

    fn name_changed(&mut self, renamed: &Renamed) {
        let (old, new) = (&renamed.old, &renamed.new);
        for res in &renamed.exported_by {
            self.call("rename_export", json!([old, new, res]), Rk::Quiet);
        }
        let script = renamed.script.as_deref().unwrap_or("");
        self.call("rename_connections", json!([old, new, script]), Rk::Quiet);
    }

    /// Opens a script or text file in Code, or in the program the user chose for them.
    pub(super) fn open_text(&mut self, file: &Path, at: Option<(usize, usize)>) {
        if external::choice().on_open {
            match external::open(file, at.map_or(0, |(line, _)| line)) {
                Ok(()) => return,
                Err(why) => notify(Level::Error, format!("{why:#}")),
            }
        }
        let folder = self.project().or_else(|| file.parent().map(Path::to_path_buf));
        if let Some(folder) = folder {
            scripting::open_in_code(&folder, file, at);
        }
    }

    pub(super) fn show_code(&mut self) {
        if let Some(root) = self.project() {
            mailbox::send(ToCode::Open { root, file: None, at: None });
        }
        crate::modules::request_tab("code");
    }

    /// The reference of Ember, Kiln and Godot is in Code.
    pub(super) fn show_reference(&mut self, page: Option<gdscript::docs::Target>) {
        self.show_code();
        mailbox::send(ToCode::Reference(page));
    }

    /// Changes a script for the user, as one step they can undo.
    pub(super) fn change_script(&mut self, file: &Path, text: String) -> anyhow::Result<()> {
        if scripting::unsaved_text(file).is_some() {
            // Code saves it and tells Forge.
            return scripting::write(file, text, false);
        }
        let before = crate::util::files::read_or_empty(file)?;
        self.write_script(file, &text)?;
        self.record_text(file, &before, &text);
        Ok(())
    }

    /// A signal was connected to this method: the script gets it, when it has none, and Code shows it.
    pub(super) fn add_handler(&mut self, script: &str, method: &str, args: &str) {
        let Some(root) = self.project() else { return };
        if !(script.ends_with(".gd") || dot_ember::is_ember(Path::new(script))) || script.contains("::") {
            return;
        }
        let file = project::source_file(&root.join(script.trim_start_matches("res://")));
        let text = scripting::text_of(&file).unwrap_or_default();
        if project::style_of(&file, &text) == gdscript::Style::Cs {
            let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            notify(Level::Info, format!("Connected. Add a {method} method to {name} to handle it"));
            return;
        }
        let added = wiring::with_method(&file, &text, method, args).and_then(|next| match next {
            Some(next) => self.change_script(&file, next.clone()).map(|()| Some(next)),
            None => Ok(None),
        });
        let now = match added {
            Ok(Some(next)) => {
                notify(Level::Success, format!("Added {method}() to the script"));
                next
            }
            Ok(None) => text,
            Err(why) => {
                notify(Level::Error, format!("{why:#}"));
                return;
            }
        };
        let line = now.lines().position(|l| l.contains(&format!("{method}(")));
        self.open_text(&file, line.map(|line| (line, 1)));
    }

    /// Writes a script and everything that follows from it, without a step to undo. Text being edited in Code is written by Code.
    pub(super) fn write_script(&mut self, file: &Path, text: &str) -> anyhow::Result<()> {
        let in_code = scripting::unsaved_text(file).is_some();
        scripting::write(file, text.to_string(), true)?;
        if in_code {
            return Ok(());
        }
        if file.extension().is_some_and(|e| e == "kn")
            && let Err(d) = project::compile_to_disk(file, text)
        {
            notify(Level::Error, format!("Line {}: {}", d.line + 1, d.msg));
        }
        self.script_written(file, text);
        Ok(())
    }

    /// A text file of the game is on disk with this text: the engine and the running game read it again.
    fn script_written(&mut self, file: &Path, text: &str) {
        if !self.project().is_some_and(|root| file.starts_with(root)) {
            return;
        }
        if dot_ember::is_ember(file) {
            // The engine and the game read it once it is compiled.
            self.ember_changed();
            return;
        }
        self.scan_project_classes();
        if csharp_ui::is_cs_path(file) {
            self.cs_saved(file);
            return;
        }
        let res = self.res_of(&project::runs_as(file));
        if project::is_script(file) {
            self.request_project_lint(file, text);
            self.place_breakpoints();
            if self.host.as_ref().is_some_and(|h| h.is_ready()) {
                self.call("hot_reload", json!([[res]]), if self.playing { Rk::Quiet } else { Rk::Mut });
            }
        }
        if let Some(game) = self.game_host.as_mut() {
            game.greload(&res);
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/script/code_link/tests.rs"]
mod tests;
