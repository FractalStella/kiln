mod checks;
mod cs;
mod debug;
mod files;
mod godot;
mod history;
mod nav;
mod prefs;
mod preview;
pub mod run;
mod sample;
mod search;
mod start;
pub mod tools;
pub mod tree;

use crate::modules::{Tab, TabCtx};
use crate::ui::code::widget::{self, CodeDoc, ViewPrefs};
use crate::ui::theme;
use crate::ui::window;
use crate::ui::window::StillPanel as _;
use eframe::egui::{self, Key, Modifiers, RichText, vec2};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bottom {
    Output,
    Problems,
    Found,
    Debug,
    Terminal,
    Tests,
    Search,
    Tasks,
    Snippets,
    Sizes,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub file: PathBuf,
    pub line: usize,
    pub col: usize,
    pub text: String,
    pub warn: bool,
}

pub struct Code {
    pub root: Option<PathBuf>,
    pub tree: Vec<tree::Entry>,
    tree_at: Option<Instant>,
    pub docs: Vec<CodeDoc>,
    pub cur: usize,
    pub prefs: ViewPrefs,
    pub output: Vec<String>,
    runner: Option<run::Runner>,
    run_input: String,
    pub last_run: Option<(Option<i32>, Duration)>,
    pub bottom: Bottom,
    pub quick: Option<(String, usize)>,
    pub found: Vec<Row>,
    pub found_title: String,
    pub stdin_file: Option<PathBuf>,
    pub find: Option<search::FindBar>,
    pub folder: search::FolderSearch,
    pub file_ask: Option<search::FileAsk>,
    pub comp: Option<cs::Comp>,
    pub dbg: debug::DebugUi,
    pub nav: nav::NavUi,
    pub ide: crate::lang::ide::Ide,
    term: Option<crate::ui::code::terminal::Terminal>,
    term_dir: Option<PathBuf>,
    term_run: bool,
    pub checks: checks::Checks,
    pub godot: godot::Godot,
    pub tools: tools::CodeTools,
    pub settings: prefs::Settings,
    pub settings_open: bool,
    typed_at: Option<Instant>,
    pub leave: Option<prefs::Leave>,
    pub palette: Option<prefs::Palette>,
    pending: Option<&'static str>,
    pub views: history::Views,
    pub pinned: Vec<PathBuf>,
    pub new_project: Option<start::NewProject>,
    pub expanded: std::collections::HashSet<PathBuf>,
    pub notice: Option<(String, Instant)>,
    pub hints_off: bool,
    pub hints_dismissed: bool,
    pub previews: HashMap<PathBuf, preview::Shown>,
    pub tree_filter: String,
    pub git_files: HashMap<PathBuf, char>,
    git_at: Option<Instant>,
    /// The git state being read in the background (git_state runs the git program).
    git_job: Option<std::sync::mpsc::Receiver<HashMap<PathBuf, char>>>,
    reveal: bool,
    stamps: HashMap<PathBuf, std::time::SystemTime>,
    stamp_at: Option<Instant>,
    undo_req: Option<bool>,
}

pub fn now_unix() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

pub fn new() -> Box<dyn Tab> {
    Box::new(Code::new())
}

fn state_file() -> Option<PathBuf> {
    crate::shell::data_dir(false).map(|d| d.join("code").join("last_folder.txt"))
}

impl Code {
    pub fn new() -> Code {
        let mut c = Code {
            root: None,
            tree: Vec::new(),
            tree_at: None,
            docs: Vec::new(),
            cur: 0,
            prefs: ViewPrefs::default(),
            output: Vec::new(),
            runner: None,
            run_input: String::new(),
            last_run: None,
            bottom: Bottom::Output,
            quick: None,
            found: Vec::new(),
            found_title: String::new(),
            stdin_file: None,
            find: None,
            folder: search::FolderSearch::default(),
            file_ask: None,
            comp: None,
            dbg: debug::DebugUi::default(),
            ide: Default::default(),
            nav: nav::NavUi::default(),
            term: None,
            term_dir: None,
            term_run: false,
            checks: checks::Checks::default(),
            godot: godot::Godot::default(),
            tools: tools::CodeTools::default(),
            settings: prefs::Settings::default(),
            settings_open: false,
            typed_at: None,
            leave: None,
            palette: None,
            pending: None,
            views: history::Views::default(),
            pinned: Vec::new(),
            new_project: None,
            expanded: Default::default(),
            notice: None,
            hints_off: false,
            hints_dismissed: false,
            previews: HashMap::new(),
            tree_filter: String::new(),
            git_files: HashMap::new(),
            git_at: None,
            git_job: None,
            reveal: false,
            stamps: HashMap::new(),
            stamp_at: None,
            undo_req: None,
        };
        c.settings = prefs::load();
        c.prefs = c.settings.view();
        if !cfg!(test) {
            if let Some(dir) = state_file().and_then(|f| std::fs::read_to_string(f).ok()).map(|s| PathBuf::from(s.trim())) {
                if dir.is_dir() {
                    c.open_folder(dir);
                }
            }
        }
        c
    }

    pub fn open_folder(&mut self, dir: PathBuf) {
        if self.root.as_ref() == Some(&dir) {
            return;
        }
        if let Some(r) = &mut self.runner {
            r.stop();
        }
        self.runner = None;
        self.docs.retain(|d| d.dirty());
        self.cur = 0;
        self.ide.reset();
        self.term = None;
        self.root = Some(dir.clone());
        self.classes_changed();
        self.godot.paused = None;
        self.hints_dismissed = false;
        self.hints_off = !std::fs::read_to_string(dir.join(".editorconfig")).is_ok_and(|t| t.contains("IDE0090"));
        if !cfg!(test) {
            self.remember_folder(&dir);
        }
        self.refresh_tree();
        if !cfg!(test) {
            if let Some(f) = state_file() {
                let _ = std::fs::create_dir_all(f.parent().unwrap_or(Path::new(".")));
                let _ = std::fs::write(f, dir.display().to_string());
            }
        }
    }

    pub fn refresh_tree(&mut self) {
        self.godot.generated.get_mut().clear();
        self.tree = self.root.as_deref().map(|r| tree::scan(r, 6)).unwrap_or_default();
        self.tree_at = Some(Instant::now());
    }

    pub fn all_files(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        tree::files(&self.tree, &mut out);
        out
    }

    pub fn open_file(&mut self, path: &Path, at: Option<(usize, usize)>) -> bool {
        self.godot.reference.open = false;
        if at.is_some() && path.is_file() {
            self.record_jump();
        }
        if let Some(i) = self.docs.iter().position(|d| d.path == path) {
            self.cur = i;
        } else {
            if preview::kind_of(path).is_some() && path.is_file() {
                self.docs.push(CodeDoc::new(path.to_path_buf(), String::new()));
                self.cur = self.docs.len() - 1;
                self.reveal_current();
                return true;
            }
            let Ok(bytes) = std::fs::read(path) else { return false };
            if bytes.len() > 8_000_000 || bytes.iter().take(4096).any(|b| *b == 0) {
                return false;
            }
            let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
            self.docs.push(CodeDoc::new(path.to_path_buf(), text));
            self.cur = self.docs.len() - 1;
        }
        if let Some(at) = at {
            self.docs[self.cur].goto = Some(at);
        }
        self.reveal_current();
        true
    }

    pub fn save_now(&mut self) {
        if self.settings.format_on_save && self.script_here() {
            self.script_format();
            self.save_or_tell(self.cur);
            return;
        }
        if self.settings.format_on_save {
            if let Some(path) = self.current().map(|d| d.path.clone()) {
                if self.with_ide(|ide, c| ide.format_then_save(c, &path)) {
                    return;
                }
            }
        }
        self.save_or_tell(self.cur);
    }

    pub(super) fn save_or_tell(&mut self, i: usize) {
        if let Err(e) = self.save(i) {
            let name = self.docs.get(i).map(|d| d.path.display().to_string()).unwrap_or_default();
            self.output.push(format!("Could not save {name}: {e}"));
            self.say(format!("Could not save {name}: {e}"));
        }
    }

    pub fn save(&mut self, i: usize) -> anyhow::Result<()> {
        let Some(path) = self.docs.get(i).map(|d| d.path.clone()) else { return Ok(()) };
        if self.root.is_some() && crate::ember::project::is_generated(&path) {
            return Ok(());
        }
        let d = &mut self.docs[i];
        if self.settings.trim_on_save && d.lang().is_code() {
            d.text = crate::ui::code::text::trim_lines(&d.text);
        }
        // Another program changed the file since it was read: its version is kept too, so nothing is lost.
        let outside = std::fs::read_to_string(&path).ok().map(|t| t.replace("\r\n", "\n")).filter(|t| *t != d.saved && *t != d.text);
        if let Some(outside) = &outside {
            history::keep(&path, outside);
        }
        if d.saved != d.text {
            history::keep(&path, &d.saved);
        }
        crate::util::files::save_file(&path, d.text.as_bytes())?;
        let before = std::mem::replace(&mut d.saved, d.text.clone());
        if outside.is_some() {
            self.say("Another program had changed this file. Its version is under Git, Earlier Versions of This File");
        }
        if let Ok(m) = std::fs::metadata(&path).and_then(|m| m.modified()) {
            self.stamps.insert(path.clone(), m);
        }
        if let Some(s) = self.ide.server_mut(&path) {
            s.saved(&path);
        }
        self.script_saved(i, before);
        self.git_saved(&path);
        if self.tree_at.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
            self.refresh_tree();
        }
        Ok(())
    }

    pub fn apply_undo(&mut self, ctx: &egui::Context, redo: bool) {
        let Some(d) = self.docs.get_mut(self.cur) else { return };
        let id = d.id();
        let mut st = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
        let range = st.cursor.char_range().unwrap_or_default();
        let mut undoer = st.undoer();
        let now = (range, d.text.clone());
        let back = if redo { undoer.redo(&now) } else { undoer.undo(&now) }.cloned();
        if let Some((range, text)) = back {
            d.text = text;
            d.cursor = range.primary.index.0;
            st.cursor.set_char_range(Some(range));
            st.set_undoer(undoer);
            st.store(ctx, id);
        }
    }

    pub fn watch_disk(&mut self) {
        if self.stamp_at.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
            return;
        }
        self.stamp_at = Some(Instant::now());
        for i in 0..self.docs.len() {
            let path = self.docs[i].path.clone();
            let Ok(now) = std::fs::metadata(&path).and_then(|m| m.modified()) else { continue };
            match self.stamps.get(&path) {
                None => {
                    self.stamps.insert(path, now);
                }
                Some(old) if *old != now => {
                    self.stamps.insert(path.clone(), now);
                    self.classes_changed();
                    let Ok(text) = std::fs::read_to_string(&path).map(|t| t.replace("\r\n", "\n")) else { continue };
                    let d = &mut self.docs[i];
                    if text == d.saved || text == d.text {
                        d.saved = text;
                        continue;
                    }
                    if d.dirty() {
                        self.output.push(format!("{} changed outside Code; your edits here are kept", path.display()));
                        d.saved = text;
                    } else {
                        d.cursor = d.cursor.min(text.chars().count());
                        d.text = text.clone();
                        d.saved = text;
                    }
                }
                _ => {}
            }
        }
    }

    pub fn save_all(&mut self) {
        for i in 0..self.docs.len() {
            if self.docs[i].dirty() {
                self.save_or_tell(i);
            }
        }
    }

    pub fn close(&mut self, i: usize) {
        if i < self.docs.len() {
            let path = self.docs.remove(i).path;
            if let Some(s) = self.ide.server_mut(&path) {
                s.close(&path);
            }
            self.cur = self.cur.min(self.docs.len().saturating_sub(1));
        }
    }

    /// A new run starts below the old output with a line between them; nothing is erased (only Clear does that).
    pub(super) fn section_break(&mut self) {
        if !self.output.is_empty() {
            self.output.push(String::new());
            self.output.push("────────────────────────────────────────".into());
        }
    }

    pub fn current(&self) -> Option<&CodeDoc> {
        self.docs.get(self.cur)
    }

    pub fn run(&mut self, ctx: &egui::Context) {
        let Some(root) = self.root.clone() else { return };
        if self.play_game() {
            return;
        }
        self.save_all();
        let file = self.current().map(|d| d.path.clone());
        let Some(plan) = run::plan_for(&root, file.as_deref()) else {
            self.output.push("Nothing to run here: open a folder with a .csproj or Cargo.toml, or a .cs, .py or .js file".into());
            self.bottom = Bottom::Output;
            return;
        };
        if let Some(r) = &mut self.runner {
            r.stop();
        }
        self.section_break();
        self.output.push(format!("> {}", plan.label));
        self.bottom = Bottom::Output;
        let stdin = self.stdin_file.as_ref().and_then(|f| std::fs::read_to_string(f).ok());
        let wake = ctx.clone();
        if stdin.is_none() {
            let wake = ctx.clone();
            match crate::ui::code::terminal::Terminal::start_with(&plan.dir, run::terminal_command(&plan), move || wake.request_repaint()) {
                Ok(t) => {
                    self.term = Some(t);
                    self.term_run = true;
                    self.term_dir = None;
                    self.bottom = Bottom::Terminal;
                    return;
                }
                Err(e) => self.output.push(format!("Could not open a console ({e}); running here instead")),
            }
        }
        let started = if stdin.is_some() {
            run::Runner::start(&plan, stdin, move || wake.request_repaint())
        } else {
            run::Runner::start_interactive(&plan, move || wake.request_repaint())
        };
        match started {
            Ok(r) => self.runner = Some(r),
            Err(e) => self.output.push(format!("Could not start: {e}")),
        }
    }

    pub fn stop(&mut self) {
        self.stop_game();
        if self.term_run {
            if let Some(t) = &mut self.term {
                t.send(b"\x03");
            }
        }
        if let Some(r) = &mut self.runner {
            r.stop();
            self.output.push("Stopped".into());
        }
    }

    pub fn running(&self) -> bool {
        self.runner.is_some()
            || (self.term_run && self.term.as_ref().is_some_and(|t| t.alive() && !t.text().contains(" exited with code ")))
    }

    fn pump_runner(&mut self) {
        let Some(r) = &mut self.runner else { return };
        let more = r.take_lines();
        self.output.extend(more);
        if let Some(code) = r.finished() {
            let more = r.take_lines();
            self.output.extend(more);
            let took = r.started.elapsed();
            let who = format!("{} (process {})", r.label, r.pid());
            self.output.push(match code {
                Some(0) => format!("{who} exited with code 0 after {:.2} s. Run it again to see it start over.", took.as_secs_f32()),
                Some(c) => format!("{who} exited with code {c} after {:.2} s.", took.as_secs_f32()),
                None => format!("{who} ended after {:.2} s.", took.as_secs_f32()),
            });
            self.last_run = Some((code, took));
            self.runner = None;
        }
    }

    pub fn problems(&self) -> Vec<Row> {
        let mut rows: Vec<Row> = Vec::new();
        for d in &self.docs {
            for g in &d.diags {
                rows.push(Row { file: d.path.clone(), line: g.line as usize, col: g.col as usize, text: g.msg.clone(), warn: g.warn });
            }
        }
        if let Some(root) = &self.root {
            for line in &self.output {
                let found = crate::csharp::parse_build_line(line)
                    .map(|p| {
                        let file = if p.file.is_absolute() { p.file } else { root.join(p.file) };
                        Row { file, line: p.line as usize, col: p.col as usize, text: format!("{}: {}", p.code, p.message), warn: p.warn }
                    })
                    .or_else(|| run::short_problem(line, root));
                if let Some(row) = found {
                    if !rows.contains(&row) {
                        rows.push(row);
                    }
                }
            }
        }
        rows.sort_by(|a, b| a.warn.cmp(&b.warn).then_with(|| a.file.cmp(&b.file)).then(a.line.cmp(&b.line)));
        rows
    }

    fn keys(&mut self, ctx: &egui::Context) {
        if !self.paused_keys(ctx) {
            self.debug_keys(ctx);
        }
        self.script_keys(ctx);
        self.nav_keys(ctx);
        self.search_keys(ctx);
        self.jetbrains_keys(ctx);
        let kc = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        if kc(Modifiers::COMMAND, Key::Backtick) {
            self.bottom = if self.bottom == Bottom::Terminal { Bottom::Output } else { Bottom::Terminal };
        }
        if kc(Modifiers::COMMAND, Key::P) {
            self.quick = Some((String::new(), 0));
        }
        if kc(Modifiers::COMMAND | Modifiers::SHIFT, Key::S) {
            self.save_all();
        }
        if kc(Modifiers::COMMAND, Key::S) {
            self.save_now();
        }
        if kc(Modifiers::COMMAND, Key::W) && !self.docs.is_empty() {
            self.leave = Some(prefs::Leave::Close(self.cur));
        }
        if kc(Modifiers::COMMAND | Modifiers::SHIFT, Key::P) {
            self.palette = Some(prefs::Palette { query: String::new(), sel: 0 });
        }
        if kc(Modifiers::COMMAND, Key::G) || kc(Modifiers::COMMAND, Key::L) {
            self.find = Some(search::FindBar {
                q: search::Query { text: ":".into(), ..Default::default() },
                replacing: false,
                line_mode: true,
                focus: true,
            });
        }
        if kc(Modifiers::COMMAND, Key::F) {
            let q = self.find.as_ref().map(|f| f.q.clone()).unwrap_or_default();
            self.find = Some(search::FindBar { q, replacing: false, line_mode: false, focus: true });
        }
        if kc(Modifiers::NONE, Key::F12) {
            if let Some(i) = self.current().map(|d| d.cursor) {
                self.go_definition(i);
            }
        }
        if kc(Modifiers::SHIFT, Key::F12) {
            self.find_references();
        }
        if kc(Modifiers::COMMAND, Key::Tab) && !self.docs.is_empty() {
            self.cur = (self.cur + 1) % self.docs.len();
        }
        self.cs_keys(ctx);
    }

    fn top(&mut self, ui: &mut egui::Ui) {
        let running = self.running() || self.game_playing();
        let debugging = self.debugging();
        let mut debug = false;
        let mut open = false;
        let mut go = false;
        let mut stop = false;
        let cs_status = self.cs_status();
        let mut settings = false;
        let mut new_project = false;
        let title = self.root.as_ref().and_then(|r| r.file_name()).map(|n| n.to_string_lossy().into_owned());
        theme::top_bar(
            ui,
            "code_top",
            |ui| {
                ui.label(RichText::new(title.clone().unwrap_or_else(|| "Code".into())).strong().color(theme::TEXT));
                if theme::quiet_button(ui, "Open folder", "Open a folder to work in").clicked() {
                    open = true;
                }
                if theme::quiet_button(ui, "New project", "Make a new folder with a starting project").clicked() {
                    new_project = true;
                }
                if theme::quiet_button(ui, "Editor settings", "Font, keys, minimap, saving").clicked() {
                    settings = true;
                }
                if let Some(status) = &cs_status {
                    ui.label(RichText::new(status).size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
                }
            },
            |ui| {
                if running || debugging {
                    if crate::theme::btn(ui, "Stop").on_hover_text("Shift+F5").clicked() {
                        stop = true;
                    }
                } else if self.root.is_some() {
                    if theme::primary_button(ui, "play", "Run", "Ctrl+F5").clicked() {
                        go = true;
                    }
                    // A game's script has one way to run: Forge plays it, and it stops at breakpoints anyway.
                    let plays = self.script_here() && self.game().is_some();
                    if !plays && theme::quiet_button(ui, "Debug", "F5").clicked() {
                        debug = true;
                    }
                }
                if let Some((code, took)) = self.last_run {
                    let ok = code == Some(0);
                    ui.label(RichText::new(format!("{:.2} s", took.as_secs_f32())).color(if ok { theme::SUCCESS } else { theme::DANGER }));
                }
            },
        );
        if open {
            crate::ui::files::pick_folder("code_open_folder", || {
                crate::ui::files::Dialog::new().outside_projects().set_title("A folder to code in")
            });
        }
        if go {
            self.run(ui.ctx());
        }
        if stop {
            self.stop();
            self.debug_stop();
        }
        if settings {
            self.settings_open = !self.settings_open;
        }
        if new_project {
            self.start_new_project();
        }
        if debug {
            self.debug_start(ui.ctx());
        }
    }

    pub fn say(&mut self, msg: impl Into<String>) {
        self.notice = Some((msg.into(), Instant::now()));
    }

    fn crumbs(&mut self, ui: &mut egui::Ui) {
        let Some(d) = self.current() else { return };
        let root = self.root.clone().unwrap_or_default();
        let rel = tree::relative(&root, &d.path);
        let (line, _) = crate::ui::code::text::line_col(&d.text, d.cursor);
        let here = self.file_symbols().into_iter().filter(|(_, l)| *l <= line).last().map(|(n, _)| n);
        let mut pick = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (k, part) in rel.split('/').enumerate() {
                if k > 0 {
                    ui.label(RichText::new("›").size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
                }
                ui.label(RichText::new(part).size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
            }
            if let Some(name) = here {
                ui.label(RichText::new("›").size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
                if ui
                    .add(
                        egui::Label::new(RichText::new(name).size(crate::theme::text::SMALL).color(theme::TEXT_SECONDARY))
                            .sense(egui::Sense::click()),
                    )
                    .clicked()
                {
                    pick = true;
                }
            }
            self.script_status(ui);
        });
        if pick {
            self.ide.open_symbols(false);
        }
    }

    pub fn run_watch(&mut self, ctx: &egui::Context) {
        let Some(root) = self.root.clone() else { return };
        let Some(project) = run::find_csproj_for(&root, self.current().map(|d| d.path.as_path())) else {
            self.output.push("Hot reload needs a .csproj in this folder".into());
            return;
        };
        self.save_all();
        if let Some(r) = &mut self.runner {
            r.stop();
        }
        let (program, dotnet) = run::dotnet_program();
        let plan = run::Plan {
            program,
            args: vec!["watch".into(), "--project".into(), project.display().to_string(), "run".into()],
            dir: root,
            dotnet,
            label: "dotnet watch".into(),
        };
        self.section_break();
        self.output.push("> dotnet watch (saves reload the running program)".into());
        self.bottom = Bottom::Output;
        let wake = ctx.clone();
        match run::Runner::start(&plan, None, move || wake.request_repaint()) {
            Ok(r) => self.runner = Some(r),
            Err(e) => self.output.push(format!("Could not start: {e}")),
        }
    }

    pub fn check_all(&mut self, ctx: &egui::Context) {
        let Some(root) = self.root.clone() else { return };
        self.save_all();
        let (program, args, dotnet): (PathBuf, Vec<String>, bool) = if let Some(p) = run::find_project(&root) {
            let (d, ok) = run::dotnet_program();
            (d, vec!["build".into(), p.display().to_string(), "-nologo".into(), "-v".into(), "q".into()], ok)
        } else if root.join("Cargo.toml").is_file() {
            ("cargo".into(), vec!["check".into(), "--message-format=short".into()], false)
        } else {
            self.output.push("Checking everything works for .csproj and Cargo.toml folders".into());
            return;
        };
        let plan = run::Plan { program, args, dir: root, dotnet, label: "check".into() };
        if let Some(r) = &mut self.runner {
            r.stop();
        }
        self.section_break();
        self.output.push(format!("> {} {}", plan.program.display(), plan.args.join(" ")));
        self.bottom = Bottom::Problems;
        let wake = ctx.clone();
        match run::Runner::start(&plan, None, move || wake.request_repaint()) {
            Ok(r) => self.runner = Some(r),
            Err(e) => self.output.push(format!("Could not start: {e}")),
        }
    }

    fn tabs_ui(&mut self, ui: &mut egui::Ui) {
        let mut close: Option<usize> = None;
        let mut pin: Option<PathBuf> = None;
        let mut beside: Option<PathBuf> = None;
        let mut order: Vec<usize> = (0..self.docs.len()).collect();
        order.sort_by_key(|i| !self.pinned.contains(&self.docs[*i].path));
        ui.horizontal_wrapped(|ui| {
            for i in order {
                let d = &self.docs[i];
                let pinned = self.pinned.contains(&d.path);
                let name = d.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let name = if pinned { format!("▪ {name}") } else { name };
                let label = if d.dirty() { format!("{name} ●") } else { name };
                let tint = files::badge_of(&d.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).1;
                let r = crate::forge_ui::tab_chip_icon(ui, i == self.cur, "text", tint, &label, &d.path.display().to_string());
                if r.clicked() {
                    self.cur = i;
                }
                if r.middle_clicked() && !pinned {
                    close = Some(i);
                }
                crate::ui::menu::right_click(&r, |ui| {
                    if crate::ui::menu::item(ui, "pivot", if pinned { "Unpin" } else { "Pin" }).clicked() {
                        pin = Some(d.path.clone());
                        ui.close();
                    }
                    if i != self.cur && crate::ui::menu::item(ui, "docks", "Show beside the open file").clicked() {
                        beside = Some(d.path.clone());
                        ui.close();
                    }
                    if crate::ui::menu::item(ui, "close", "Close").clicked() {
                        close = Some(i);
                        ui.close();
                    }
                });
            }
        });
        if beside.is_some() {
            self.views.split = beside;
        }
        if let Some(p) = pin {
            if let Some(k) = self.pinned.iter().position(|x| *x == p) {
                self.pinned.remove(k);
            } else {
                self.pinned.push(p);
            }
        }
        if let Some(i) = close {
            self.leave = Some(prefs::Leave::Close(i));
        }
    }

    fn bottom_ui(&mut self, ui: &mut egui::Ui) {
        let problems = self.problems();
        ui.horizontal(|ui| {
            let n = problems.len();
            let chips = [
                (Bottom::Output, "Output".to_string()),
                (Bottom::Problems, if n > 0 { format!("Problems {n}") } else { "Problems".into() }),
                (Bottom::Debug, "Debug".to_string()),
                (Bottom::Terminal, "Terminal".to_string()),
                (Bottom::Tests, "Tests".to_string()),
                (Bottom::Search, "Search".to_string()),
                (Bottom::Found, if self.found_title.is_empty() { "Found".into() } else { self.found_title.clone() }),
                (Bottom::Tasks, "Tasks".to_string()),
                (Bottom::Snippets, "Snippets".to_string()),
                (Bottom::Sizes, "Sizes".to_string()),
            ];
            for (b, label) in chips {
                let (glyph, tint) = match b {
                    Bottom::Output => ("menu", theme::GROUP_6),
                    Bottom::Problems => ("help", theme::WARNING),
                    Bottom::Debug => ("step_over", theme::GROUP_6),
                    Bottom::Terminal => ("text", theme::GROUP_4),
                    Bottom::Tests => ("check", theme::SUCCESS),
                    Bottom::Search | Bottom::Found => ("search", theme::WARNING),
                    Bottom::Tasks => ("play", theme::GROUP_6),
                    Bottom::Snippets => ("text", theme::GROUP_6),
                    Bottom::Sizes => ("menu", theme::GROUP_6),
                };
                if crate::forge_ui::tab_chip_icon(ui, self.bottom == b, glyph, tint, &label, "").clicked() {
                    self.bottom = b;
                }
            }
            let room = ui.available_width() > 260.0;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !room {
                    return;
                }
                if self.bottom == Bottom::Output && theme::quiet_button(ui, "Clear", "Clear the output").clicked() {
                    self.output.clear();
                }
                if self.bottom == Bottom::Problems
                    && theme::quiet_button(ui, "Check everything", "Build or check the whole folder").clicked()
                {
                    self.pending = Some("check");
                }
                let input = self.stdin_file.as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned());
                let label = input.map_or_else(|| "Input file".to_string(), |n| format!("Input: {n}"));
                if theme::quiet_button(ui, &label, "A file whose text the program reads as its input").clicked() {
                    self.stdin_file = match &self.stdin_file {
                        Some(_) => None,
                        None => self.current().map(|d| d.path.clone()),
                    };
                }
            });
        });
        if self.bottom == Bottom::Terminal {
            self.terminal_ui(ui);
            return;
        }
        if self.bottom == Bottom::Tests {
            self.tests_ui(ui);
            return;
        }
        if self.bottom == Bottom::Search {
            self.folder_search_ui(ui);
            return;
        }
        if matches!(self.bottom, Bottom::Tasks | Bottom::Snippets | Bottom::Sizes) {
            self.tools_ui(ui);
            return;
        }
        let mut jump: Option<(PathBuf, usize, usize)> = None;
        if self.bottom == Bottom::Output && self.runner.as_ref().is_some_and(|r| r.accepts_input()) {
            ui.horizontal(|ui| {
                theme::glyph(ui.painter(), "play", ui.cursor().left_center() + vec2(8.0, 12.0), theme::SUCCESS);
                ui.add_space(18.0);
                let field = ui.add(
                    crate::theme::kit::TextEdit::singleline(&mut self.run_input)
                        .hint_text("The program is running. Type what it asks for (Console.ReadLine, input()) and press Enter")
                        .desired_width(f32::INFINITY),
                );
                if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    let line = std::mem::take(&mut self.run_input);
                    self.output.push(format!("> {line}"));
                    if let Some(r) = self.runner.as_mut() {
                        r.send_line(&line);
                    }
                    field.request_focus();
                }
            });
        }
        let waiting_text: String = self.runner.as_ref().map(|r| r.partial()).unwrap_or_default();
        egui::ScrollArea::vertical()
            .id_salt(("code_bottom", self.bottom as u8))
            .auto_shrink([false, false])
            .stick_to_bottom(self.bottom == Bottom::Output)
            .show(ui, |ui| match self.bottom {
                Bottom::Debug => self.debug_ui(ui),
                Bottom::Terminal => {}
                Bottom::Tests => {}
                Bottom::Search | Bottom::Tasks | Bottom::Snippets | Bottom::Sizes => {}
                Bottom::Output => {
                    let root = self.root.clone().unwrap_or_default();
                    // Unlimited output: only the lines in view are laid out, so a long run stays smooth.
                    let row_h = 16.0f32;
                    let total = self.output.len();
                    let start_y = ui.cursor().top();
                    let clip = ui.clip_rect();
                    let first = (((clip.top() - start_y) / row_h).floor().max(0.0) as usize).min(total);
                    let last = (first + (clip.height() / row_h).ceil() as usize + 3).min(total);
                    ui.add_space(first as f32 * row_h);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for line in &self.output[first..last] {
                        let spot = run::spot_in(line, &root);
                        let ink = if line.contains("error") {
                            theme::DANGER
                        } else if line.contains("warning") {
                            theme::WARNING
                        } else {
                            theme::TEXT_SECONDARY
                        };
                        let (rect, resp) = ui.allocate_exact_size(
                            vec2(ui.available_width(), row_h),
                            if spot.is_some() { egui::Sense::click() } else { egui::Sense::hover() },
                        );
                        let painter = ui.painter_at(rect);
                        let at = painter.text(
                            rect.left_center() + vec2(2.0, 0.0),
                            egui::Align2::LEFT_CENTER,
                            line,
                            egui::FontId::monospace(crate::theme::text::BODY),
                            ink,
                        );
                        if spot.is_some() {
                            painter.hline(at.x_range(), at.bottom(), egui::Stroke::new(1.0, ink));
                            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                jump = spot;
                            }
                        }
                    }
                    ui.add_space(total.saturating_sub(last) as f32 * row_h);
                    if !waiting_text.is_empty() {
                        ui.label(RichText::new(waiting_text.as_str()).monospace().size(crate::theme::text::BODY).color(theme::SUCCESS));
                    }
                }
                Bottom::Problems | Bottom::Found => {
                    let rows = if self.bottom == Bottom::Problems { problems.clone() } else { self.found.clone() };
                    let root = self.root.clone().unwrap_or_default();
                    for r in rows {
                        let ink = if self.bottom == Bottom::Found {
                            theme::TEXT_SECONDARY
                        } else if r.warn {
                            theme::WARNING
                        } else {
                            theme::DANGER
                        };
                        let label = format!("{}:{}  {}", tree::relative(&root, &r.file), r.line + 1, r.text);
                        if ui
                            .add(
                                egui::Label::new(RichText::new(label).size(crate::theme::text::BODY).color(ink))
                                    .sense(egui::Sense::click())
                                    .truncate(),
                            )
                            .clicked()
                        {
                            jump = Some((r.file.clone(), r.line, r.col));
                        }
                    }
                }
            });
        if let Some((file, line, col)) = jump {
            self.open_file(&file, Some((line, col)));
        }
    }

    fn terminal_ui(&mut self, ui: &mut egui::Ui) {
        if self.term.as_ref().is_some_and(|t| !t.alive()) {
            self.term = None;
        }
        if self.term_run && self.term.as_ref().is_none_or(|t| !t.alive()) {
            self.term_run = false;
        }
        let asked: Option<PathBuf> = self.term_dir.take();
        if asked.is_some() {
            self.term = None;
        }
        if self.term.is_none() {
            let dir = asked.or_else(|| self.root.clone()).unwrap_or_else(std::env::temp_dir);
            let wake = ui.ctx().clone();
            match crate::ui::code::terminal::Terminal::start(&dir, move || wake.request_repaint()) {
                Ok(t) => self.term = Some(t),
                Err(e) => {
                    ui.label(RichText::new(format!("Could not start a terminal: {e}")).color(theme::DANGER));
                    return;
                }
            }
        }
        if let Some(t) = &mut self.term {
            t.ui(ui, egui::Id::unique("code_terminal"));
        }
    }

    fn quick_ui(&mut self, ctx: &egui::Context) {
        let Some((mut q, mut sel)) = self.quick.clone() else { return };
        let root = self.root.clone().unwrap_or_default();
        let mut hits: Vec<(i32, PathBuf)> = self
            .all_files()
            .into_iter()
            .filter_map(|p| crate::util::text::fuzzy_score(&q, &tree::relative(&root, &p)).map(|s| (s, p)))
            .collect();
        hits.sort_by(|a, b| b.0.cmp(&a.0));
        hits.truncate(40);
        let mut pick: Option<PathBuf> = None;
        let mut close = false;
        window::Window::new("Go to file")
            .default_height(crate::theme::size::CARD_H)
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .anchor(egui::Align2::CENTER_TOP, vec2(0.0, 80.0))
            .show(ctx, |ui| {
                theme::dialog_look(ui);
                let r = ui.add(crate::theme::kit::TextEdit::singleline(&mut q).desired_width(480.0).hint_text("File name"));
                r.request_focus();
                if r.changed() {
                    sel = 0;
                }
                let before = if r.changed() { usize::MAX } else { sel };
                if ui.input(|i| i.key_pressed(Key::ArrowDown)) {
                    sel = (sel + 1).min(hits.len().saturating_sub(1));
                }
                if ui.input(|i| i.key_pressed(Key::ArrowUp)) {
                    sel = sel.saturating_sub(1);
                }
                if ui.input(|i| i.key_pressed(Key::Escape)) {
                    close = true;
                }
                if ui.input(|i| i.key_pressed(Key::Enter)) {
                    pick = hits.get(sel).map(|h| h.1.clone());
                }
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    for (i, (_, p)) in hits.iter().enumerate() {
                        let row = crate::theme::kit::selectable_label(ui, i == sel, tree::relative(&root, p));
                        if i == sel && sel != before {
                            row.scroll_to_me(None);
                        }
                        if row.clicked() {
                            pick = Some(p.clone());
                        }
                    }
                });
            });
        self.quick = if close || pick.is_some() { None } else { Some((q, sel.min(hits.len().saturating_sub(1)))) };
        if let Some(p) = pick {
            self.open_file(&p, None);
        }
    }

    fn editor_ui(&mut self, ui: &mut egui::Ui) {
        self.tabs_ui(ui);
        self.find_bar(ui);
        let side = self.views.split.clone().and_then(|p| self.docs.iter().position(|d| d.path == p)).filter(|j| *j != self.cur);
        let Some(j) = side else {
            self.main_editor(ui);
            return;
        };
        let (w, h) = (ui.available_width(), ui.available_height());
        ui.horizontal_top(|ui| {
            ui.allocate_ui(vec2((w * 0.5 - 6.0).max(100.0), h), |ui| self.main_editor(ui));
            ui.separator();
            ui.allocate_ui(vec2((w * 0.5 - 6.0).max(100.0), h), |ui| {
                let prefs = self.prefs.clone();
                let name = self.docs[j].path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                ui.horizontal(|ui| {
                    ui.label(RichText::new(name).color(theme::TEXT_SECONDARY));
                    if theme::quiet_button(ui, "x", "Close the side view").clicked() {
                        self.views.split = None;
                    }
                });
                if let Some(doc) = self.docs.get_mut(j) {
                    let out = widget::code_view(ui, doc, &prefs, None, &[], &mut widget::Plain);
                    if let Some(r) = &out.response {
                        if r.clicked() {
                            self.views.split = self.docs.get(self.cur).map(|d| d.path.clone());
                            self.cur = j;
                        }
                    }
                }
            });
        });
    }

    fn main_editor(&mut self, ui: &mut egui::Ui) {
        self.crumbs(ui);
        self.banners(ui);
        self.paused_bar(ui);
        if let Some((path, kind)) = self.current().and_then(|d| preview::kind_of(&d.path).map(|k| (d.path.clone(), k))) {
            self.preview_ui(ui, &path, kind);
            return;
        }
        let hover_tip = {
            let at = ui.ctx().data(|d| d.get_temp::<usize>(egui::Id::unique("code_hover_at")));
            let mut tips: Vec<String> = Vec::new();
            if let Some(i) = at {
                let word = self.docs.get(self.cur).map(|d| crate::ui::code::text::ide_word(&d.text, i)).unwrap_or_default();
                tips.extend(self.paused_value(&word).or_else(|| self.data_tip(&word)));
                tips.extend(self.hover_texts(i));
            }
            tips
        };
        self.sync_doc_breakpoints();
        self.refresh_git();
        let exec = self.docs.get(self.cur).and_then(|d| self.exec_line(&d.path));
        let prefs = self.prefs.clone();
        self.comp_keys(ui.ctx());
        let query = self.find.as_ref().map(|f| f.q.clone());
        self.prepare_doc(ui.ctx());
        let read_only = self.current().is_some_and(|d| self.is_generated(&d.path));
        let mut beside = self.take_beside();
        let Some(doc) = self.docs.get_mut(self.cur) else { return };
        doc.found = query.map(|q| crate::ui::code::find::find_all(&doc.text, &q)).unwrap_or_default();
        let out = widget::code_view(ui, doc, &prefs, exec, &hover_tip, &mut beside);
        if read_only && doc.dirty() {
            doc.text = doc.saved.clone();
        }
        self.put_beside_back(beside);
        if let Some(l) = out.breakpoint_toggled {
            self.toggled_breakpoint(l);
        }
        if let Some(l) = out.gutter_menu {
            self.edit_breakpoint(l);
        }
        if out.changed {
            self.cs_typed();
        }
        self.script_popups(ui.ctx(), out.caret_top);
        self.cs_popups(ui.ctx(), out.caret);
        if let Some(r) = &out.response {
            crate::ui::menu::right_click(&r, |ui| self.editor_menu(ui));
        }
        match out.hover {
            Some(i) => ui.ctx().data_mut(|d| {
                d.insert_temp(egui::Id::unique("code_hover_at"), i);
            }),
            None => ui.ctx().data_mut(|d| {
                d.remove::<usize>(egui::Id::unique("code_hover_at"));
            }),
        }
        if let Some(i) = out.definition {
            self.go_definition(i);
        }
        // Forge in a window beside Code: a node of its scene tree lands where it is dropped.
        if let Some(node) = out.response.and_then(|r| r.dnd_release_payload::<crate::modules::scripting::NodeDrop>()) {
            if let (Some(at), Some(d)) = (out.hover, self.docs.get_mut(self.cur)) {
                d.cursor = at;
            }
            self.drop_node(&node);
        }
    }
}

impl Default for Code {
    fn default() -> Self {
        Code::new()
    }
}

impl Tab for Code {
    fn id(&self) -> &'static str {
        "code"
    }
    fn unsaved_files(&self) -> Vec<PathBuf> {
        self.docs.iter().filter(|d| d.dirty()).map(|d| d.path.clone()).collect()
    }
    fn save_files(&mut self) {
        self.save_all();
    }
    fn open_path(&mut self, p: &Path, _cx: &mut TabCtx) -> bool {
        if p.is_dir() {
            self.open_folder(p.to_path_buf());
            return true;
        }
        if self.root.as_ref().is_none_or(|r| !p.starts_with(r)) {
            if let Some(parent) = p.parent() {
                self.open_folder(parent.to_path_buf());
            }
        }
        self.open_file(p, None)
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        let dir = std::env::temp_dir().join(format!("kiln_code_sample_{}", std::process::id())).join("Tally");
        let _ = std::fs::create_dir_all(dir.join("Parsing"));
        let _ = std::fs::write(dir.join("Tally.csproj"), sample::CSPROJ);
        let _ = std::fs::write(dir.join("Program.cs"), sample::PROGRAM);
        let _ = std::fs::write(dir.join("Parsing").join("Lexer.cs"), sample::LEXER);
        let _ = std::fs::write(dir.join("notes.py"), "def total(xs):\n    return sum(xs)\n");
        self.docs.clear();
        self.open_folder(dir.clone());
        self.open_file(&dir.join("Parsing").join("Lexer.cs"), None);
        self.open_file(&dir.join("Program.cs"), Some((4, 0)));
        if let Some(d) = self.docs.get_mut(self.cur) {
            d.diags.push(crate::ember::Diag {
                line: 6,
                col: 8,
                end: 13,
                msg: "CS0103: The name 'tota' does not exist in the current context".into(),
                warn: false,
                code: None,
            });
        }
        self.dbg.bps.insert(dir.join("Program.cs"), vec![crate::lang::debug::Breakpoint::at(5)]);
        self.output = vec!["> dotnet run Tally.csproj".into(), "Total: 42".into(), "Done in 0.84 s".into()];
        self.last_run = Some((Some(0), Duration::from_millis(840)));
    }
    fn undo_step(&mut self, redo: bool) -> bool {
        self.undo_req = Some(redo);
        true
    }
    fn commands(&self) -> Vec<(String, String)> {
        vec![
            ("code_open_folder".into(), "Open folder".into()),
            ("code_new_project".into(), "New project".into()),
            ("code_go_to_file".into(), "Go to file (Ctrl+P)".into()),
            ("code_save_all".into(), "Save all (Ctrl+Shift+S)".into()),
            ("code_refresh".into(), "Refresh the file list".into()),
            ("code_blame".into(), "Show who last changed each line".into()),
            ("code_tests".into(), "Run tests".into()),
            ("code_tasks".into(), "Tasks: commands you run often".into()),
            ("code_snippets".into(), "Your code snippets".into()),
            ("code_sizes".into(), "Sizes of the scripts".into()),
            ("code_reference".into(), "Reference: Ember and Godot classes (Shift+F1)".into()),
            ("code_editorconfig".into(), "Add modern C# suggestions (.editorconfig)".into()),
        ]
    }
    fn run_command(&mut self, id: &str) {
        match id {
            "code_open_folder" => crate::ui::files::pick_folder("code_open_folder", || {
                crate::ui::files::Dialog::new().outside_projects().set_title("A folder to code in")
            }),
            "code_new_project" => self.start_new_project(),
            "code_go_to_file" => self.quick = Some((String::new(), 0)),
            "code_save_all" => self.save_all(),
            "code_refresh" => self.refresh_tree(),
            "code_editorconfig" => self.add_editorconfig(),
            "code_blame" => self.checks.blame_on = !self.checks.blame_on,
            "code_tests" => self.bottom = Bottom::Tests,
            "code_tasks" => self.bottom = Bottom::Tasks,
            "code_snippets" => self.bottom = Bottom::Snippets,
            "code_sizes" => self.bottom = Bottom::Sizes,
            "code_reference" => self.godot.reference.open = true,
            "code_outline" => self.godot.outline_open = !self.godot.outline_open,
            "code_settings" => self.settings_open = true,
            "code_terminal" => self.bottom = Bottom::Terminal,
            "code_search" => self.bottom = Bottom::Search,
            "code_debug" => self.pending = Some("debug"),
            "code_run" => self.pending = Some("run"),
            "code_watch" => self.pending = Some("watch"),
            "code_check" => self.pending = Some("check"),
            "code_split" => {
                let other = self.docs.iter().enumerate().find(|(i, _)| *i != self.cur).map(|(_, d)| d.path.clone());
                self.views.split = if self.views.split.is_some() { None } else { other };
            }
            "code_diff" => self.show_diff_head(),
            "code_history" => {
                self.views.history_for = self.current().map(|d| d.path.clone());
                self.views.history_sel = 0;
            }
            _ => {}
        }
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        self.pump_godot();
        if let Some(dir) = crate::ui::files::take("code_open_folder") {
            if self.docs.iter().any(|d| d.dirty()) {
                self.leave = Some(prefs::Leave::Folder(dir));
            } else {
                self.open_folder(dir);
            }
        }
        if let Some(p) = self.pending.take() {
            match p {
                "run" => self.run(&ctx),
                "debug" => self.debug_start(&ctx),
                "watch" => self.run_watch(&ctx),
                "check" => self.check_all(&ctx),
                _ => {}
            }
        }
        self.auto_save_tick(&ctx);
        if let Some(redo) = self.undo_req.take() {
            self.apply_undo(&ctx, redo);
        }
        self.watch_disk();
        self.pump_runner();
        if let Ok(mut n) = self.ide.notes.clone().lock() {
            self.output.extend(n.drain(..));
        }
        self.pump_debug(&ctx);
        self.pump_tests(&ctx);
        self.pump_task(&ctx);
        self.pump_cs(&ctx);
        self.check_scripts(&ctx);
        self.keys(&ctx);
        if self.running() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        self.top(ui);
        if self.root.is_none() {
            self.start_screen(ui);
            self.new_project_window(&ctx);
            return;
        }
        egui::Panel::left(egui::Id::unique("code_tree_panel")).resizable(true).default_size(220.0).show_still(ui, |ui| self.tree_panel(ui));
        egui::Panel::bottom(egui::Id::unique("code_bottom_panel"))
            .resizable(true)
            .default_size(180.0)
            .show_still(ui, |ui| self.bottom_ui(ui));
        egui::CentralPanel::default().show(ui, |ui| {
            if self.godot.reference.open {
                self.reference_page(ui);
            } else if self.docs.is_empty() {
                let rect = ui.available_rect_before_wrap();
                if theme::empty_state(ui, rect, "No file open", "", &["Go to file"]) == Some(0) {
                    self.quick = Some((String::new(), 0));
                }
            } else {
                self.editor_ui(ui);
            }
        });
        self.quick_ui(&ctx);
        self.breakpoint_window(&ctx);
        self.file_window(&ctx);
        self.settings_window(&ctx);
        self.new_project_window(&ctx);
        self.leave_window(&ctx);
        self.palette_window(&ctx);
        self.views_windows(&ctx);
        self.rename_window(&ctx);
    }
    fn while_hidden(&mut self, ctx: &egui::Context) {
        self.pump_godot();
        if self.testing_scripts() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
    }
    fn on_show(&mut self, _ctx: &egui::Context) {
        self.classes_changed();
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/code/tabs/code/e2e_tests.rs"]
mod e2e_tests;
