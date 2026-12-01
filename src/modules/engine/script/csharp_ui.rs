use super::ide_ui::{char_idx, hash_of, line_col};
use super::*;
use crate::csharp::{
    self, install,
    server::{self, Reply, Server, Suggestion},
};
use crate::ember::{Diag, ide as eide};
use eframe::egui::RichText;
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub(crate) struct CsState {
    pub looked: Option<(Option<PathBuf>, Instant)>,
    pub is_cs: bool,
    pub has_ember: bool,
    pub ready: bool,
    pub setup: Option<csharp::Setup>,
    server: Option<Server>,
    pool: Option<(PathBuf, usize, Vec<Suggestion>)>,
    shown: Vec<Suggestion>,
    hover: Option<((u64, usize), Option<String>)>,
    hover_asked: Option<(u64, usize)>,
    signature: Option<(PathBuf, String)>,
    signature_asked: Option<(PathBuf, u64, usize)>,
    pub actions: Option<(PathBuf, Vec<Value>)>,
    pub built: Arc<Mutex<Option<csharp::Built>>>,
    swap: Option<Option<PathBuf>>,
    pub build_wanted: bool,
    building: Arc<std::sync::atomic::AtomicBool>,
    loaded_exports: Option<u64>,
    start_seen: bool,
    reload_wanted: bool,
    reload_told: bool,
    reselect: Option<(String, String)>,
}

pub(super) fn needs_reload(loaded: Option<u64>, built: &csharp::Built) -> bool {
    built.ok && loaded != Some(built.exports)
}

const SHOWN: usize = 60;

pub(super) fn is_cs_path(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "cs")
}

fn word_start(text: &str, cursor: usize) -> usize {
    let chars: Vec<char> = text.chars().take(cursor).collect();
    let mut at = chars.len();
    while at > 0 && (chars[at - 1].is_alphanumeric() || chars[at - 1] == '_') {
        at -= 1;
    }
    at
}

fn in_string_or_comment(line: &str) -> bool {
    let mut quote = None;
    let mut previous = ' ';
    for c in line.chars() {
        match quote {
            Some(q) => {
                if c == q && previous != '\\' {
                    quote = None;
                }
            }
            None => {
                if c == '"' || c == '\'' {
                    quote = Some(c);
                } else if c == '/' && previous == '/' {
                    return true;
                }
            }
        }
        previous = if previous == '\\' && c == '\\' { ' ' } else { c };
    }
    quote.is_some()
}

fn word_around(text: &str, cursor: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let mut a = cursor.min(chars.len());
    let mut b = a;
    while a > 0 && is_word(chars[a - 1]) {
        a -= 1;
    }
    while b < chars.len() && is_word(chars[b]) {
        b += 1;
    }
    chars[a..b].iter().collect()
}

fn item_of(s: &Suggestion) -> eide::Item2 {
    eide::Item2 { label: s.label.clone(), insert: s.insert.clone(), detail: s.detail.clone(), kind: s.kind }
}

pub(super) fn problem_diag(p: &csharp::Problem) -> Diag {
    let mut d = Diag::err(p.line, p.col, format!("{}: {}", p.code, p.message));
    d.warn = p.warn;
    d
}

pub(super) fn build_lines(root: &Path, built: &csharp::Built) -> Vec<String> {
    let mut lines: Vec<String> = built
        .problems
        .iter()
        .filter(|p| !p.warn)
        .map(|p| {
            format!(
                "SCRIPT ERROR: res://{}:{} {}: {}",
                p.file.strip_prefix(root).unwrap_or(&p.file).display(),
                p.line + 1,
                p.code,
                p.message
            )
        })
        .collect();
    if lines.is_empty() && !built.ok {
        lines.push(format!(
            "SCRIPT ERROR: the C# build failed: {}",
            built.log.lines().find(|l| l.contains("error")).unwrap_or("see the output")
        ));
    }
    lines
}

impl Engine {
    pub(super) fn cs_refresh(&mut self) {
        let project = self.proj.clone();
        if self.xf.x.cs.looked.as_ref().is_some_and(|(p, at)| *p == project && at.elapsed() < Duration::from_secs(2)) {
            return;
        }
        let changed = self.xf.x.cs.looked.as_ref().is_none_or(|(p, _)| *p != project);
        let is_cs = project.as_deref().is_some_and(csharp::is_csharp_project);
        self.xf.x.cs.has_ember = project.as_deref().is_some_and(|p| has_ember(p, 0));
        let setup = if cfg!(test) && std::env::var_os("KILN_CSHARP_DATA").is_none() { None } else { csharp::setup() };
        let ready = is_cs && setup.as_ref().is_some_and(|s| s.ready()) && !matches!(install::job(), install::Job::Working(_));
        let rebin = is_cs != self.xf.x.cs.is_cs || ready != self.xf.x.cs.ready;
        self.xf.x.cs.looked = Some((project, Instant::now()));
        self.xf.x.cs.is_cs = is_cs;
        self.xf.x.cs.ready = ready;
        self.xf.x.cs.setup = setup;
        if changed {
            self.xf.x.cs.build_wanted = false;
            self.xf.x.cs.reload_wanted = false;
            self.xf.x.cs.reselect = None;
            self.xf.x.cs.loaded_exports = None;
            self.xf.x.cs.server = None;
            self.xf.x.cs.pool = None;
            self.xf.x.cs.actions = None;
            self.xf.x.cs.signature = None;
            self.xf.x.cs.hover = None;
        }
        if rebin {
            let launcher = if ready { self.xf.x.cs.setup.as_ref().and_then(|s| s.write_launcher().ok()) } else { None };
            self.xf.x.cs.swap = Some(launcher.or_else(bin_path));
        }
        self.cs_swap_engine();
    }

    fn cs_swap_engine(&mut self) {
        let Some(next) = self.xf.x.cs.swap.clone() else { return };
        if next == self.bin {
            self.xf.x.cs.swap = None;
            return;
        }
        if self.starting.is_some() || self.playing || self.play_import.is_some() {
            return;
        }
        if self.host.is_some() {
            if !self.pending.is_empty() {
                return;
            }
            if self.scene.as_ref().is_some_and(|s| s.dirty) {
                self.call("save", json!([]), Rk::Saved(false));
                return;
            }
            self.stop();
        }
        self.xf.x.cs.swap = None;
        self.bin = next;
        self.crash = Crash::default();
    }

    fn cs_server(&mut self, ctx: &egui::Context) -> Option<&mut Server> {
        if self.xf.x.cs.server.is_none() && self.xf.x.cs.is_cs {
            let setup = self.xf.x.cs.setup.clone().filter(|s| s.ready())?;
            let root = self.proj.clone()?;
            let project = csharp::project_file(&root)?;
            let wake = ctx.clone();
            self.xf.x.cs.server = Some(Server::start(setup, root, project, move || wake.request_repaint()));
        }
        self.xf.x.cs.server.as_mut()
    }

    pub(super) fn cs_status(&self) -> String {
        if !self.xf.x.cs.ready {
            return "C#: not installed. Settings, under Storage, can add it".into();
        }
        self.xf.x.cs.server.as_ref().map_or_else(|| "C#: waiting".into(), |s| s.status())
    }

    pub(super) fn cs_edit(&mut self, ctx: &egui::Context, f: &mut OpenFile) {
        let Some(server) = self.cs_server(ctx) else {
            f.diags.clear();
            return;
        };
        server.sync(&f.path, &f.text);
        f.diags = server
            .marks(&f.path)
            .iter()
            .map(|m| {
                let end = if m.end_line == m.line { m.end.max(m.col + 1) } else { m.col + 1 };
                Diag {
                    line: m.line,
                    col: m.col,
                    end,
                    msg: if m.code.is_empty() { m.message.clone() } else { format!("{}: {}", m.code, m.message) },
                    warn: m.severity > 1,
                    code: None,
                }
            })
            .collect();
    }

    pub(super) fn cs_saved(&mut self, path: &Path) {
        if let Some(s) = &mut self.xf.x.cs.server {
            s.saved(path);
        }
        if is_cs_path(path)
            && self.xf.x.cs.ready
            && self.host.is_some()
            && let Some(root) = self.project()
            && self.xf.x.cs.loaded_exports != Some(csharp::export_signature(&root))
        {
            self.xf.x.cs.build_wanted = true;
        }
    }

    fn cs_follow_builds(&mut self, ctx: &egui::Context) {
        if self.starting.is_none() {
            self.xf.x.cs.start_seen = false;
        } else if !self.xf.x.cs.start_seen {
            self.xf.x.cs.start_seen = true;
            self.xf.x.cs.loaded_exports =
                self.proj.as_deref().filter(|root| csharp::assembly_is_current(root)).map(csharp::export_signature);
        }
        let building = self.xf.x.cs.building.load(std::sync::atomic::Ordering::Acquire);
        if self.xf.x.cs.build_wanted
            && !building
            && !self.playing
            && self.play_import.is_none()
            && let (Some(setup), Some(root)) = (self.xf.x.cs.setup.clone().filter(|_| self.xf.x.cs.ready), self.proj.clone())
        {
            self.xf.x.cs.build_wanted = false;
            let (flag, built, wake) = (self.xf.x.cs.building.clone(), self.xf.x.cs.built.clone(), ctx.clone());
            flag.store(true, std::sync::atomic::Ordering::Release);
            std::thread::spawn(move || {
                let _working = crate::tabs::working("Building C#");
                let result = csharp::build(&setup, &root);
                if let Ok(mut slot) = built.lock() {
                    *slot = Some(result);
                }
                flag.store(false, std::sync::atomic::Ordering::Release);
                wake.request_repaint();
            });
        }
        if building {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        self.cs_reload_engine(ctx);
        self.cs_reselect();
    }

    fn cs_reload_engine(&mut self, ctx: &egui::Context) {
        if !self.xf.x.cs.reload_wanted {
            return;
        }
        if self.host.is_none() {
            self.xf.x.cs.reload_wanted = false;
            return;
        }
        if self.playing || self.starting.is_some() || self.play_import.is_some() || self.pending_play.is_some() || !self.pending.is_empty()
        {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        if self.scene.as_ref().is_some_and(|s| s.dirty) {
            if !self.xf.x.cs.reload_told {
                self.xf.x.cs.reload_told = true;
                notify(Level::Info, "Save the scene to see the new C# fields in the Inspector");
            }
            return;
        }
        let scene: Option<String> = self.scene.as_ref().map(|s| s.path.clone());
        let selected: String = self.sel.clone();
        self.xf.x.cs.reload_wanted = false;
        self.stop();
        self.xf.x.cs.reselect = scene.clone().map(|s| (s, selected));
        self.crash = Crash::default();
        self.crash.scene = scene;
        self.crash.retry_at = Some(Instant::now());
        self.status = "Loading the new C# fields".into();
        ctx.request_repaint();
    }

    fn cs_reselect(&mut self) {
        let Some((path, selected)) = self.xf.x.cs.reselect.clone() else { return };
        let Some(scene) = self.scene.as_ref().filter(|s| !s.tree.is_null()) else { return };
        let found: bool = scene.path == path && find(&scene.tree, &selected).is_some();
        self.xf.x.cs.reselect = None;
        if found {
            self.select(selected);
        }
    }

    pub(super) fn cs_typed(&mut self, f: &mut OpenFile) {
        let start = word_start(&f.text, f.cursor);
        let typed: String = f.text.chars().skip(start).take(f.cursor - start).collect();
        let (line, col) = line_col(&f.text, f.cursor);
        let before: String = f.text.split('\n').nth(line).unwrap_or("").chars().take(col).collect();
        let last = before.chars().last();
        let dot = last == Some('.');
        if !(dot || last.is_some_and(|c| c.is_alphanumeric() || c == '_'))
            || in_string_or_comment(&before)
            || typed.starts_with(|c: char| c.is_ascii_digit())
        {
            f.comp = None;
            return;
        }
        let cached = self
            .xf
            .x
            .cs
            .pool
            .as_ref()
            .filter(|(p, s, _)| *p == f.path && *s == start && !typed.is_empty())
            .map(|(_, _, items)| server::narrow(items, &typed, SHOWN));
        match cached {
            Some(list) => self.cs_show(f, start, &typed, list),
            None => {
                f.comp = None;
                if let Some(s) = &mut self.xf.x.cs.server
                    && (dot || !s.completing())
                {
                    s.sync(&f.path, &f.text);
                    s.complete(&f.path, line, col, f.cursor, dot.then_some('.'));
                }
            }
        }
    }

    pub(super) fn cs_ask_completion(&mut self, f: &mut OpenFile) {
        let (line, col) = line_col(&f.text, f.cursor);
        if let Some(s) = &mut self.xf.x.cs.server {
            s.sync(&f.path, &f.text);
            s.complete(&f.path, line, col, f.cursor, None);
        } else {
            notify(Level::Info, self.cs_status());
        }
    }

    fn cs_show(&mut self, f: &mut OpenFile, start: usize, typed: &str, list: Vec<Suggestion>) {
        if list.is_empty() || (list.len() == 1 && list[0].insert == typed) {
            f.comp = None;
            return;
        }
        let items = list.iter().map(item_of).collect();
        self.xf.x.cs.shown = list;
        f.comp = Some(Comp { items, sel: 0, start, at: f.cursor });
    }

    pub(super) fn cs_accepted(&mut self, path: &Path, text: &str, index: usize) {
        let Some(item) = self.xf.x.cs.shown.get(index).map(|s| s.raw.clone()) else { return };
        self.xf.x.cs.pool = None;
        if let Some(s) = &mut self.xf.x.cs.server {
            s.sync(path, text);
            s.resolve(path, &item);
        }
    }

    pub(super) fn cs_signature(&mut self, f: &OpenFile) -> Option<String> {
        let (line, col) = line_col(&f.text, f.cursor);
        let before: String = f.text.split('\n').nth(line).unwrap_or("").chars().take(col).collect();
        let open = before.chars().fold(0i32, |n, c| match c {
            '(' => n + 1,
            ')' => n - 1,
            _ => n,
        });
        if open <= 0 {
            self.xf.x.cs.signature = None;
            self.xf.x.cs.signature_asked = None;
            return None;
        }
        let key = (f.path.clone(), hash_of(&f.text), f.cursor);
        if self.xf.x.cs.signature_asked.as_ref() != Some(&key) {
            if let Some(s) = &mut self.xf.x.cs.server
                && s.ready()
            {
                s.sync(&f.path, &f.text);
                s.signature(&f.path, line, col);
                self.xf.x.cs.signature_asked = Some(key);
            }
        }
        self.xf.x.cs.signature.as_ref().filter(|(p, _)| *p == f.path).map(|(_, t)| t.clone())
    }

    pub(super) fn cs_hover(&mut self, f: &OpenFile, index: usize) -> Option<String> {
        let word = word_around(&f.text, index);
        if word.is_empty() {
            return None;
        }
        let key = (hash_of(&f.text), word_start(&f.text, index));
        if self.xf.x.cs.hover_asked != Some(key) {
            if let Some(s) = &mut self.xf.x.cs.server
                && s.ready()
            {
                let (line, col) = line_col(&f.text, index);
                s.hover(&f.path, line, col, key);
                self.xf.x.cs.hover_asked = Some(key);
            }
        }
        self.xf.x.cs.hover.as_ref().filter(|(k, _)| *k == key).and_then(|(_, t)| t.clone())
    }

    pub(super) fn cs_definition(&mut self, f: &OpenFile, index: usize, tell: bool) {
        if self.xf.x.cs.server.as_ref().is_none_or(|s| !s.ready()) {
            self.show_symbol_docs(&f.text, index);
            return;
        }
        let (line, col) = line_col(&f.text, index);
        if let Some(s) = &mut self.xf.x.cs.server {
            s.sync(&f.path, &f.text);
            s.definition(&f.path, line, col, tell);
        }
    }
    pub(super) fn cs_references(&mut self, f: &OpenFile) {
        let (line, col) = line_col(&f.text, f.cursor);
        let word = word_around(&f.text, f.cursor);
        if let Some(s) = &mut self.xf.x.cs.server {
            s.sync(&f.path, &f.text);
            s.references(&f.path, line, col, &word);
        }
    }
    pub(super) fn cs_format(&mut self, f: &OpenFile) {
        let tab = 4;
        match &mut self.xf.x.cs.server {
            Some(s) if s.ready() => {
                s.sync(&f.path, &f.text);
                s.format(&f.path, tab);
            }
            _ => notify(Level::Info, self.cs_status()),
        }
    }
    pub(super) fn cs_fixes(&mut self, f: &OpenFile) {
        let (line, col) = line_col(&f.text, f.cursor);
        match &mut self.xf.x.cs.server {
            Some(s) if s.ready() => {
                s.sync(&f.path, &f.text);
                s.actions(&f.path, line, col);
            }
            _ => notify(Level::Info, self.cs_status()),
        }
    }

    pub(super) fn cs_rename(&mut self, path: &Path, old: &str, new: &str) {
        let Some(f) = self.open_files.iter().find(|f| f.path == path) else { return };
        let (line, col) = line_col(&f.text, f.cursor);
        if word_around(&f.text, f.cursor) != old {
            notify(Level::Warn, "Put the cursor back on the name, then rename again");
            return;
        }
        let (text, file) = (f.text.clone(), f.path.clone());
        match &mut self.xf.x.cs.server {
            Some(s) if s.ready() => {
                s.sync(&file, &text);
                s.rename(&file, line, col, new);
            }
            _ => notify(Level::Info, self.cs_status()),
        }
    }

    fn cs_apply_files(&mut self, edits: server::FileEdits) -> usize {
        let root = self.proj.clone();
        let mut changed = 0;
        for (file, list) in edits {
            if list.is_empty() || !root.as_ref().is_some_and(|r| file.starts_with(r)) {
                continue;
            }
            if let Some(i) = self.open_files.iter().position(|f| f.path == file) {
                let mut open = self.open_files.remove(i);
                open.text = server::apply(&open.text, &list);
                self.save_open_file(&mut open);
                self.open_files.insert(i, open);
                changed += 1;
            } else if let Ok(text) = std::fs::read_to_string(&file) {
                let next = server::apply(&text, &list);
                if next != text {
                    match crate::project::write_bytes_atomic(&file, next.as_bytes()) {
                        Ok(()) => {
                            self.record_text(&file, &text, &next);
                            changed += 1;
                        }
                        Err(e) => notify(Level::Error, format!("Could not change {}: {e}", file.display())),
                    }
                }
            }
        }
        changed
    }

    pub(super) fn cs_tick(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        self.cs_refresh();
        if self.xf.x.cs.swap.is_some() {
            self.cs_swap_engine();
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if let Some(problems) = self.xf.x.cs.built.lock().ok().and_then(|mut b| b.take()) {
            self.project_diags.retain(|(p, _)| !is_cs_path(p));
            for p in &problems.problems {
                self.project_diags.push((p.file.clone(), problem_diag(p)));
            }
            if self.host.is_some() && needs_reload(self.xf.x.cs.loaded_exports, &problems) {
                self.xf.x.cs.reload_wanted = true;
                self.xf.x.cs.reload_told = false;
            }
        }
        if !self.xf.x.cs.is_cs {
            return;
        }
        self.cs_follow_builds(ctx);
        let active_cs = self.open_files.iter().any(|f| is_cs_path(&f.path));
        if active_cs {
            self.cs_server(ctx);
        }
        let Some(server) = &mut self.xf.x.cs.server else { return };
        let replies = server.poll();
        let fresh = !std::mem::take(&mut server.fresh_marks).is_empty();
        if server.busy() {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
        if fresh {
            ctx.request_repaint();
        }
        for reply in replies {
            self.cs_reply(ctx, reply, acts);
        }
    }

    fn cs_reply(&mut self, ctx: &egui::Context, reply: Reply, acts: &mut Vec<Act>) {
        match reply {
            Reply::Completion { file, text, cursor, items } => {
                let Some(i) = self.open_files.iter().position(|f| f.path == file) else { return };
                let f = &self.open_files[i];
                let start = word_start(&text, cursor);
                let same_before = f.text.chars().take(start).eq(text.chars().take(start));
                if !same_before || f.cursor < start || word_start(&f.text, f.cursor) != start {
                    return;
                }
                let typed: String = f.text.chars().skip(start).take(f.cursor - start).collect();
                let list = server::narrow(&items, &typed, SHOWN);
                self.xf.x.cs.pool = Some((file, start, items));
                let mut open = self.open_files.remove(i);
                self.cs_show(&mut open, start, &typed, list);
                self.open_files.insert(i, open);
                ctx.request_repaint();
            }
            Reply::Extra { file, edits } => {
                let Some(i) = self.open_files.iter().position(|f| f.path == file) else { return };
                let f = &mut self.open_files[i];
                let (line, col) = line_col(&f.text, f.cursor);
                let added: usize = edits
                    .iter()
                    .filter(|e| (e.to.0 as usize) < line)
                    .map(|e| e.text.matches('\n').count().saturating_sub((e.to.0 - e.from.0) as usize))
                    .sum();
                f.text = server::apply(&f.text, &edits);
                let cursor = char_idx(&f.text, line + added, col);
                f.cursor = cursor;
                self.pending_sel = Some((cursor, cursor));
                ctx.request_repaint();
            }
            Reply::Hover { file: _, key, text } => {
                self.xf.x.cs.hover = Some((key, text));
                ctx.request_repaint();
            }
            Reply::Signature { file, text } => {
                self.xf.x.cs.signature = text.map(|t| (file, t));
                ctx.request_repaint();
            }
            Reply::Definition { spots, tell } => {
                match spots.first().filter(|spot| spot.file.is_file() && self.project().is_some_and(|root| spot.file.starts_with(root))) {
                    Some(spot) => self.cs_go(spot.file.clone(), spot.line, spot.col, acts),
                    None => {
                        let here = self.center.checked_sub(1).and_then(|i| self.open_files.get(i)).map(|f| (f.text.clone(), f.cursor));
                        let shown = here.is_some_and(|(text, cursor)| self.show_symbol_docs(&text, cursor));
                        if !shown && tell {
                            notify(Level::Info, "No definition was found for that name");
                        }
                    }
                }
            }
            Reply::References { word, spots } => {
                let rows = spots
                    .iter()
                    .map(|s| {
                        let text = self
                            .open_files
                            .iter()
                            .find(|f| f.path == s.file)
                            .map(|f| f.text.clone())
                            .or_else(|| std::fs::read_to_string(&s.file).ok())
                            .unwrap_or_default();
                        (s.file.clone(), s.line, s.col, text.split('\n').nth(s.line as usize).unwrap_or("").trim().to_string())
                    })
                    .collect();
                acts.push(Act::Dlg(Dlg::Refs(format!("References to {word}"), rows)));
            }
            Reply::Renamed { edits } => {
                let n = self.cs_apply_files(edits);
                if n == 0 {
                    notify(Level::Info, "Nothing there can be renamed");
                } else {
                    notify(Level::Success, format!("Renamed in {n} file{}", if n == 1 { "" } else { "s" }));
                }
            }
            Reply::Formatted { file, edits } => {
                if let Some(f) = self.open_files.iter_mut().find(|f| f.path == file) {
                    f.text = server::apply(&f.text, &edits);
                }
            }
            Reply::Actions { file, actions } => {
                if actions.is_empty() {
                    notify(Level::Info, "No quick fix for this line");
                } else {
                    self.xf.x.cs.actions = Some((file, actions));
                }
            }
            Reply::Applied { title, edits } => {
                if self.cs_apply_files(edits) == 0 {
                    notify(Level::Info, format!("'{title}' needs more steps than Kiln can do yet"));
                }
            }
            Reply::Failed { what, message } => notify(Level::Warn, format!("C# could not {what}: {message}")),
        }
    }

    fn cs_go(&mut self, file: PathBuf, line: u32, col: u32, acts: &mut Vec<Act>) {
        if let Some(i) = self.open_files.iter().position(|f| f.path == file) {
            self.open_files[i].goto = Some((line as usize, col as usize));
            self.center = i + 1;
            return;
        }
        self.run(Act::OpenFile(file.clone()));
        if let Some(i) = self.open_files.iter().position(|f| f.path == file) {
            self.open_files[i].goto = Some((line as usize, col as usize));
        }
        let _ = acts;
    }

    pub(super) fn cs_fix_window(&mut self, ctx: &egui::Context) {
        let Some((_, actions)) = &self.xf.x.cs.actions else { return };
        let titles: Vec<String> = actions.iter().map(|a| a["title"].as_str().unwrap_or("change").to_string()).collect();
        let (mut chosen, mut close) = (None, false);
        egui::Window::new("Quick fixes").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(
            ctx,
            |ui| {
                theme::dialog_look(ui);
                ui.set_min_width(360.0);
                egui::ScrollArea::vertical().max_height(320.0).min_scrolled_height(240.0).show(ui, |ui| {
                    for (i, title) in titles.iter().enumerate() {
                        if ui.add(egui::Button::new(title).min_size(egui::vec2(340.0, 24.0))).clicked() {
                            chosen = Some(i);
                        }
                    }
                });
                ui.add_space(4.0);
                if ui.button("Cancel").clicked() || theme::esc_pressed(ui.ctx()) {
                    close = true;
                }
            },
        );
        if let Some(i) = chosen
            && let Some((_, actions)) = self.xf.x.cs.actions.take()
            && let (Some(action), Some(server)) = (actions.get(i), &mut self.xf.x.cs.server)
        {
            server.run_action(action);
        }
        if close {
            self.xf.x.cs.actions = None;
        }
    }

    pub(super) fn cs_banner(&mut self, ui: &mut egui::Ui) {
        if !self.xf.x.cs.is_cs {
            return;
        }
        if !self.xf.x.cs.ready {
            egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("This game uses C#, which is an extra download that is not installed.").color(theme::WARN));
                    if ui.button("Open Settings").on_hover_text("Settings, then Storage, then C#").clicked() {
                        crate::tabs::request_tab("customize");
                    }
                });
            });
        }
    }
}

impl Engine {
    pub(super) fn language_badge(&self, ui: &mut egui::Ui) {
        if self.xf.x.cs.has_ember {
            badge(ui, "Ember", theme::EMBER, "This game has Ember scripts (.kn). Kiln turns them into GDScript.");
        }
        let sharp = self.xf.x.cs.is_cs;
        let (text, tint, tip) = if sharp {
            (
                "C# · .NET",
                egui::Color32::from_rgb(168, 120, 220),
                "This is a .NET game: its scripts include C#.\nIt exports to Windows and Linux. It cannot export to the web.",
            )
        } else {
            (
                "GDScript",
                egui::Color32::from_rgb(72, 170, 180),
                "This is a standard game (GDScript and Ember). It can export to every platform, the web included.\nAdding a C# script turns it into a .NET game.",
            )
        };
        badge(ui, text, tint, tip);
    }
}

fn badge(ui: &mut egui::Ui, text: &str, tint: egui::Color32, tip: &str) {
    let galley = ui.painter().layout_no_wrap(text.to_string(), egui::FontId::new(12.0, theme::semibold()), theme::BONE);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(galley.size().x + 18.0, 22.0), egui::Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, text));
    ui.painter().rect_filled(rect, 11.0, tint.gamma_multiply(0.3));
    ui.painter().rect_stroke(rect, 11.0, egui::Stroke::new(1.0, tint), egui::StrokeKind::Inside);
    ui.painter().galley(rect.center() - galley.size() * 0.5, galley, theme::BONE);
    resp.on_hover_text(tip);
}

fn has_ember(folder: &Path, depth: usize) -> bool {
    let Ok(entries) = std::fs::read_dir(folder) else { return false };
    entries.flatten().any(|e| {
        let path = e.path();
        let name = e.file_name();
        if name.to_string_lossy().starts_with('.') || name == "addons" {
            return false;
        }
        match e.file_type() {
            Ok(t) if t.is_dir() => depth < 6 && has_ember(&path, depth + 1),
            _ => path.extension().is_some_and(|x| x == "kn"),
        }
    })
}

fn text_for(class: &str, base: &str, template: u8) -> String {
    csharp::script_text(
        class,
        base,
        match template {
            3 => 2,
            0 => 1,
            _ => 0,
        },
    )
}
pub(super) fn preview(class: &str, base: &str, template: u8) -> String {
    text_for(class, base, template)
}

pub(super) fn add_script(project: &Path, dir: &Path, name: &str, template: u8, base: &str) -> Result<PathBuf, String> {
    let stem = csharp::identifier(name);
    if name.trim().is_empty() {
        return Err("Enter a script name".into());
    }
    let source = dir.join(format!("{stem}.cs"));
    if source.exists() {
        return Err("A script with that name already exists".into());
    }
    csharp::ensure_project(project)?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    std::fs::write(&source, text_for(&stem, base, template)).map_err(|e| e.to_string())?;
    super::scripts::ensure_uid(&source);
    Ok(source)
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/engine/csharp_ui/tests.rs"]
mod tests;
