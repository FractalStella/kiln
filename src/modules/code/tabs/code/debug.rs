use super::{Code, docks, run};
use crate::csharp::debugger;
use crate::lang::dap_client::DapClient;
use crate::lang::debug::{Breakpoint, Session, State, Var};
use crate::ui::dialog::{Answer, Dialog};
use crate::ui::theme;
use eframe::egui::{self, Key, Modifiers, RichText, vec2};
use serde_json::json;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// From the line's number to the breakpoint card: right of the gutter and under the line.
const CARD_OFFSET: egui::Vec2 = vec2(theme::size::INSET * 3.0, theme::size::ROW);

#[derive(Default)]
pub struct DebugUi {
    /// The text the breakpoints of each open file refer to.
    bp_text: HashMap<PathBuf, String>,
    /// What the running debugger calls "every exception" and "unhandled ones".
    filters: (String, String),
    pub session: Option<Session>,
    pub bps: HashMap<PathBuf, Vec<Breakpoint>>,
    pub edit: Option<(PathBuf, Breakpoint)>,
    /// Where the card of `edit` opens.
    pub edit_at: Option<egui::Pos2>,
    pub watch: Vec<String>,
    pub watch_input: String,
    pub console: Vec<String>,
    pub console_input: String,
    pub on_exceptions: bool,
    pub building: Option<run::Runner>,
    pub build_lines: Vec<String>,
    pub want: bool,
    pub shown_stop: Option<(PathBuf, u32, usize)>,
    pub cargo: bool,
    pub godot: bool,
}

pub struct Target {
    pub adapter: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub id: String,
    pub launch: serde_json::Value,
    pub label: String,
    pub filters: (String, String),
}

pub fn exe_from_cargo(lines: &[String]) -> Option<PathBuf> {
    lines.iter().rev().find_map(|l| {
        let v: serde_json::Value = serde_json::from_str(l.trim()).ok()?;
        if v["reason"] != "compiler-artifact" {
            return None;
        }
        v["executable"].as_str().map(PathBuf::from)
    })
}

pub fn lldb_dap() -> Option<PathBuf> {
    ["lldb-dap", "lldb-vscode", "lldb-dap-19", "lldb-dap-20", "lldb-dap-21", "lldb-dap-22"]
        .iter()
        .find_map(|n| crate::lang::servers::on_path(n))
}

pub fn python() -> Option<PathBuf> {
    ["python3", "python"].iter().find_map(|n| crate::lang::servers::on_path(n))
}

pub fn dll_from_build(lines: &[String]) -> Option<PathBuf> {
    lines.iter().rev().find_map(|l| {
        let (_, path) = l.split_once(" -> ")?;
        let path = path.trim();
        path.to_ascii_lowercase().ends_with(".dll").then(|| PathBuf::from(path))
    })
}

impl Code {
    pub(super) fn debugging(&self) -> bool {
        self.dbg.session.as_ref().is_some_and(|s| s.state != State::Ended) || self.dbg.building.is_some() || self.dbg.want
    }

    pub(super) fn debug_start(&mut self, ctx: &egui::Context) {
        let Some(root) = self.root.clone() else { return };
        if self.play_game() || self.blocked() {
            return;
        }
        let file = self.current().map(|d| d.path.clone());
        let Some(project) = super::run::find_csproj_for(&root, file.as_deref()) else {
            if root.join("Cargo.toml").is_file() {
                self.debug_cargo(ctx, root);
            } else if let Some(f) = file.filter(|f| f.extension().is_some_and(|e| e == "py")) {
                self.debug_python(ctx, root, f);
            } else {
                self.output
                    .push("Debugging works for a .csproj or Cargo.toml folder and for .py files, so this runs without the debugger".into());
                self.run(ctx);
            }
            return;
        };
        let Some(setup) = crate::csharp::setup() else { return };
        self.dbg.godot = root.join(crate::project::godot::GAME_FILE).is_file();
        if self.dbg.godot && !setup.engine_binary().is_file() {
            self.output
                .push("Debugging a Godot C# game needs the C# edition of the engine. Settings, under Extra tools, can add it".into());
            self.show_panel(docks::OUTPUT);
            return;
        }
        if !setup.dotnet_binary().is_file() {
            self.output.push("C# is not installed. Settings, under Extra tools, can add it".into());
            self.show_panel(docks::OUTPUT);
            return;
        }
        if debugger::binary(&setup).is_none() {
            self.dbg.want = true;
            if debugger::job() != debugger::Job::Busy {
                self.output.push(format!("Getting the debugger (netcoredbg {})", debugger::VERSION));
                let wake = ctx.clone();
                debugger::start_install(setup, move || wake.request_repaint());
            }
            self.show_panel(docks::OUTPUT);
            return;
        }
        self.debug_stop();
        self.save_all();
        self.section_break();
        self.output.push(format!("> dotnet build {}", project.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
        let plan = run::Plan {
            program: setup.dotnet_binary(),
            args: vec!["build".into(), project.display().to_string(), "-c".into(), "Debug".into(), "-nologo".into()],
            dir: root,
            dotnet: true,
            label: "dotnet build".into(),
        };
        let wake = ctx.clone();
        match run::Runner::start(&plan, None, move || wake.request_repaint()) {
            Ok(r) => {
                self.dbg.building = Some(r);
                self.dbg.build_lines.clear();
                self.show_panel(docks::OUTPUT);
            }
            Err(e) => self.output.push(format!("Could not build: {e}")),
        }
    }

    fn debug_launch(&mut self, ctx: &egui::Context, dll: PathBuf) {
        let (Some(root), Some(setup)) = (self.root.clone(), crate::csharp::setup()) else { return };
        let Some(bin) = debugger::binary(&setup) else { return };
        let env: Vec<(String, String)> = setup.env().into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        let label = dll.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let launch = json!({
            "name": ".NET", "type": "coreclr", "request": "launch", "program": dll, "args": [],
            "cwd": root, "stopAtEntry": false, "console": "internalConsole", "justMyCode": true,
        });
        self.launch_target(
            ctx,
            Target {
                adapter: bin,
                args: vec!["--interpreter=vscode".into()],
                env,
                id: "coreclr".into(),
                launch,
                label,
                filters: ("all".into(), "user-unhandled".into()),
            },
        );
    }

    fn debug_game(&mut self, ctx: &egui::Context) {
        let (Some(root), Some(setup)) = (self.root.clone(), crate::csharp::setup()) else { return };
        let Some(bin) = debugger::binary(&setup) else { return };
        let launcher = match setup.write_launcher() {
            Ok(p) => p,
            Err(e) => {
                self.output.push(format!("Could not start the game: {e}"));
                return;
            }
        };
        let plan = run::Plan {
            program: launcher,
            args: vec!["--path".into(), root.display().to_string()],
            dir: root.clone(),
            dotnet: false,
            label: "game".into(),
        };
        let wake = ctx.clone();
        let game = match run::Runner::start(&plan, None, move || wake.request_repaint()) {
            Ok(r) => r,
            Err(e) => {
                self.output.push(format!("Could not start the game: {e}"));
                return;
            }
        };
        let pid = game.pid();
        self.runner = Some(game);
        let env: Vec<(String, String)> = setup.env().into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        let launch = json!({ "name": "Godot", "type": "coreclr", "request": "attach", "processId": pid, "justMyCode": true });
        self.launch_target(
            ctx,
            Target {
                adapter: bin,
                args: vec!["--interpreter=vscode".into()],
                env,
                id: "coreclr".into(),
                launch,
                label: "the game".into(),
                filters: ("all".into(), "user-unhandled".into()),
            },
        );
    }

    fn launch_target(&mut self, ctx: &egui::Context, t: Target) {
        let wake = ctx.clone();
        let client = match DapClient::spawn(t.adapter, &t.args, t.env, move || wake.request_repaint()) {
            Ok(c) => c,
            Err(e) => {
                self.output.push(format!("Could not start the debugger: {e}"));
                return;
            }
        };
        let bps = self.dbg.bps.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        let filters = if self.dbg.on_exceptions { vec![t.filters.0.clone()] } else { vec![t.filters.1.clone()] };
        let filters = filters.into_iter().filter(|f| !f.is_empty()).collect();
        self.dbg.filters = t.filters.clone();
        self.dbg.session = Some(Session::start(client, &t.id, t.launch, bps, filters));
        self.dbg.shown_stop = None;
        self.output.push(format!("> debugging {}", t.label));
        self.show_panel(docks::DEBUG);
    }

    fn debug_cargo(&mut self, ctx: &egui::Context, root: PathBuf) {
        if lldb_dap().is_none() {
            self.output.push("Debugging Rust needs lldb-dap (it comes with LLVM)".into());
            self.show_panel(docks::OUTPUT);
            return;
        }
        self.debug_stop();
        self.save_all();
        self.section_break();
        self.output.push("> cargo build".into());
        let plan = run::Plan {
            program: "cargo".into(),
            args: vec!["build".into(), "--message-format=json-render-diagnostics".into()],
            dir: root,
            dotnet: false,
            label: "cargo build".into(),
        };
        let wake = ctx.clone();
        match run::Runner::start(&plan, None, move || wake.request_repaint()) {
            Ok(r) => {
                self.dbg.building = Some(r);
                self.dbg.build_lines.clear();
                self.dbg.cargo = true;
                self.show_panel(docks::OUTPUT);
            }
            Err(e) => self.output.push(format!("Could not build: {e}")),
        }
    }

    fn debug_native(&mut self, ctx: &egui::Context, exe: PathBuf) {
        let (Some(root), Some(adapter)) = (self.root.clone(), lldb_dap()) else { return };
        let label = exe.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let launch = json!({ "name": "native", "type": "lldb-dap", "request": "launch", "program": exe, "args": [], "cwd": root, "stopOnEntry": false });
        self.launch_target(
            ctx,
            Target {
                adapter,
                args: vec![],
                env: vec![],
                id: "lldb-dap".into(),
                launch,
                label,
                filters: ("cpp_throw".into(), String::new()),
            },
        );
    }

    fn debug_python(&mut self, ctx: &egui::Context, root: PathBuf, file: PathBuf) {
        let Some(py) = python() else {
            self.output.push("Debugging Python needs python3 with debugpy (pip install debugpy)".into());
            return;
        };
        self.debug_stop();
        self.save_all();
        self.section_break();
        let label = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let launch = json!({ "name": "python", "type": "debugpy", "request": "launch", "program": file, "cwd": root, "console": "internalConsole", "justMyCode": true });
        self.launch_target(
            ctx,
            Target {
                adapter: py,
                args: vec!["-m".into(), "debugpy.adapter".into()],
                env: vec![],
                id: "debugpy".into(),
                launch,
                label,
                filters: ("raised".into(), "uncaught".into()),
            },
        );
    }

    pub(super) fn debug_stop(&mut self) {
        if let Some(b) = &mut self.dbg.building {
            b.stop();
        }
        self.dbg.building = None;
        self.dbg.want = false;
        if let Some(s) = &mut self.dbg.session {
            s.stop();
        }
        if self.dbg.session.is_some() {
            if let Some(r) = &mut self.runner {
                r.stop();
            }
            self.runner = None;
        }
        self.dbg.session = None;
    }

    pub(super) fn pump_debug(&mut self, ctx: &egui::Context) {
        if self.dbg.want {
            match debugger::job() {
                debugger::Job::Done => {
                    self.dbg.want = false;
                    self.output.push("The debugger is ready".into());
                    self.debug_start(ctx);
                }
                debugger::Job::Failed(e) => {
                    self.dbg.want = false;
                    self.output.push(format!("Could not get the debugger: {e}"));
                }
                _ => ctx.request_repaint_after(std::time::Duration::from_millis(300)),
            }
        }
        if let Some(b) = &mut self.dbg.building {
            let more = b.take_lines();
            self.dbg.build_lines.extend(more.iter().cloned());
            self.output.extend(more.into_iter().filter(|l| !l.starts_with('{')));
            if let Some(code) = b.finished() {
                let more = b.take_lines();
                self.dbg.build_lines.extend(more.iter().cloned());
                self.output.extend(more.into_iter().filter(|l| !l.starts_with('{')));
                self.dbg.building = None;
                if std::mem::take(&mut self.dbg.cargo) {
                    match (code, exe_from_cargo(&self.dbg.build_lines)) {
                        (Some(0), Some(exe)) => self.debug_native(ctx, exe),
                        (Some(0), None) => self.output.push("The build made no program to run".into()),
                        _ => self.output.push("The build failed".into()),
                    }
                    return;
                }
                if std::mem::take(&mut self.dbg.godot) {
                    if code == Some(0) {
                        self.debug_game(ctx);
                    } else {
                        self.output.push("The build failed, see Problems".into());
                        self.show_panel(docks::PROBLEMS);
                    }
                    return;
                }
                match (code, dll_from_build(&self.dbg.build_lines)) {
                    (Some(0), Some(dll)) => self.debug_launch(ctx, dll),
                    (Some(0), None) => self.output.push("The build did not say where the program is".into()),
                    _ => {
                        self.output.push("The build failed, see Problems".into());
                        self.show_panel(docks::PROBLEMS);
                    }
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
        }
        let Some(s) = &mut self.dbg.session else { return };
        s.pump();
        for (cat, line) in std::mem::take(&mut s.output) {
            if cat != "telemetry" {
                self.output.push(line);
            }
        }
        if s.state == State::Ended {
            let code = s.exit_code;
            self.dbg.session = None;
            self.output.push(match code {
                Some(c) => format!("The program ended with code {c}"),
                None => "The debugger stopped".into(),
            });
            return;
        }
        if s.state == State::Paused {
            let watch = self.dbg.watch.clone();
            // Once per stop: a watch such as `i++` would otherwise run again with every answer.
            for w in &watch {
                if !s.evals.contains_key(w) {
                    s.evaluate(w, "watch");
                }
            }
            if let Some(f) = s.top().cloned() {
                let key = (f.file.clone().unwrap_or_default(), f.line, s.frames.len());
                if self.dbg.shown_stop.as_ref() != Some(&key) {
                    self.dbg.shown_stop = Some(key);
                    self.show_panel(docks::DEBUG);
                    if let Some(file) = f.file.filter(|p| p.is_file()) {
                        self.open_file(&file, Some((f.line as usize, f.col as usize)));
                    }
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
            }
        } else {
            self.dbg.shown_stop = None;
        }
    }

    pub(super) fn exec_line(&self, path: &Path) -> Option<u32> {
        if let Some(paused) = self.godot.paused.as_ref().filter(|p| p.file == path) {
            return Some(paused.line);
        }
        let s = self.dbg.session.as_ref().filter(|s| s.state == State::Paused)?;
        let f = s.top()?;
        (f.file.as_deref() == Some(path)).then_some(f.line)
    }

    pub(super) fn data_tip(&mut self, word: &str) -> Option<String> {
        let s = self.dbg.session.as_mut().filter(|s| s.state == State::Paused)?;
        if word.is_empty() {
            return None;
        }
        if !s.evals.contains_key(word) {
            s.evaluate(word, "hover");
        }
        s.evals.get(word).map(|v| format!("{word} = {v}"))
    }

    pub(super) fn sync_doc_breakpoints(&mut self) {
        let Some(d) = self.docs.get_mut(self.cur) else { return };
        let list = self.dbg.bps.get(&d.path).cloned().unwrap_or_default();
        d.breakpoints = list.iter().map(|b| b.line).collect();
        d.special = list.iter().filter(|b| b.special()).map(|b| b.line).collect();
    }

    pub(super) fn toggled_breakpoint(&mut self, line: u32) {
        let Some(path) = self.docs.get(self.cur).map(|d| d.path.clone()) else { return };
        let list = self.dbg.bps.entry(path.clone()).or_default();
        if let Some(i) = list.iter().position(|b| b.line == line) {
            list.remove(i);
        } else {
            list.push(Breakpoint::at(line));
            list.sort_by_key(|b| b.line);
        }
        self.push_breakpoints(&path);
    }

    /// Breakpoints stay on their lines when lines are added or removed above them.
    pub(super) fn follow_breakpoints(&mut self) {
        let mut moved = vec![];
        for d in &self.docs {
            let Some(list) = self.dbg.bps.get_mut(&d.path) else {
                self.dbg.bp_text.remove(&d.path);
                continue;
            };
            match self.dbg.bp_text.get(&d.path) {
                Some(old) if *old == d.text => continue,
                Some(old) => {
                    list.retain_mut(|b| {
                        let mut line = std::collections::BTreeSet::from([b.line as usize]);
                        crate::ui::code::fold::shift_marks(old, &d.text, &mut line);
                        line.first().map(|l| b.line = *l as u32).is_some()
                    });
                    moved.push(d.path.clone());
                }
                None => {}
            }
            self.dbg.bp_text.insert(d.path.clone(), d.text.clone());
        }
        let docs = &self.docs;
        self.dbg.bp_text.retain(|p, _| docs.iter().any(|d| d.path == *p));
        for path in moved {
            self.push_breakpoints(&path);
        }
    }

    fn push_breakpoints(&mut self, path: &Path) {
        let list = self.dbg.bps.get(path).cloned().unwrap_or_default();
        if list.is_empty() {
            self.dbg.bps.remove(path);
        }
        if let Some(s) = &mut self.dbg.session {
            s.set_breakpoints(path, list);
        }
    }

    /// Opens the card of the breakpoint on `line`, beside the place `at` on screen.
    pub(super) fn edit_breakpoint(&mut self, line: u32, at: Option<egui::Pos2>) {
        let Some(path) = self.docs.get(self.cur).map(|d| d.path.clone()) else { return };
        let b = self.dbg.bps.get(&path).and_then(|l| l.iter().find(|b| b.line == line)).cloned().unwrap_or_else(|| Breakpoint::at(line));
        self.dbg.edit = Some((path, b));
        self.dbg.edit_at = at;
    }

    pub(super) fn debug_keys(&mut self, ctx: &egui::Context) {
        let kc = |m: Modifiers, k: Key| super::take_key(ctx, m, k);
        if kc(Modifiers::COMMAND | Modifiers::SHIFT, Key::F5) {
            self.debug_stop();
            self.debug_start(ctx);
        }
        if kc(Modifiers::SHIFT, Key::F5) {
            if self.debugging() {
                self.debug_stop();
                self.output.push("Stopped".into());
            } else {
                self.stop();
            }
        }
        if kc(Modifiers::COMMAND, Key::F5) {
            self.run(ctx);
        }
        if kc(Modifiers::NONE, Key::F5) {
            match &mut self.dbg.session {
                Some(s) if s.state == State::Paused => s.go(),
                Some(s) if s.state == State::Running => {}
                _ => self.debug_start(ctx),
            }
        }
        if kc(Modifiers::NONE, Key::F6) {
            if let Some(s) = &mut self.dbg.session {
                s.pause();
            }
        }
        let Some(s) = self.dbg.session.as_mut().filter(|s| s.state == State::Paused) else { return };
        if kc(Modifiers::NONE, Key::F10) {
            s.step_over();
        }
        if kc(Modifiers::NONE, Key::F11) {
            s.step_in();
        }
        if kc(Modifiers::SHIFT, Key::F11) {
            s.step_out();
        }
        if kc(Modifiers::COMMAND, Key::F10) {
            self.run_to_cursor();
        }
    }

    pub(super) fn run_to_cursor(&mut self) {
        if let Some(d) = self.docs.get(self.cur) {
            let (line, _) = crate::ui::code::text::line_col(&d.text, d.cursor);
            let path = d.path.clone();
            if let Some(s) = &mut self.dbg.session {
                s.run_to(&path, line as u32);
            }
        }
    }

    pub(super) fn breakpoint_window(&mut self, ctx: &egui::Context) {
        let Some((path, mut b)) = self.dbg.edit.clone() else { return };
        // Beside its line, never over it.
        let at = self.dbg.edit_at.unwrap_or_else(|| ctx.content_rect().center()) + CARD_OFFSET;
        let form = Dialog::new(format!("Breakpoint, line {}", b.line + 1))
            .at(at)
            .main("Save")
            .other("Remove", "Take the breakpoint off this line");
        let answer = form.show(ctx, |ui, _| {
            // Godot's own debugger, which stops in scripts, knows conditions only.
            let all = !crate::gdscript::project::is_forges(&path);
            let fields = [
                ("Only when", "e.g. count > 3", "The program stops only when this is true", &mut b.condition),
                ("After hits", "e.g. 5", "Stop only after the line ran this many times", &mut b.hit),
                ("Log message", "e.g. total is {total}", "Print this instead of stopping. {name} shows a value", &mut b.log),
            ];
            for (label, example, tip, value) in fields.into_iter().take(if all { 3 } else { 1 }) {
                ui.label(RichText::new(label).color(theme::TEXT_SECONDARY)).on_hover_text(tip);
                ui.add(crate::theme::kit::TextEdit::singleline(value).hint_text(example).desired_width(f32::INFINITY));
            }
        });
        if matches!(answer, Answer::Main | Answer::Other(_)) {
            let list = self.dbg.bps.entry(path.clone()).or_default();
            list.retain(|x| x.line != b.line);
            if answer == Answer::Main {
                list.push(b.clone());
                list.sort_by_key(|x| x.line);
            }
            self.push_breakpoints(&path);
        }
        self.dbg.edit = answer.waiting().then_some((path, b));
    }

    pub(super) fn debug_ui(&mut self, ui: &mut egui::Ui) {
        if self.godot.paused.is_some() {
            self.paused_ui(ui);
            return;
        }
        let state = self.dbg.session.as_ref().map(|s| s.state);
        let ctx = ui.ctx().clone();
        let mut act: Option<&str> = None;
        ui.horizontal(|ui| {
            let paused = state == Some(State::Paused);
            let running = state == Some(State::Running);
            if state.is_none() || state == Some(State::Ended) {
                if self.dbg.building.is_some() || self.dbg.want {
                    ui.label(RichText::new("Building").color(theme::TEXT_MUTED));
                } else if theme::icon_btn(ui, "play", "Start debugging  (F5)").clicked() {
                    act = Some("start");
                }
            } else {
                theme::enabled_group(ui, paused, "The program has to be paused first", |ui| {
                    if theme::icon_btn(ui, "play", "Continue  (F5)").clicked() {
                        act = Some("go");
                    }
                });
                theme::enabled_group(ui, running, "The program is already paused", |ui| {
                    if theme::icon_btn(ui, "pause", "Pause  (F6)").clicked() {
                        act = Some("pause");
                    }
                });
                ui.separator();
                theme::enabled_group(ui, paused, "The program has to be paused first", |ui| {
                    if theme::icon_btn(ui, "step_over", "Step over  (F10)").clicked() {
                        act = Some("over");
                    }
                    if theme::icon_btn(ui, "step_into", "Step into  (F11)").clicked() {
                        act = Some("in");
                    }
                    if theme::icon_btn(ui, "step_out", "Step out  (Shift+F11)").clicked() {
                        act = Some("out");
                    }
                });
                ui.separator();
                if theme::icon_btn(ui, "refresh", "Restart  (Ctrl+Shift+F5)").clicked() {
                    act = Some("restart");
                }
                if theme::icon_btn(ui, "stop", "Stop  (Shift+F5)").clicked() {
                    act = Some("stop");
                }
            }
            if crate::theme::kit::checkbox(ui, &mut self.dbg.on_exceptions, "Stop on every exception").changed() {
                // Each debugger has its own names for them.
                let (every, unhandled) = &self.dbg.filters;
                let filter = if self.dbg.on_exceptions { every } else { unhandled };
                let filters = if filter.is_empty() { vec![] } else { vec![filter.clone()] };
                if let Some(s) = &mut self.dbg.session {
                    s.set_exceptions(filters);
                }
            }
            if let Some(s) = self.dbg.session.as_ref().filter(|s| s.state == State::Paused && !s.reason.is_empty()) {
                ui.label(RichText::new(&s.reason).color(theme::ACCENT));
            }
        });
        match act {
            Some("start") => self.debug_start(&ctx),
            Some("restart") => {
                self.debug_stop();
                self.debug_start(&ctx);
            }
            Some("stop") => self.debug_stop(),
            Some(a) => {
                if let Some(s) = &mut self.dbg.session {
                    match a {
                        "go" => s.go(),
                        "pause" => s.pause(),
                        "over" => s.step_over(),
                        "in" => s.step_in(),
                        "out" => s.step_out(),
                        _ => {}
                    }
                }
            }
            None => {}
        }
        let Some(s) = self.dbg.session.as_mut() else {
            self.breakpoint_list(ui);
            return;
        };
        let mut switch_thread: Option<i64> = None;
        let mut pick_frame: Option<usize> = None;
        let mut expand: Vec<i64> = Vec::new();
        let mut jump: Option<(PathBuf, usize)> = None;
        let mut add_watch: Option<String> = None;
        let mut remove_watch: Option<usize> = None;
        let mut eval: Option<String> = None;
        ui.columns(3, |cols| {
            cols[0].label(RichText::new("Call stack").size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
            egui::ScrollArea::vertical().id_salt("dbg_stack").show(&mut cols[0], |ui| {
                for (i, f) in s.frames.iter().enumerate() {
                    let file = f.file.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let text = if file.is_empty() { f.name.clone() } else { format!("{}  {file}:{}", f.name, f.line + 1) };
                    if crate::theme::kit::selectable_label(ui, i == s.frame_sel, RichText::new(text).size(crate::theme::text::BODY))
                        .clicked()
                    {
                        pick_frame = Some(i);
                        if let Some(p) = &f.file {
                            jump = Some((p.clone(), f.line as usize));
                        }
                    }
                }
                if s.threads.len() > 1 {
                    ui.add_space(4.0);
                    ui.label(RichText::new("Threads").size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
                    for (id, name) in s.threads.clone() {
                        let on = id == s.thread;
                        let text = if name.is_empty() { format!("Thread {id}") } else { name };
                        if crate::theme::kit::selectable_label(
                            ui,
                            on,
                            RichText::new(text).size(crate::theme::text::BODY).color(if on {
                                theme::ACCENT
                            } else {
                                theme::TEXT_SECONDARY
                            }),
                        )
                        .clicked()
                        {
                            switch_thread = Some(id);
                        }
                    }
                }
            });
            cols[1].label(RichText::new("Variables").size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
            egui::ScrollArea::vertical().id_salt("dbg_vars").show(&mut cols[1], |ui| {
                for (name, r) in &s.scopes {
                    crate::theme::kit::Fold::new(RichText::new(name).color(theme::TEXT_SECONDARY))
                        .id_salt(("dbg_scope", r))
                        .default_open(true)
                        .show(ui, |ui| {
                            var_tree(ui, &s.vars, *r, &mut expand, 0);
                        });
                }
            });
            for col in cols.iter_mut() {
                let area = col.max_rect().intersect(col.clip_rect());
                col.set_clip_rect(area);
            }
            cols[2].horizontal(|ui| {
                theme::glyph(ui.painter(), "eye", ui.cursor().left_center() + vec2(7.0, 0.0), theme::DECORATION);
                ui.add_space(16.0);
                ui.label(RichText::new("Watch").size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
            });
            let width = cols[2].available_width();
            let r = cols[2].add_sized(
                vec2(width, 24.0),
                crate::theme::kit::TextEdit::singleline(&mut self.dbg.watch_input).hint_text("Add a variable or expression to watch"),
            );
            if r.lost_focus() && cols[2].input(|i| i.key_pressed(Key::Enter)) && !self.dbg.watch_input.trim().is_empty() {
                add_watch = Some(self.dbg.watch_input.trim().to_string());
            }
            let room = (cols[2].available_height() - 90.0).max(80.0);
            egui::ScrollArea::vertical().id_salt("dbg_watch").max_height(room).auto_shrink([false, true]).show(&mut cols[2], |ui| {
                for (i, w) in self.dbg.watch.iter().enumerate() {
                    let value = s.evals.get(w).cloned().unwrap_or_else(|| "...".into());
                    let reference = s.eval_refs.get(w).copied().unwrap_or(0);
                    ui.horizontal(|ui| {
                        if theme::quiet_button(ui, "Remove", "Stop watching this").clicked() {
                            remove_watch = Some(i);
                        }
                    });
                    let head = RichText::new(format!("{w} = {value}")).monospace().size(crate::theme::text::BODY).color(theme::TEXT);
                    if reference > 0 {
                        crate::theme::kit::Fold::new(head).id_salt(("dbg_watch_var", w)).show(ui, |ui| {
                            var_tree(ui, &s.vars, reference, &mut expand, 0);
                        });
                    } else {
                        ui.add(egui::Label::new(head).wrap());
                    }
                    ui.separator();
                }
                if self.dbg.watch.is_empty() {
                    ui.label(
                        RichText::new("Type a variable above and press Enter. It shows here with everything inside it.")
                            .size(crate::theme::text::SMALL)
                            .color(theme::TEXT_MUTED),
                    );
                }
            });
            cols[2].add_space(4.0);
            cols[2].horizontal(|ui| {
                theme::glyph(ui.painter(), "menu", ui.cursor().left_center() + vec2(7.0, 0.0), theme::GROUP_6);
                ui.add_space(16.0);
                ui.label(RichText::new("Console").size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
            });
            egui::ScrollArea::vertical().id_salt("dbg_console").max_height(70.0).stick_to_bottom(true).show(&mut cols[2], |ui| {
                for e in &self.dbg.console {
                    let value = s.evals.get(e).cloned().unwrap_or_else(|| "...".into());
                    ui.add(egui::Label::new(RichText::new(format!("> {e}\n{value}")).monospace().size(crate::theme::text::BODY)).wrap());
                }
            });
            let width = cols[2].available_width();
            let r = cols[2]
                .add_sized(vec2(width, 24.0), crate::theme::kit::TextEdit::singleline(&mut self.dbg.console_input).hint_text("Evaluate"));
            if r.lost_focus() && cols[2].input(|i| i.key_pressed(Key::Enter)) && !self.dbg.console_input.trim().is_empty() {
                eval = Some(self.dbg.console_input.trim().to_string());
            }
        });
        for r in expand {
            s.expand(r);
        }
        if let Some(i) = pick_frame {
            s.select_frame(i);
        }
        if let Some(id) = switch_thread {
            s.select_thread(id);
        }
        if let Some(e) = &eval {
            s.evaluate(e, "repl");
        }
        if let Some(w) = add_watch {
            s.evaluate(&w, "watch");
            self.dbg.watch.push(w);
            self.dbg.watch_input.clear();
        }
        if let Some(i) = remove_watch {
            self.dbg.watch.remove(i);
        }
        if let Some(e) = eval {
            self.dbg.console.push(e);
            self.dbg.console_input.clear();
        }
        if let Some((p, l)) = jump {
            self.open_file(&p, Some((l, 0)));
        }
    }

    fn breakpoint_list(&mut self, ui: &mut egui::Ui) {
        let root = self.root.clone().unwrap_or_default();
        let mut jump: Option<(PathBuf, usize)> = None;
        let mut remove: Option<(PathBuf, u32)> = None;
        ui.label(RichText::new("Breakpoints").size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
        let mut all: Vec<(PathBuf, Breakpoint)> =
            self.dbg.bps.iter().flat_map(|(p, l)| l.iter().map(move |b| (p.clone(), b.clone()))).collect();
        all.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.line.cmp(&b.1.line)));
        for (p, b) in all {
            ui.horizontal(|ui| {
                let mut text = format!("{}:{}", super::tree::relative(&root, &p), b.line + 1);
                if !b.condition.is_empty() {
                    text.push_str(&format!("  when {}", b.condition));
                }
                if !b.log.is_empty() {
                    text.push_str(&format!("  log {}", b.log));
                }
                if ui.add(egui::Label::new(RichText::new(text).size(crate::theme::text::BODY)).sense(egui::Sense::click())).clicked() {
                    jump = Some((p.clone(), b.line as usize));
                }
                if theme::quiet_button(ui, "x", "Remove").clicked() {
                    remove = Some((p.clone(), b.line));
                }
            });
        }
        if let Some((p, l)) = remove {
            if let Some(list) = self.dbg.bps.get_mut(&p) {
                list.retain(|b| b.line != l);
            }
            self.push_breakpoints(&p);
        }
        if let Some((p, l)) = jump {
            self.open_file(&p, Some((l, 0)));
        }
    }
}

fn var_tree(ui: &mut egui::Ui, vars: &HashMap<i64, Vec<Var>>, reference: i64, expand: &mut Vec<i64>, depth: usize) {
    let Some(list) = vars.get(&reference) else {
        expand.push(reference);
        ui.label(RichText::new("...").color(theme::TEXT_MUTED));
        return;
    };
    for v in list {
        let text = format!("{} = {}", v.name, v.value);
        if v.children > 0 && depth < 12 {
            let head = crate::theme::kit::Fold::new(RichText::new(text).monospace().size(crate::theme::text::BODY))
                .id_salt(("dbg_var", reference, &v.name))
                .show(ui, |ui| {
                    var_tree(ui, vars, v.children, expand, depth + 1);
                });
            if !v.kind.is_empty() {
                head.header_response.on_hover_text(&v.kind);
            }
        } else {
            let r = ui.add(egui::Label::new(RichText::new(text).monospace().size(crate::theme::text::BODY)).truncate());
            if !v.kind.is_empty() {
                r.on_hover_text(format!("{}\n{}", v.kind, v.value));
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/code/tabs/code/debug/tests.rs"]
mod tests;
