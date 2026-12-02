pub mod run;
pub mod tree;

use super::{Tab, TabCtx};
use crate::csharp::server::{Reply, Server};
use crate::ember::Diag;
use crate::ui::code::text::{hash_of, line_col};
use crate::ui::code::widget::{self, CodeDoc, ViewPrefs};
use crate::ui::theme;
use eframe::egui::{self, Key, Modifiers, RichText, vec2};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bottom {
    Output,
    Problems,
    Found,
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
    pub last_run: Option<(Option<i32>, Duration)>,
    pub bottom: Bottom,
    pub quick: Option<(String, usize)>,
    pub found: Vec<Row>,
    pub found_title: String,
    pub stdin_file: Option<PathBuf>,
    cs: Option<Server>,
    cs_root: Option<PathBuf>,
    hover: Option<((u64, usize), Option<String>)>,
    hover_asked: Option<(u64, usize)>,
    pub find: Option<String>,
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
            last_run: None,
            bottom: Bottom::Output,
            quick: None,
            found: Vec::new(),
            found_title: String::new(),
            stdin_file: None,
            cs: None,
            cs_root: None,
            hover: None,
            hover_asked: None,
            find: None,
        };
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
        self.cs = None;
        self.cs_root = None;
        self.root = Some(dir.clone());
        self.refresh_tree();
        if !cfg!(test) {
            if let Some(f) = state_file() {
                let _ = std::fs::create_dir_all(f.parent().unwrap_or(Path::new(".")));
                let _ = std::fs::write(f, dir.display().to_string());
            }
        }
    }

    pub fn refresh_tree(&mut self) {
        self.tree = self.root.as_deref().map(|r| tree::scan(r, 6)).unwrap_or_default();
        self.tree_at = Some(Instant::now());
    }

    pub fn all_files(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        tree::files(&self.tree, &mut out);
        out
    }

    pub fn open_file(&mut self, path: &Path, at: Option<(usize, usize)>) -> bool {
        if let Some(i) = self.docs.iter().position(|d| d.path == path) {
            self.cur = i;
        } else {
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
        true
    }

    pub fn save(&mut self, i: usize) -> Result<(), String> {
        let Some(d) = self.docs.get_mut(i) else { return Ok(()) };
        crate::project::write_bytes_atomic(&d.path, d.text.as_bytes()).map_err(|e| e.to_string())?;
        d.saved = d.text.clone();
        let path = d.path.clone();
        if let Some(s) = &mut self.cs {
            s.saved(&path);
        }
        if self.tree_at.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
            self.refresh_tree();
        }
        Ok(())
    }

    pub fn save_all(&mut self) {
        for i in 0..self.docs.len() {
            if self.docs[i].dirty() {
                if let Err(e) = self.save(i) {
                    self.output.push(format!("Could not save {}: {e}", self.docs[i].path.display()));
                }
            }
        }
    }

    pub fn close(&mut self, i: usize) {
        if i < self.docs.len() {
            let path = self.docs.remove(i).path;
            if let Some(s) = &mut self.cs {
                s.close(&path);
            }
            self.cur = self.cur.min(self.docs.len().saturating_sub(1));
        }
    }

    pub fn current(&self) -> Option<&CodeDoc> {
        self.docs.get(self.cur)
    }

    pub fn run(&mut self, ctx: &egui::Context) {
        let Some(root) = self.root.clone() else { return };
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
        self.output.clear();
        self.output.push(format!("> {}", plan.label));
        self.bottom = Bottom::Output;
        let stdin = self.stdin_file.as_ref().and_then(|f| std::fs::read_to_string(f).ok());
        let wake = ctx.clone();
        match run::Runner::start(&plan, stdin, move || wake.request_repaint()) {
            Ok(r) => self.runner = Some(r),
            Err(e) => self.output.push(format!("Could not start: {e}")),
        }
    }

    pub fn stop(&mut self) {
        if let Some(r) = &mut self.runner {
            r.stop();
            self.output.push("Stopped".into());
        }
    }

    pub fn running(&self) -> bool {
        self.runner.is_some()
    }

    fn pump_runner(&mut self) {
        let Some(r) = &mut self.runner else { return };
        let more = r.take_lines();
        self.output.extend(more);
        if let Some(code) = r.finished() {
            let more = r.take_lines();
            self.output.extend(more);
            let took = r.started.elapsed();
            self.output.push(match code {
                Some(0) => format!("Done in {:.2} s", took.as_secs_f32()),
                Some(c) => format!("Exited with code {c} after {:.2} s", took.as_secs_f32()),
                None => format!("Ended after {:.2} s", took.as_secs_f32()),
            });
            self.last_run = Some((code, took));
            self.runner = None;
        }
        if self.output.len() > 20_000 {
            let cut = self.output.len() - 20_000;
            self.output.drain(..cut);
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
                if let Some(p) = crate::csharp::parse_build_line(line) {
                    let file = if p.file.is_absolute() { p.file } else { root.join(p.file) };
                    let row =
                        Row { file, line: p.line as usize, col: p.col as usize, text: format!("{}: {}", p.code, p.message), warn: p.warn };
                    if !rows.contains(&row) {
                        rows.push(row);
                    }
                }
            }
        }
        rows.sort_by(|a, b| a.warn.cmp(&b.warn).then_with(|| a.file.cmp(&b.file)).then(a.line.cmp(&b.line)));
        rows
    }

    fn cs_server(&mut self, ctx: &egui::Context) -> Option<&mut Server> {
        let root = self.root.clone()?;
        if self.cs_root.as_ref() != Some(&root) {
            self.cs_root = Some(root.clone());
            self.cs = None;
            if let (Some(setup), Some(project)) = (crate::csharp::setup(), crate::csharp::project_file(&root)) {
                if setup.dotnet_binary().is_file() && setup.language_server().is_file() {
                    let wake = ctx.clone();
                    self.cs = Some(Server::start(setup, root, project, move || wake.request_repaint()));
                }
            }
        }
        self.cs.as_mut()
    }

    fn pump_cs(&mut self, ctx: &egui::Context) {
        let Some(i) = self.docs.get(self.cur).filter(|d| d.lang() == widget::Lang::Cs).map(|_| self.cur) else {
            if let Some(s) = &mut self.cs {
                let _ = s.poll();
            }
            return;
        };
        let (path, text) = (self.docs[i].path.clone(), self.docs[i].text.clone());
        let Some(server) = self.cs_server(ctx) else { return };
        server.sync(&path, &text);
        let diags: Vec<Diag> = server
            .marks(&path)
            .iter()
            .map(|m| Diag {
                line: m.line,
                col: m.col,
                end: if m.end_line == m.line { m.end.max(m.col + 1) } else { m.col + 1 },
                msg: if m.code.is_empty() { m.message.clone() } else { format!("{}: {}", m.code, m.message) },
                warn: m.severity > 1,
                code: None,
            })
            .collect();
        let replies = server.poll();
        self.docs[i].diags = diags;
        for reply in replies {
            match reply {
                Reply::Hover { key, text, .. } => self.hover = Some((key, text)),
                Reply::Definition { spots, .. } => {
                    if let Some(s) = spots.first().filter(|s| s.file.is_file()) {
                        let (file, line, col) = (s.file.clone(), s.line as usize, s.col as usize);
                        self.open_file(&file, Some((line, col)));
                    }
                }
                Reply::References { word, spots } => {
                    self.found_title = format!("Where {word} is used");
                    self.found = spots
                        .iter()
                        .map(|s| {
                            let text = std::fs::read_to_string(&s.file)
                                .ok()
                                .and_then(|t| t.lines().nth(s.line as usize).map(|l| l.trim().to_string()))
                                .unwrap_or_default();
                            Row { file: s.file.clone(), line: s.line as usize, col: s.col as usize, text, warn: false }
                        })
                        .collect();
                    self.bottom = Bottom::Found;
                }
                Reply::Failed { what, message } => self.output.push(format!("C# {what}: {message}")),
                _ => {}
            }
        }
    }

    fn cs_hover_text(&mut self, index: usize) -> Option<String> {
        let d = self.docs.get(self.cur)?;
        if d.lang() != widget::Lang::Cs {
            return None;
        }
        let key = (hash_of(&d.text), index);
        if self.hover_asked != Some(key) {
            let (path, (line, col)) = (d.path.clone(), line_col(&d.text, index));
            if let Some(s) = self.cs.as_mut().filter(|s| s.ready()) {
                s.hover(&path, line, col, key);
                self.hover_asked = Some(key);
            }
        }
        self.hover.as_ref().filter(|(k, _)| *k == key).and_then(|(_, t)| t.clone())
    }

    fn go_definition(&mut self, index: usize) {
        let Some(d) = self.docs.get(self.cur) else { return };
        if d.lang() != widget::Lang::Cs {
            return;
        }
        let (path, text, (line, col)) = (d.path.clone(), d.text.clone(), line_col(&d.text, index));
        if let Some(s) = self.cs.as_mut().filter(|s| s.ready()) {
            s.sync(&path, &text);
            s.definition(&path, line, col, true);
        }
    }

    fn find_references(&mut self) {
        let Some(d) = self.docs.get(self.cur) else { return };
        if d.lang() != widget::Lang::Cs {
            return;
        }
        let (path, text, (line, col)) = (d.path.clone(), d.text.clone(), line_col(&d.text, d.cursor));
        let word = crate::ui::code::text::ide_word(&text, d.cursor);
        if let Some(s) = self.cs.as_mut().filter(|s| s.ready()) {
            s.sync(&path, &text);
            s.references(&path, line, col, &word);
        }
    }

    fn keys(&mut self, ctx: &egui::Context) {
        let kc = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        if kc(Modifiers::COMMAND, Key::P) {
            self.quick = Some((String::new(), 0));
        }
        if kc(Modifiers::COMMAND | Modifiers::SHIFT, Key::S) {
            self.save_all();
        }
        if kc(Modifiers::COMMAND, Key::S) {
            if let Err(e) = self.save(self.cur) {
                self.output.push(format!("Could not save: {e}"));
            }
        }
        if kc(Modifiers::COMMAND, Key::W) {
            self.close(self.cur);
        }
        if kc(Modifiers::COMMAND, Key::F5) || kc(Modifiers::NONE, Key::F5) {
            self.run(ctx);
        }
        if kc(Modifiers::SHIFT, Key::F5) {
            self.stop();
        }
        if kc(Modifiers::COMMAND, Key::G) {
            self.find = Some(":".into());
        }
        if kc(Modifiers::COMMAND, Key::F) {
            self.find = Some(String::new());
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
    }

    fn top(&mut self, ui: &mut egui::Ui) {
        let running = self.running();
        let mut open = false;
        let mut go = false;
        let mut stop = false;
        let title = self.root.as_ref().and_then(|r| r.file_name()).map(|n| n.to_string_lossy().into_owned());
        theme::top_bar(
            ui,
            "code_top",
            |ui| {
                ui.label(RichText::new(title.clone().unwrap_or_else(|| "Code".into())).strong().color(theme::BONE));
                if theme::quiet_button(ui, "Open folder", "Open a folder to work in").clicked() {
                    open = true;
                }
            },
            |ui| {
                if running {
                    if ui.button("Stop").on_hover_text("Shift+F5").clicked() {
                        stop = true;
                    }
                } else if self.root.is_some() && theme::primary_button(ui, "play", "Run", "F5 or Ctrl+F5").clicked() {
                    go = true;
                }
                if let Some((code, took)) = self.last_run {
                    let ok = code == Some(0);
                    ui.label(RichText::new(format!("{:.2} s", took.as_secs_f32())).color(if ok { theme::SUCCESS } else { theme::DANGER }));
                }
            },
        );
        if open {
            crate::tabs::fd::pick_folder("code_open_folder", || {
                crate::tabs::fd::Dialog::new().outside_projects().set_title("A folder to code in")
            });
        }
        if go {
            self.run(ui.ctx());
        }
        if stop {
            self.stop();
        }
    }

    fn tree_ui(&mut self, ui: &mut egui::Ui) {
        let mut open: Option<PathBuf> = None;
        let current = self.current().map(|d| d.path.clone());
        fn walk(ui: &mut egui::Ui, entries: &[tree::Entry], current: Option<&Path>, open: &mut Option<PathBuf>) {
            for e in entries {
                if e.dir {
                    egui::CollapsingHeader::new(RichText::new(&e.name).color(theme::BONE2)).id_salt(("code_dir", &e.path)).show(ui, |ui| {
                        walk(ui, &e.children, current, open);
                    });
                } else {
                    let here = current == Some(e.path.as_path());
                    let r = ui.selectable_label(here, RichText::new(&e.name).color(if here { theme::BONE } else { theme::BONE2 }));
                    if r.clicked() {
                        *open = Some(e.path.clone());
                    }
                }
            }
        }
        egui::ScrollArea::vertical().id_salt("code_tree_scroll").auto_shrink([false, false]).show(ui, |ui| {
            walk(ui, &self.tree, current.as_deref(), &mut open);
        });
        if let Some(p) = open {
            if !self.open_file(&p, None) {
                self.output.push(format!("{} is not a text file", p.display()));
            }
        }
    }

    fn tabs_ui(&mut self, ui: &mut egui::Ui) {
        let mut close: Option<usize> = None;
        ui.horizontal_wrapped(|ui| {
            for (i, d) in self.docs.iter().enumerate() {
                let name = d.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let label = if d.dirty() { format!("{name} ●") } else { name };
                let r = crate::forge_ui::tab_chip(ui, i == self.cur, &label, &d.path.display().to_string());
                if r.clicked() {
                    self.cur = i;
                }
                if r.middle_clicked() {
                    close = Some(i);
                }
                r.context_menu(|ui| {
                    if ui.button("Close").clicked() {
                        close = Some(i);
                        ui.close();
                    }
                });
            }
        });
        if let Some(i) = close {
            self.close(i);
        }
    }

    fn find_ui(&mut self, ui: &mut egui::Ui) {
        let Some(query) = self.find.clone() else { return };
        let mut q = query;
        let mut done = false;
        let mut step = false;
        ui.horizontal(|ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut q).desired_width(260.0).id(egui::Id::new("code_find_bar")));
            if !r.has_focus() && !r.lost_focus() {
                r.request_focus();
            }
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                step = true;
            }
            if ui.input(|i| i.key_pressed(Key::Escape)) || theme::quiet_button(ui, "x", "Close").clicked() {
                done = true;
            }
        });
        if step {
            if let Some(d) = self.docs.get_mut(self.cur) {
                if let Some(line) = q.strip_prefix(':').and_then(|n| n.trim().parse::<usize>().ok()) {
                    d.goto = Some((line.saturating_sub(1), 0));
                    done = true;
                } else if !q.is_empty() {
                    let chars: Vec<char> = d.text.chars().collect();
                    let needle: Vec<char> = q.chars().collect();
                    let from = d.cursor + 1;
                    let hit = (from..chars.len()).chain(0..from.min(chars.len())).find(|&i| chars[i..].starts_with(&needle));
                    if let Some(at) = hit {
                        d.select = Some((at, at + needle.len()));
                        d.cursor = at;
                    }
                }
            }
        }
        self.find = if done { None } else { Some(q) };
    }

    fn bottom_ui(&mut self, ui: &mut egui::Ui) {
        let problems = self.problems();
        ui.horizontal(|ui| {
            let n = problems.len();
            for (b, label) in [
                (Bottom::Output, "Output".to_string()),
                (Bottom::Problems, if n > 0 { format!("Problems {n}") } else { "Problems".into() }),
                (Bottom::Found, if self.found_title.is_empty() { "Found".into() } else { self.found_title.clone() }),
            ] {
                if crate::forge_ui::tab_chip(ui, self.bottom == b, &label, "").clicked() {
                    self.bottom = b;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.bottom == Bottom::Output && theme::quiet_button(ui, "Clear", "Clear the output").clicked() {
                    self.output.clear();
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
        let mut jump: Option<(PathBuf, usize, usize)> = None;
        egui::ScrollArea::vertical()
            .id_salt(("code_bottom", self.bottom as u8))
            .auto_shrink([false, false])
            .stick_to_bottom(self.bottom == Bottom::Output)
            .show(ui, |ui| match self.bottom {
                Bottom::Output => {
                    let root = self.root.clone().unwrap_or_default();
                    for line in &self.output {
                        let spot = run::spot_in(line, &root);
                        let ink = if line.contains("error") {
                            theme::DANGER
                        } else if line.contains("warning") {
                            theme::WARN
                        } else {
                            theme::BONE2
                        };
                        let text = RichText::new(line).monospace().size(12.0).color(ink);
                        if spot.is_some() {
                            if ui.add(egui::Label::new(text.underline()).sense(egui::Sense::click())).clicked() {
                                jump = spot;
                            }
                        } else {
                            ui.label(text);
                        }
                    }
                }
                Bottom::Problems | Bottom::Found => {
                    let rows = if self.bottom == Bottom::Problems { problems.clone() } else { self.found.clone() };
                    let root = self.root.clone().unwrap_or_default();
                    for r in rows {
                        let ink = if self.bottom == Bottom::Found {
                            theme::BONE2
                        } else if r.warn {
                            theme::WARN
                        } else {
                            theme::DANGER
                        };
                        let label = format!("{}:{}  {}", tree::relative(&root, &r.file), r.line + 1, r.text);
                        if ui
                            .add(egui::Label::new(RichText::new(label).size(12.0).color(ink)).sense(egui::Sense::click()).truncate())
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

    fn quick_ui(&mut self, ctx: &egui::Context) {
        let Some((mut q, mut sel)) = self.quick.clone() else { return };
        let root = self.root.clone().unwrap_or_default();
        let mut hits: Vec<(i32, PathBuf)> =
            self.all_files().into_iter().filter_map(|p| tree::fuzzy(&q, &tree::relative(&root, &p)).map(|s| (s, p))).collect();
        hits.sort_by(|a, b| b.0.cmp(&a.0));
        hits.truncate(40);
        let mut pick: Option<PathBuf> = None;
        let mut close = false;
        egui::Window::new("Go to file")
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .anchor(egui::Align2::CENTER_TOP, vec2(0.0, 80.0))
            .show(ctx, |ui| {
                theme::dialog_look(ui);
                let r = ui.add(egui::TextEdit::singleline(&mut q).desired_width(480.0).hint_text("File name"));
                r.request_focus();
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
                for (i, (_, p)) in hits.iter().enumerate() {
                    if ui.selectable_label(i == sel, tree::relative(&root, p)).clicked() {
                        pick = Some(p.clone());
                    }
                }
            });
        self.quick = if close || pick.is_some() { None } else { Some((q, sel.min(hits.len().saturating_sub(1)))) };
        if let Some(p) = pick {
            self.open_file(&p, None);
        }
    }

    fn editor_ui(&mut self, ui: &mut egui::Ui) {
        self.tabs_ui(ui);
        self.find_ui(ui);
        let font = ui.ctx().data(|d| d.get_temp::<f32>(egui::Id::new("ep_code_font"))).unwrap_or(13.5);
        self.prefs.font_size = font;
        let hover_tip = {
            let at = ui.ctx().data(|d| d.get_temp::<usize>(egui::Id::new("code_hover_at")));
            at.and_then(|i| self.cs_hover_text(i)).into_iter().collect::<Vec<String>>()
        };
        let prefs = self.prefs.clone();
        let Some(doc) = self.docs.get_mut(self.cur) else { return };
        let out = widget::code_view(ui, doc, &prefs, None, &hover_tip);
        match out.hover {
            Some(i) => ui.ctx().data_mut(|d| {
                d.insert_temp(egui::Id::new("code_hover_at"), i);
            }),
            None => ui.ctx().data_mut(|d| {
                d.remove::<usize>(egui::Id::new("code_hover_at"));
            }),
        }
        if let Some(i) = out.definition {
            self.go_definition(i);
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
    fn title(&self) -> &'static str {
        "CODE"
    }
    fn unsaved_work(&self) -> bool {
        self.docs.iter().any(|d| d.dirty())
    }
    fn save_work(&mut self) {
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
    fn commands(&self) -> Vec<(String, String)> {
        vec![
            ("code_open_folder".into(), "Open folder".into()),
            ("code_go_to_file".into(), "Go to file (Ctrl+P)".into()),
            ("code_save_all".into(), "Save all (Ctrl+Shift+S)".into()),
            ("code_refresh".into(), "Refresh the file list".into()),
        ]
    }
    fn run_command(&mut self, id: &str) {
        match id {
            "code_open_folder" => crate::tabs::fd::pick_folder("code_open_folder", || {
                crate::tabs::fd::Dialog::new().outside_projects().set_title("A folder to code in")
            }),
            "code_go_to_file" => self.quick = Some((String::new(), 0)),
            "code_save_all" => self.save_all(),
            "code_refresh" => self.refresh_tree(),
            _ => {}
        }
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        if let Some(dir) = crate::tabs::fd::take("code_open_folder") {
            self.open_folder(dir);
        }
        self.pump_runner();
        self.pump_cs(&ctx);
        self.keys(&ctx);
        if self.running() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        self.top(ui);
        if self.root.is_none() {
            let rect = ui.available_rect_before_wrap();
            if theme::empty_state(ui, rect, "Open a folder to start", "", &["Open folder"]) == Some(0) {
                self.run_command("code_open_folder");
            }
            return;
        }
        egui::Panel::left(egui::Id::new("code_tree_panel")).resizable(true).default_size(220.0).show(ui, |ui| self.tree_ui(ui));
        egui::Panel::bottom(egui::Id::new("code_bottom_panel")).resizable(true).default_size(180.0).show(ui, |ui| self.bottom_ui(ui));
        egui::CentralPanel::default().show_inside(ui, |ui| {
            if self.docs.is_empty() {
                let rect = ui.available_rect_before_wrap();
                if theme::empty_state(ui, rect, "No file open", "", &["Go to file"]) == Some(0) {
                    self.quick = Some((String::new(), 0));
                }
            } else {
                self.editor_ui(ui);
            }
        });
        self.quick_ui(&ctx);
    }
}
