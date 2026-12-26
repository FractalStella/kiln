mod bar;
mod changes;
mod checks;
mod cs;
mod debug;
mod disk;
mod docks;
mod files;
mod godot;
mod history;
mod nav;
mod panels;
mod pick;
mod prefs;
mod preview;
pub mod run;
mod sample;
mod search;
mod start;
pub mod tools;
pub mod tree;

use crate::modules::code::key_lists;
use crate::modules::{Tab, TabCtx};
use crate::project::entries::{Entries, Loaded};
use crate::ui::background::{self, Pending, done};
use crate::ui::code::widget::{self, CodeDoc, ViewPrefs};
use crate::ui::dialog::Answer;
use crate::ui::keymap::take_key;
use crate::ui::theme;
use crate::ui::tip::Tip;
use crate::ui::{menu, tabs};
use eframe::egui::{self, Key, Modifiers, RichText, vec2};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub file: PathBuf,
    pub line: usize,
    pub col: usize,
    pub text: String,
    pub warn: bool,
}

/// The most lines Output holds.
const MOST_OUTPUT: usize = 5000;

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
    /// The panel to bring to the front at the next frame (`docks`).
    want_panel: Option<&'static str>,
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
    /// The console Run opens; the user's own terminal is left alone.
    run_term: Option<crate::ui::code::terminal::Terminal>,
    /// The Terminal panel shows Run's console.
    show_run: bool,
    /// The widget of the terminal drawn last: while it has the keyboard, Code takes no keys.
    term_focus: Option<egui::Id>,
    term_dir: Option<PathBuf>,
    pub checks: checks::Checks,
    pub godot: godot::Godot,
    pub tools: tools::CodeTools,
    pub settings: prefs::Settings,
    /// What Editor settings puts back on Cancel, while it is open.
    settings_before: Option<prefs::Before>,
    /// The unsaved text auto save is waiting on, and since when it has not changed.
    typed_at: Option<(u64, Instant)>,
    /// How each open file is written on disk.
    forms: HashMap<PathBuf, disk::Form>,
    /// Open files another program changed or deleted while they had edits here: not saved by themselves.
    conflicts: std::collections::HashSet<PathBuf>,
    /// The text of deleted files that had no edits, so a file that comes back is simply read.
    gone_clean: std::collections::HashMap<PathBuf, String>,
    /// Files auto save could not write: left until a save asked for works.
    save_failed: std::collections::HashSet<PathBuf>,
    /// The output line the last build or run starts at: Problems reads from there.
    build_from: usize,
    /// The problems found in the output so far: the line it was read from, how far, and what was found.
    parsed: std::cell::RefCell<(usize, usize, Vec<Row>)>,
    /// The file list being read again in the background.
    tree_job: Option<Pending<(PathBuf, Vec<tree::Entry>)>>,
    pub leave: Option<prefs::Leave>,
    pending: Option<&'static str>,
    pub views: history::Views,
    pub pinned: Vec<PathBuf>,
    pub new_project: Option<start::NewProject>,
    pub expanded: std::collections::HashSet<PathBuf>,
    pub notice: Option<(String, Instant)>,
    pub hints_off: bool,
    pub hints_dismissed: bool,
    /// The message that a language is not installed was closed, until Run is tried.
    missing_closed: bool,
    run_check: bar::RunCheck,
    pub previews: HashMap<PathBuf, preview::Shown>,
    pub tree_filter: String,
    pub git_files: HashMap<PathBuf, char>,
    git_at: Option<Instant>,
    /// The git state being read in the background (git_state runs the git program).
    git_job: Option<Pending<HashMap<PathBuf, char>>>,
    reveal: bool,
    /// The open file's functions and variables, by the text they were read from (`symbols`).
    symbols: std::cell::RefCell<Option<nav::Symbols>>,
    stamps: HashMap<PathBuf, std::time::SystemTime>,
    stamp_at: Option<Instant>,
    undo_req: Option<bool>,
    last_change: changes::LastChange,
    /// Where the caret was last drawn.
    caret_at: Option<egui::Pos2>,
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
            want_panel: None,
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
            run_term: None,
            show_run: false,
            term_focus: None,
            forms: HashMap::new(),
            conflicts: Default::default(),
            gone_clean: Default::default(),
            save_failed: Default::default(),
            build_from: 0,
            parsed: Default::default(),
            tree_job: None,
            checks: checks::Checks::default(),
            godot: godot::Godot::default(),
            tools: tools::CodeTools::default(),
            settings: prefs::Settings::default(),
            settings_before: None,
            typed_at: None,
            leave: None,
            pending: None,
            views: history::Views::default(),
            pinned: Vec::new(),
            new_project: None,
            expanded: Default::default(),
            notice: None,
            hints_off: false,
            hints_dismissed: false,
            missing_closed: false,
            run_check: Default::default(),
            previews: HashMap::new(),
            tree_filter: String::new(),
            git_files: HashMap::new(),
            git_at: None,
            git_job: None,
            reveal: false,
            symbols: Default::default(),
            stamps: HashMap::new(),
            stamp_at: None,
            undo_req: None,
            last_change: Default::default(),
            caret_at: None,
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
        self.forget_checks();
        self.term = None;
        self.run_term = None;
        // Tabs with unsaved text stay open, and so does what is known about their files.
        let docs = &self.docs;
        let open = |p: &PathBuf| docs.iter().any(|d| d.path == *p);
        self.conflicts.retain(open);
        self.save_failed.retain(open);
        self.build_from = 0;
        self.root = Some(dir.clone());
        self.classes_changed();
        self.godot.paused = None;
        self.hints_dismissed = false;
        self.missing_closed = false;
        self.run_check = Default::default();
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
        self.tree = self.root.as_deref().map(|r| tree::scan(r, tree::DEPTH)).unwrap_or_default();
        self.tree_at = Some(Instant::now());
        self.tree_job = None;
    }

    /// The same, read in the background: for a save, which must not wait on a big folder.
    pub(super) fn refresh_tree_later(&mut self) {
        let Some(root) = self.root.clone() else { return };
        if cfg!(test) {
            return self.refresh_tree();
        }
        self.tree_at = Some(Instant::now());
        self.tree_job = Some(background::start(move || {
            let tree = tree::scan(&root, tree::DEPTH);
            (root, tree)
        }));
    }

    fn take_tree(&mut self) {
        if let Some(Some((root, tree))) = done(&mut self.tree_job)
            && self.root.as_ref() == Some(&root)
        {
            self.tree = tree;
        }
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
            if !self.read_into_tab(path) {
                return false;
            }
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

    pub fn apply_undo(&mut self, ctx: &egui::Context, redo: bool) {
        if self.step_together(redo) {
            return;
        }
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

    pub fn save_all(&mut self) {
        let mut left = false;
        for i in 0..self.docs.len() {
            if self.docs[i].dirty() {
                // A file changed or deleted outside waits for the answer on its own bar.
                if self.conflicts.contains(&self.docs[i].path) {
                    left = true;
                } else {
                    self.save_or_tell(i);
                }
            }
        }
        if left {
            self.say("Not saved: a file that was changed or deleted outside Code. Open its tab to choose which version stays");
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
        self.build_from = self.output.len();
        if !self.output.is_empty() {
            self.output.push(String::new());
            self.output.push("────────────────────────────────────────".into());
        }
    }

    pub fn current(&self) -> Option<&CodeDoc> {
        self.docs.get(self.cur)
    }

    /// The open file is being written in.
    fn is_editing(&self, ctx: &egui::Context) -> bool {
        self.current().is_some_and(|d| ctx.memory(|m| m.has_focus(d.id())))
    }

    pub fn run(&mut self, ctx: &egui::Context) {
        let Some(root) = self.root.clone() else { return };
        if self.play_game() || self.blocked() {
            return;
        }
        self.save_all();
        let file = self.current().map(|d| d.path.clone());
        let Some(plan) = run::plan_for(&root, file.as_deref()) else {
            self.output.push(run::NOTHING_TO_RUN.into());
            self.show_panel(docks::OUTPUT);
            return;
        };
        if let Some(r) = &mut self.runner {
            r.stop();
        }
        self.section_break();
        self.output.push(format!("> {}", plan.label));
        self.show_panel(docks::OUTPUT);
        let stdin = self.stdin_file.as_ref().and_then(|f| std::fs::read_to_string(f).ok());
        let wake = ctx.clone();
        if stdin.is_none() {
            let wake = ctx.clone();
            match crate::ui::code::terminal::Terminal::start_with(&plan.dir, run::terminal_command(&plan), move || wake.request_repaint()) {
                Ok(t) => {
                    self.run_term = Some(t);
                    self.show_run = true;
                    self.show_panel(docks::TERMINAL);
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
        if let Some(t) = &mut self.run_term {
            t.send(b"\x03");
        }
        if let Some(r) = &mut self.runner {
            r.stop();
            self.output.push("Stopped".into());
        }
    }

    pub fn running(&self) -> bool {
        self.runner.is_some() || self.run_term.as_ref().is_some_and(|t| t.alive() && !t.text().contains(" exited with code "))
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

    /// A program that prints without end keeps only its last lines.
    fn trim_output(&mut self) {
        if self.output.len() > MOST_OUTPUT {
            let gone = self.output.len() - MOST_OUTPUT * 3 / 4;
            self.output.drain(..gone);
            self.build_from = self.build_from.saturating_sub(gone);
            let parsed = self.parsed.get_mut();
            (parsed.0, parsed.1) = (self.build_from, parsed.1.saturating_sub(gone));
        }
    }

    pub fn problems(&self) -> Vec<Row> {
        let mut rows: Vec<Row> = Vec::new();
        for d in &self.docs {
            for g in &d.diags {
                rows.push(Row { file: d.path.clone(), line: g.line as usize, col: g.col as usize, text: g.msg.clone(), warn: g.warn });
            }
        }
        for (file, marks) in self.ide.marks_elsewhere() {
            let rows_of = |g: crate::lang::gdscript::Diag| Row {
                file: file.clone(),
                line: g.line as usize,
                col: g.col as usize,
                text: g.msg,
                warn: g.warn,
            };
            rows.extend(crate::lang::ide::diags_of(marks).into_iter().map(rows_of));
        }
        if let Some(root) = &self.root {
            // Only what is new since the last look is read; a new build or a cleared Output starts over.
            let mut parsed = self.parsed.borrow_mut();
            let (from, upto, found) = &mut *parsed;
            if *from != self.build_from || *upto > self.output.len() {
                (*from, *upto) = (self.build_from, self.build_from);
                found.clear();
            }
            for line in self.output.iter().skip(*upto) {
                let row = crate::csharp::parse_build_line(line)
                    .map(|p| {
                        let file = if p.file.is_absolute() { p.file } else { root.join(p.file) };
                        Row { file, line: p.line as usize, col: p.col as usize, text: format!("{}: {}", p.code, p.message), warn: p.warn }
                    })
                    .or_else(|| run::short_problem(line, root));
                if let Some(row) = row.filter(|row| !found.contains(row)) {
                    found.push(row);
                }
            }
            *upto = self.output.len();
            for row in found.iter() {
                if !rows.contains(row) {
                    rows.push(row.clone());
                }
            }
        }
        rows.sort_by(|a, b| a.warn.cmp(&b.warn).then_with(|| a.file.cmp(&b.file)).then(a.line.cmp(&b.line)));
        rows
    }

    fn terminal_or_output(&mut self, ctx: &egui::Context) {
        self.show_panel(if docks::is_front(ctx, docks::TERMINAL) { docks::OUTPUT } else { docks::TERMINAL });
    }

    fn keys(&mut self, ctx: &egui::Context) {
        // A terminal with the keyboard gets every key: Ctrl+R and Ctrl+L belong to its shell.
        if self.term_focus.is_some_and(|id| ctx.memory(|m| m.has_focus(id))) {
            // Its presses are not turned into the default keys (`key_list::swap_in`), so the list is asked.
            if key_lists::CODE.take(ctx, "terminal") {
                self.terminal_or_output(ctx);
            }
            return;
        }
        // A paused game takes its own keys first; Stop and the rest still work.
        self.paused_keys(ctx);
        self.debug_keys(ctx);
        self.change_keys(ctx);
        self.script_keys(ctx);
        self.nav_keys(ctx);
        self.search_keys(ctx);
        self.jetbrains_keys(ctx);
        let kc = |m: Modifiers, k: Key| take_key(ctx, m, k);
        if kc(Modifiers::COMMAND, Key::Backtick) {
            self.terminal_or_output(ctx);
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
            self.close_tabs(vec![self.docs[self.cur].path.clone()]);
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

    pub fn say(&mut self, msg: impl Into<String>) {
        self.notice = Some((msg.into(), Instant::now()));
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
        self.show_panel(docks::OUTPUT);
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
        self.show_panel(docks::PROBLEMS);
        let wake = ctx.clone();
        match run::Runner::start(&plan, None, move || wake.request_repaint()) {
            Ok(r) => self.runner = Some(r),
            Err(e) => self.output.push(format!("Could not start: {e}")),
        }
    }

    /// Closes these tabs, after asking about the ones with changes.
    fn close_tabs(&mut self, paths: Vec<PathBuf>) {
        self.leave = Some(prefs::Leave::Close(paths));
    }

    fn tabs_ui(&mut self, ui: &mut egui::Ui) {
        let mut close: Vec<PathBuf> = Vec::new();
        let mut pin: Option<PathBuf> = None;
        let mut beside: Option<PathBuf> = None;
        let mut order: Vec<usize> = (0..self.docs.len()).collect();
        order.sort_by_key(|i| !self.pinned.contains(&self.docs[*i].path));
        tabs::strip(ui, |ui| {
            tabs::scroll(ui, "code_file_tabs", |ui| {
                for i in order {
                    let d = &self.docs[i];
                    let pinned = self.pinned.contains(&d.path);
                    let name = d.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let label = if pinned { format!("▪ {name}") } else { name.clone() };
                    let tab = tabs::Document {
                        name: &label,
                        open: i == self.cur,
                        unsaved: d.dirty(),
                        close: (!pinned).then_some("Close  (middle click)"),
                    };
                    let out = tabs::document(ui, &tab, tabs::icon(files::tab_glyph(&name)));
                    let r = out.tab.on_hover_text(d.path.display().to_string());
                    if out.closed {
                        close.push(d.path.clone());
                    } else if r.clicked() {
                        self.cur = i;
                    }
                    menu::right_click(&r, |ui| {
                        if menu::item(ui, if pinned { "unpin" } else { "pin" }, if pinned { "Unpin" } else { "Pin" }).clicked() {
                            pin = Some(d.path.clone());
                            ui.close();
                        }
                        if i != self.cur && menu::item(ui, "split", "Show beside the open file").clicked() {
                            beside = Some(d.path.clone());
                            ui.close();
                        }
                        ui.separator();
                        // Close others and Close all leave the pinned tabs open.
                        let loose = |keep: Option<usize>| -> Vec<PathBuf> {
                            let docs = self.docs.iter().enumerate().filter(|(k, d)| Some(*k) != keep && !self.pinned.contains(&d.path));
                            docs.map(|(_, d)| d.path.clone()).collect()
                        };
                        for (icon, label, paths) in
                            [("close", "Close", vec![d.path.clone()]), ("", "Close others", loose(Some(i))), ("", "Close all", loose(None))]
                        {
                            if menu::item_if(ui, !paths.is_empty(), icon, label).clicked() {
                                close = paths;
                                ui.close();
                            }
                        }
                    });
                }
            });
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
        if !close.is_empty() {
            self.close_tabs(close);
        }
    }

    fn terminal_ui(&mut self, ui: &mut egui::Ui) {
        if self.term.as_ref().is_some_and(|t| !t.alive()) {
            self.term = None;
        }
        if self.run_term.as_ref().is_some_and(|t| !t.alive()) {
            self.run_term = None;
        }
        let asked: Option<PathBuf> = self.term_dir.take();
        if asked.is_some() {
            self.term = None;
            self.show_run = false;
        }
        if self.run_term.is_some() {
            let consoles = [(true, "Run", "The program Run started"), (false, "Your terminal", "Your own shell; Run leaves it alone")];
            theme::segmented(ui, &mut self.show_run, &consoles);
        }
        let run = self.show_run && self.run_term.is_some();
        if !run && self.term.is_none() {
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
        let term = if run { &mut self.run_term } else { &mut self.term };
        if let Some(t) = term {
            let id = egui::Id::unique(if run { "code_run_terminal" } else { "code_terminal" });
            // Else Kiln takes the keyboard back at once, as from any button that was clicked.
            crate::modules::raw_key_owner(id);
            self.term_focus = Some(id);
            t.ui(ui, id);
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
        let rows: Vec<String> = hits.iter().map(|(_, p)| tree::relative(&root, p)).collect();
        let words = pick::Words { title: "Go to file", verb: "Open", hint: "File name", none: "No file has that name" };
        let answer = pick::window(ctx, words, &mut q, &mut sel, &rows);
        self.quick = answer.waiting().then_some((q, sel));
        if let (Answer::Main, Some((_, p))) = (answer, hits.get(sel)) {
            self.open_file(p, None);
        }
    }

    fn editor_ui(&mut self, ui: &mut egui::Ui) {
        self.find_bar(ui);
        let side = self.views.split.clone().and_then(|p| self.docs.iter().position(|d| d.path == p)).filter(|j| *j != self.cur);
        let Some(j) = side else {
            self.main_editor(ui);
            return;
        };
        let (w, h) = (ui.available_width(), ui.available_height());
        ui.horizontal_top(|ui| {
            let half = vec2((w * 0.5 - 6.0).max(100.0), h);
            let down = egui::Layout::top_down(egui::Align::Min);
            ui.allocate_ui_with_layout(half, down, |ui| self.main_editor(ui));
            ui.separator();
            ui.allocate_ui_with_layout(half, down, |ui| {
                let prefs = self.prefs.clone();
                let name = self.docs[j].path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                ui.horizontal(|ui| {
                    ui.label(RichText::new(name).color(theme::TEXT_SECONDARY));
                    if theme::icon_btn(ui, "close", "Close the side view").clicked() {
                        self.views.split = None;
                    }
                });
                if let Some((path, kind)) = self.docs.get(j).and_then(|d| preview::kind_of(&d.path).map(|k| (d.path.clone(), k))) {
                    return self.preview_ui(ui, &path, kind);
                }
                let locked = self.docs.get(j).is_some_and(|d| self.read_only(&d.path));
                if let Some(doc) = self.docs.get_mut(j) {
                    let out = widget::code_view(ui, doc, &prefs, None, &[], &mut widget::Plain);
                    if locked && doc.dirty() {
                        doc.text = doc.saved.clone();
                    }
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
        self.paused_bar(ui);
        if let Some((path, kind)) = self.current().and_then(|d| preview::kind_of(&d.path).map(|k| (d.path.clone(), k))) {
            self.preview_ui(ui, &path, kind);
            return;
        }
        let hover_tip = {
            let at = ui.ctx().data(|d| d.get_temp::<usize>(egui::Id::unique("code_hover_at")));
            let mut tips: Vec<Tip> = Vec::new();
            if let Some(i) = at {
                let word = self.docs.get(self.cur).map(|d| crate::ui::code::text::ide_word(&d.text, i)).unwrap_or_default();
                tips.extend(self.paused_value(&word).or_else(|| self.data_tip(&word)).map(Tip::Plain));
                tips.extend(self.hover_texts(i));
            }
            tips
        };
        self.conflict_bar(ui);
        self.sync_doc_breakpoints();
        self.refresh_git();
        let exec = self.docs.get(self.cur).and_then(|d| self.exec_line(&d.path));
        let prefs = self.prefs.clone();
        self.comp_keys(ui.ctx());
        let query = self.find.as_ref().map(|f| f.q.clone());
        self.prepare_doc(ui.ctx());
        let read_only = self.current().is_some_and(|d| self.read_only(&d.path));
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
            self.edit_breakpoint(l, ui.ctx().pointer_interact_pos());
        }
        self.caret_at = out.caret;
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
    /// Only for the shell's autosave: a file is saved in its own place, the text of an unsaved one is nowhere else.
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        let unsaved: Vec<(&Path, &str)> = self.docs.iter().filter(|d| d.dirty()).map(|d| (d.path.as_path(), d.text.as_str())).collect();
        let mut entries = Entries::new();
        if !unsaved.is_empty() {
            entries.json(disk::UNSAVED, &unsaved);
        }
        entries.into_vec()
    }
    fn load_entries(&mut self, entries: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        self.bring_back(Loaded(entries).json(disk::UNSAVED).unwrap_or_default());
    }
    /// It has no document of its own: `unsaved_files` tells its unsaved work.
    fn revision(&self) -> Option<u64> {
        Some(0)
    }
    fn open_path(&mut self, p: &Path, _cx: &mut TabCtx) -> bool {
        if p.is_dir() {
            self.open_folder(p.to_path_buf());
            return true;
        }
        // A file from elsewhere opens beside what is open: switching would stop the program and close the terminal.
        if self.root.is_none() {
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
            d.diags.push(crate::gdscript::Diag {
                line: 6,
                col: 4,
                end: 9,
                msg: "CS0165: Use of unassigned local variable 'total'".into(),
                warn: false,
                code: None,
                faded: false,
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
        let mut all: Vec<(String, String)> = vec![
            ("code_open_folder".into(), "Open folder".into()),
            ("code_new_project".into(), "New project".into()),
            ("code_go_to_file".into(), "Go to file".into()),
            ("code_save_all".into(), "Save all".into()),
            ("code_refresh".into(), "Refresh the file list".into()),
            ("code_blame".into(), "Show who last changed each line".into()),
            ("code_tests".into(), "Run tests".into()),
            ("code_tasks".into(), "Tasks: commands you run often".into()),
            ("code_snippets".into(), "Your code snippets".into()),
            ("code_sizes".into(), "Sizes of the scripts".into()),
            ("code_reference".into(), "Reference: Ember and engine classes (Shift+F1)".into()),
            ("code_editorconfig".into(), "Add modern C# suggestions (.editorconfig)".into()),
            ("code_settings".into(), "Editor settings".into()),
            ("code_watch".into(), "Run and reload on save (dotnet watch)".into()),
            ("code_check".into(), "Check everything".into()),
            ("code_split".into(), "Show the file beside another".into()),
            ("code_outline".into(), "Show the outline of a file".into()),
            ("code_diff".into(), "Compare with the last commit".into()),
            ("code_history".into(), "Earlier versions of this file".into()),
        ];
        all.extend(self.editor_commands());
        all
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
            "code_tests" => self.show_panel(docks::TESTS),
            "code_tasks" => self.show_panel(docks::TASKS),
            "code_snippets" => self.show_panel(docks::SNIPPETS),
            "code_sizes" => self.show_panel(docks::SIZES),
            "code_reference" => self.godot.reference.open = true,
            "code_outline" => self.show_panel(docks::OUTLINE),
            "code_settings" => self.open_settings(),
            "code_terminal" => self.show_panel(docks::TERMINAL),
            "code_search" => self.find_everywhere(),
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
            _ => self.editor_action(id),
        }
    }
    fn menus(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        self.shell_menus(ui);
    }
    fn has_file_items(&self) -> bool {
        true
    }
    fn file_items(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        self.file_entries(ui);
    }
    fn edit_items(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        self.edit_rows(ui);
    }
    fn bar_middle(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        self.run_buttons(ui);
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        self.pump_godot();
        if let Some(dir) = crate::ui::files::take("code_open_folder") {
            self.leave = Some(prefs::Leave::Folder(dir, None));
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
        self.trim_output();
        self.take_tree();
        self.pump_search(&ctx);
        self.follow_breakpoints();
        self.pump_debug(&ctx);
        self.pump_tests(&ctx);
        self.pump_task(&ctx);
        self.pump_cs(&ctx);
        self.check_scripts(&ctx);
        self.keys(&ctx);
        if self.running() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        theme::chrome_scale(ui.style_mut());
        // These can be asked for with no folder open too.
        self.settings_window(&ctx);
        self.new_project_window(&ctx);
        if self.root.is_none() {
            self.start_screen(ui);
            return;
        }
        self.status_bar(ui);
        self.docks_ui(ui);
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
            if !self.docs.is_empty() {
                self.tabs_ui(ui);
            }
            self.bar_ui(ui);
            self.strip_ui(ui);
            if self.godot.reference.open {
                self.reference_page(ui);
            } else if self.docs.is_empty() {
                let rect = ui.available_rect_before_wrap();
                if theme::empty_part(ui, rect, "No file open", "", &["Go to file"]) == Some(0) {
                    self.quick = Some((String::new(), 0));
                }
            } else {
                self.editor_ui(ui);
            }
        });
        self.quick_ui(&ctx);
        self.breakpoint_window(&ctx);
        self.file_window(&ctx);
        self.leave_window(&ctx);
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
#[cfg(test)]
#[path = "../../../../tests/unit/modules/code/tabs/code/screen_tests.rs"]
mod screen_tests;
