use super::*;
use crate::ember::{self, Diag, Style, ide};
pub(super) use crate::ui::code::highlight::CODE_THEMES;
#[cfg(test)]
pub(super) use crate::ui::code::highlight::highlight;
use crate::ui::code::text::completed;
#[cfg(test)]
use crate::ui::code::text::empty_pair;
pub(super) use crate::ui::code::text::{char_idx, hash_of, line_col, splice};
use crate::ui::code::widget;
use eframe::egui::{
    text::{CCursor, CCursorRange},
    vec2,
};

pub(super) fn kind_of_path(p: &Path) -> FKind {
    match p.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "gd" => FKind::Gd,
        "kn" => FKind::Kn,
        "cs" => FKind::Cs,
        _ => FKind::Plain,
    }
}

pub(super) fn check_script_files(bin: &Path, root: &Path, files: &[PathBuf]) -> Vec<String> {
    let mut lines: Vec<String> = vec![];
    for batch in files.chunks(8) {
        let outputs: Vec<String> = std::thread::scope(|scope| {
            let jobs: Vec<_> = batch
                .iter()
                .map(|file| {
                    scope.spawn(move || {
                        let rel = format!("res://{}", file.strip_prefix(root).unwrap_or(file).to_string_lossy().replace('\\', "/"));
                        crate::quiet_command::quiet_command(bin)
                            .args(["--headless", "--path"])
                            .arg(root)
                            .args(["--check-only", "--script", &rel])
                            .output()
                            .map(|out| String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr))
                            .unwrap_or_default()
                    })
                })
                .collect();
            jobs.into_iter().map(|j| j.join().unwrap_or_default()).collect()
        });
        for text in outputs {
            let mut keep = false;
            for l in text.lines() {
                if l.starts_with("SCRIPT ERROR")
                    && ["Expected", "Unexpected", "Unterminated", "Mixed use of tabs", "ndent", "Missing", "Unknown character", "Invalid"]
                        .iter()
                        .any(|k| l.contains(k))
                    && !l.contains("not declared")
                {
                    keep = true;
                    lines.push(l.to_string());
                } else if keep && l.trim_start().starts_with("at:") {
                    lines.push(l.to_string());
                    keep = false;
                } else {
                    keep = false;
                }
            }
        }
    }
    lines
}

fn keep_outside_copy(project: Option<&Path>, target: &Path, last_saved: &str, next: &str) -> std::io::Result<Option<PathBuf>> {
    let Ok(disk) = std::fs::read_to_string(target) else { return Ok(None) };
    if disk == last_saved || disk == next {
        return Ok(None);
    }
    let Some(root) = project.map(Path::to_path_buf).or_else(|| target.parent().map(Path::to_path_buf)) else { return Ok(None) };
    let folder = root.join(".kiln").join("conflicts");
    std::fs::create_dir_all(&folder)?;
    let ignore = folder.join(".gdignore");
    if !ignore.exists() {
        std::fs::write(ignore, "")?;
    }
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let copy = folder.join(format!("{stamp}-{}", target.file_name().map_or_else(|| "file".into(), |n| n.to_string_lossy().into_owned())));
    std::fs::write(&copy, disk)?;
    Ok(Some(copy))
}

/// What Forge wraps around the shared editor: its keys, the script list on the left, the shader preview and outline on the right.
struct ForgeAround<'a> {
    eng: &'a mut Engine,
    f: &'a mut OpenFile,
    acts: &'a mut Vec<Act>,
    id: egui::Id,
    style: Style,
    code: bool,
    shader: bool,
    syms: Option<ide::Syms>,
    avail_y: f32,
    jump: Option<u32>,
}

impl widget::Surround for ForgeAround<'_> {
    fn keys(&mut self, ctx: &egui::Context, doc: &mut widget::CodeDoc) -> bool {
        self.f.text = doc.text.clone();
        self.f.cursor = doc.cursor;
        self.f.goto = None;
        let handled = self.eng.editor_keys(ctx, self.f, self.id, self.style, self.code, self.acts);
        if doc.text != self.f.text {
            doc.text = self.f.text.clone();
        }
        doc.cursor = self.f.cursor;
        if let Some(g) = self.f.goto.take() {
            doc.goto = Some(g);
        }
        handled
    }
    fn left_width(&self) -> f32 {
        if self.eng.xf.x.code.scripts_open && self.code { 192.0 } else { 0.0 }
    }
    fn left(&mut self, ui: &mut egui::Ui, _doc: &widget::CodeDoc) {
        if self.left_width() > 0.0 {
            let current: PathBuf = self.f.path.clone();
            self.eng.script_list(ui, &current, (self.avail_y - 12.0).max(80.0), self.acts);
        }
    }
    fn right_width(&self) -> f32 {
        (if self.shader && self.eng.xf.x.preview.code_open { 244.0 } else { 0.0 }) + if self.syms.is_some() { 200.0 } else { 0.0 }
    }
    fn right(&mut self, ui: &mut egui::Ui, doc: &widget::CodeDoc) {
        if self.shader && self.eng.xf.x.preview.code_open {
            let text: String = doc.text.clone();
            self.eng.shader_side_panel(ui, &text, (self.avail_y - 12.0).max(80.0));
        }
        let Some(s) = &self.syms else { return };
        let mut jump: Option<u32> = None;
        egui::Frame::NONE.show(ui, |ui| {
            ui.set_width(200.0);
            ui.vertical(|ui| {
                theme::section(ui, "Outline");
                egui::ScrollArea::vertical().id_salt("ide_outline").auto_shrink([false, false]).show(ui, |ui| {
                    for m in &s.members {
                        let (g, c) = match m.kind {
                            ide::SymKind::Func => ("ƒ", Color32::from_rgb(235, 220, 170)),
                            ide::SymKind::Signal => ("⚡", Color32::from_rgb(190, 150, 230)),
                            ide::SymKind::Class | ide::SymKind::Enum => ("◇", Color32::from_rgb(110, 175, 240)),
                            ide::SymKind::Const | ide::SymKind::EnumVal => ("c", theme::BONE2),
                            _ => ("v", theme::BONE),
                        };
                        if ui
                            .add(
                                egui::Label::new(egui::RichText::new(format!("{g}  {}", m.name)).color(c).size(crate::theme::text::BODY))
                                    .sense(egui::Sense::click()),
                            )
                            .clicked()
                        {
                            jump = Some(m.line);
                        }
                    }
                });
            });
        });
        if jump.is_some() {
            self.jump = jump;
        }
    }
}

impl Engine {
    /// The hover text Forge adds to the shared editor's tooltip: debugger values, C# info, Godot docs and the engine's own answer.
    fn forge_tips(&mut self, f: &mut OpenFile, idx: usize, style: Style, cs: bool, code: bool) -> Vec<String> {
        let (hl, hc) = line_col(&f.text, idx);
        let mut tip: Vec<String> = vec![];
        if let Some(p) = &self.paused {
            let chars: Vec<char> = f.text.chars().collect();
            let is_word = |c: char| c.is_alphanumeric() || c == '_';
            let mut a = idx.min(chars.len());
            let mut b = a;
            while a > 0 && is_word(chars[a - 1]) {
                a -= 1;
            }
            while b < chars.len() && is_word(chars[b]) {
                b += 1;
            }
            let word: String = chars[a..b].iter().collect();
            if !word.is_empty() {
                if let Some(v) = p.vars.iter().find(|v| v.0 == word || v.0.ends_with(&format!("/{word}"))) {
                    tip.insert(0, format!("{word} = {}", v.2));
                }
            }
        }
        if cs {
            if let Some(info) = self.cs_hover(f, idx) {
                tip.push(info);
            }
        } else if code {
            if f.hover.0 != hash_of(&f.text) || f.hover.1 != idx {
                let sig = ide::hover(&f.text, style, hl, hc, &self.db);
                let hit = ide::doc_hit(&f.text, style, hl, hc, &self.db);
                let summary = hit.as_ref().and_then(ide::doc_summary);
                let more = match (&hit, &summary) {
                    (Some(ide::DocHit::Ref(_)), _) => Some("Ctrl+click or F1 for the full reference"),
                    (Some(ide::DocHit::Local(_)), Some(_)) => Some("Ctrl+click to jump to it"),
                    _ => None,
                };
                let text = match (sig, summary) {
                    (Some(a), Some(b)) => Some(format!("{a}\n\u{1}\n{b}{}", more.map(|m| format!("\n\u{1}\n{m}")).unwrap_or_default())),
                    (Some(a), None) => Some(a),
                    (None, Some(b)) => Some(format!("\u{2}{b}{}", more.map(|m| format!("\n\u{1}\n{m}")).unwrap_or_default())),
                    (None, None) => None,
                };
                f.hover = (hash_of(&f.text), idx, text);
            }
            if let Some(h) = &f.hover.2 {
                tip.push(h.clone());
            }
            if self.request_engine_lookup(&f.path, f.kind, &f.text, idx, super::engine_complete::LookupPurpose::Hover) {
                if let Some(info) = self.engine_hover_info(&f.path, hash_of(&f.text), idx) {
                    tip.push(info);
                }
            }
        }
        tip
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/ide_ui/typing_tests.rs"]
mod typing_tests;

impl Engine {
    pub(super) fn new_open_file(&self, path: PathBuf, text: String) -> OpenFile {
        OpenFile {
            kind: kind_of_path(&path),
            saved: text.clone(),
            text,
            path,
            diags: vec![],
            lint_hash: 0,
            lint_at: Instant::now() - Duration::from_secs(5),
            map: vec![],
            comp: None,
            comp_shut: None,
            read_only: false,
            goto: None,
            find: None,
            outline: false,
            cursor: 0,
            hover: (0, 0, None),
            check_msg: None,
            tokens: vec![],
            tokens_hash: 0,
        }
    }
    pub(super) fn res_of(&self, p: &Path) -> String {
        self.project().map(|r| res_path(&r, p)).unwrap_or_default()
    }
    pub(super) fn style_of(f: &OpenFile) -> Style {
        match f.kind {
            FKind::Gd => Style::Gd,
            FKind::Kn => ember::detect(&f.text),
            FKind::Cs => Style::Cs,
            FKind::Plain => Style::Gd,
        }
    }
    pub(super) fn is_code(f: &OpenFile) -> bool {
        !matches!(f.kind, FKind::Plain)
    }
    fn class_hint(f: &OpenFile) -> String {
        let stem = f.path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        crate::ember::names::to_pascal(&stem)
    }

    pub(super) fn save_or_format(&mut self, f: &mut OpenFile) {
        if f.kind == FKind::Cs && self.xf.x.ep.prefs.format_on_save && self.cs_format_save(f) {
            return;
        }
        self.save_open_file(f);
    }

    /// Writes the file; for Ember scripts also writes the generated GDScript next to it.
    // The only way to write an open script: saves atomically and copies outside edits to .kiln/conflicts. Never fs::write an open script.
    pub(super) fn save_open_file(&mut self, f: &mut OpenFile) {
        if f.read_only {
            f.text = f.saved.clone();
            return;
        }
        let before: String = f.saved.clone();
        if self.xf.x.ep.prefs.trim_whitespace && f.kind != FKind::Plain {
            f.text = super::code_extras::trim_lines(&f.text);
        }
        let target = std::fs::canonicalize(&f.path).unwrap_or_else(|_| f.path.clone());
        match keep_outside_copy(self.project().as_deref(), &target, &before, &f.text) {
            Ok(None) => {}
            Ok(Some(copy)) => {
                notify(Level::Warn, format!("This file was changed outside Kiln. That version is kept in {}", copy.display()))
            }
            Err(e) => {
                notify(Level::Error, format!("Not saved: the file changed outside Kiln and a copy of it could not be made: {e}"));
                return;
            }
        }
        if let Err(e) = crate::util::files::save_file(&target, f.text.as_bytes()) {
            notify(Level::Error, format!("Could not save: {e}"));
            return;
        }
        f.saved = f.text.clone();
        let (path, after): (PathBuf, String) = (f.path.clone(), f.text.clone());
        self.record_text(&path, &before, &after);
        if f.kind == FKind::Cs {
            self.cs_saved(&f.path);
            self.scan_project_classes();
            return;
        }
        if f.kind == FKind::Kn {
            match self.compile_kn(&f.path, &f.text) {
                Ok((gd, map)) => {
                    f.map = map;
                    f.check_msg = None;
                    let _ = gd;
                }
                Err(d) => {
                    f.diags = vec![d.clone()];
                    notify(Level::Error, format!("Line {}: {}", d.line + 1, d.msg));
                }
            }
        } else if f.kind == FKind::Gd {
            let (path, text) = (f.path.clone(), f.text.clone());
            self.request_engine_lint(&path, FKind::Gd, &text, false);
        }
        if matches!(f.kind, FKind::Gd | FKind::Kn) && self.host.as_ref().is_some_and(|h| h.is_ready()) {
            let gd = if f.kind == FKind::Kn { f.path.with_extension("gd") } else { f.path.clone() };
            let res = self.res_of(&gd);
            self.call("hot_reload", json!([[res]]), if self.playing { Rk::Quiet } else { Rk::Mut });
        }
        if self.playing && f.kind != FKind::Plain && self.game_host.is_some() {
            let gd = if f.kind == FKind::Kn { f.path.with_extension("gd") } else { f.path.clone() };
            let res = self.res_of(&gd);
            if let Some(g) = &mut self.game_host {
                g.greload(&res);
            }
        }
        self.scan_project_classes();
    }

    pub(super) fn convert_gd_file(&mut self, original: PathBuf, t: &str, acts: &mut Vec<Act>) {
        let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let p = original.with_extension("kn");
        let backup = PathBuf::from(format!("{}.bak", original.display()));
        if p.exists() {
            notify(Level::Warn, "A .kn file with that name exists already");
            return;
        }
        if backup.exists() {
            notify(Level::Warn, format!("{} exists already: remove it first", name(&backup)));
            return;
        }
        if crate::util::files::save_file(&p, t).is_err() {
            return;
        }
        let moved = std::fs::rename(&original, &backup).is_ok();
        match self.compile_kn(&p, t) {
            Ok(_) => {
                notify(
                    Level::Success,
                    if moved {
                        format!(
                            "Made {}: Kiln now writes {} from it; your original is kept as {}",
                            name(&p),
                            name(&original),
                            name(&backup)
                        )
                    } else {
                        "Made the C#-like Ember version next to it".to_string()
                    },
                );
                acts.push(Act::CloseFile(original));
                acts.push(Act::OpenFile(p));
                acts.push(Act::RefreshFiles);
            }
            Err(d) => {
                let _ = std::fs::remove_file(&p);
                if moved {
                    let _ = std::fs::rename(&backup, &original);
                }
                notify(Level::Error, format!("Cannot convert: {}", d.msg));
            }
        }
    }

    pub(super) fn compile_kn(&self, kn: &Path, text: &str) -> Result<(String, Vec<u32>), Diag> {
        let style = ember::detect(text);
        let (gd, map) = ember::compile(text, style)?;
        let out = kn.with_extension("gd");
        let marker = format!("# kiln-generated-from: {}", kn.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
        if let Ok(old) = std::fs::read_to_string(&out) {
            if !old.trim_end().ends_with(&marker) && !old.is_empty() {
                return Err(Diag::err(
                    0,
                    0,
                    format!(
                        "{} exists and was not made by Kiln: rename one of them",
                        out.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
                    ),
                ));
            }
        }
        let body = format!("{}\n{}\n", gd.trim_end(), marker);
        if std::fs::read_to_string(&out).ok().as_deref() != Some(&body) {
            let _ = std::fs::write(&out, body);
        }
        Ok((gd, map))
    }

    pub(super) fn save_changed_scripts(&mut self) {
        for i in 0..self.open_files.len() {
            if self.open_files[i].text != self.open_files[i].saved {
                let mut f = self.open_files.remove(i);
                self.save_open_file(&mut f);
                self.open_files.insert(i, f);
            }
        }
    }

    pub(super) fn scripts_to_check(&self) -> Vec<PathBuf> {
        let Some(root) = self.project() else { return vec![] };
        let since: std::time::SystemTime = self.xf.x.scripts_checked;
        fn walk(d: &Path, out: &mut Vec<PathBuf>) {
            crate::util::files::files_into(d, &crate::util::files::hidden, &|p| p.extension().is_some_and(|x| x == "gd"), out)
        }
        let mut files = vec![];
        walk(&root, &mut files);
        files.retain(|p| std::fs::metadata(p).and_then(|m| m.modified()).is_ok_and(|t| t > since));
        if self.engine_lint_ready() {
            files.retain(|p| {
                let text = std::fs::read_to_string(p).unwrap_or_default();
                let checked = self.xf.x.lint.seen.get(&self.res_of(p)).is_some_and(|s| s.stamp == hash_of(&text));
                let has_error = self.project_diags.iter().any(|(path, d)| path == p && !d.warn);
                !checked || has_error
            });
        }
        files
    }

    pub(super) fn report_script_errors(&mut self, lines: Vec<String>) {
        if let Some(h) = &self.host {
            if let Ok(mut log) = h.log.lock() {
                for line in &lines {
                    super::host::stamp(line);
                    log.push(line.clone());
                }
            }
        }
        notify(Level::Error, lines.first().cloned().unwrap_or_else(|| "A script has an error".into()));
        self.bottom = Bottom::Output;
        self.show_bottom = true;
    }

    pub(super) fn compile_all(&mut self) -> bool {
        let Some(root) = self.project() else { return true };
        let mut ok = true;
        fn walk(d: &Path, out: &mut Vec<PathBuf>) {
            crate::util::files::files_into(d, &crate::util::files::hidden, &|p| p.extension().is_some_and(|x| x == "kn"), out)
        }
        let mut files = vec![];
        walk(&root, &mut files);
        for p in files {
            let text = self
                .open_files
                .iter()
                .find(|f| f.path == p)
                .map(|f| f.text.clone())
                .or_else(|| std::fs::read_to_string(&p).ok())
                .unwrap_or_default();
            if let Err(d) = self.compile_kn(&p, &text) {
                notify(
                    Level::Error,
                    format!("{}:{}: {}", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), d.line + 1, d.msg),
                );
                ok = false;
            }
        }
        ok
    }

    // A running game (and the engine checker) only knows global classes from .godot/global_script_class_cache.cfg, which only the Godot editor or --import rewrites, so Kiln keeps it in sync itself.
    pub(super) fn scan_project_classes(&mut self) {
        let Some(root) = self.project() else { return };
        let mut classes: Vec<String> = vec![];
        let mut parents = HashMap::new();
        fn walk(d: &Path, out: &mut Vec<PathBuf>) {
            crate::util::files::files_into(d, &crate::util::files::hidden, &|p| p.extension().is_some_and(|x| x == "gd"), out)
        }
        let mut files = vec![];
        walk(&root, &mut files);
        let mut pascal: Vec<String> = vec![];
        self.db.tool_classes.clear();
        self.db.script_members.clear();
        for p in files {
            if let Ok(t) = std::fs::read_to_string(&p) {
                let inside = p.strip_prefix(&root).unwrap_or(&p).to_string_lossy().replace('\\', "/");
                self.db.learn_script(&format!("res://{inside}"), &t);
                pascal.extend(ember::names::scan_pascal_members(&t));
                let mut name = None;
                let mut ext = String::new();
                for l in t.lines().take(12) {
                    let l = l.trim();
                    if let Some(n) = l.strip_prefix("class_name ") {
                        name = Some(n.split_whitespace().next().unwrap_or("").trim_end_matches(',').to_string());
                        if let Some(i) = l.find(" extends ") {
                            ext = l[i + 9..].trim().to_string();
                        }
                    } else if let Some(e) = l.strip_prefix("extends ") {
                        ext = e.trim().to_string();
                    }
                }
                if let Some(n) = name.filter(|n| !n.is_empty()) {
                    classes.push(n.clone());
                    parents.insert(n, ext);
                }
            }
        }
        self.db.user_classes = parents;
        self.project_classes = classes;
        if super::class_cache::sync(&root) {
            self.xf.x.game.classes_changed = true;
        }
        ember::names::set_pascal_members(pascal);
        let mut autoloads = HashSet::new();
        if let Ok(t) = std::fs::read_to_string(root.join("project.godot")) {
            let mut inside = false;
            for l in t.lines() {
                if l.starts_with('[') {
                    inside = l.trim() == "[autoload]";
                } else if inside {
                    if let Some((n, _)) = l.split_once('=') {
                        autoloads.insert(n.trim().to_string());
                    }
                }
            }
        }
        let mut known: Vec<String> = autoloads.iter().cloned().collect();
        known.extend(self.project_classes.iter().cloned());
        ember::names::set_globals(known);
        self.db.autoloads = autoloads;
    }

    pub(super) fn bp_target(&self, f: &OpenFile, src_line: u32) -> Option<(String, i64)> {
        match f.kind {
            FKind::Gd => Some((self.res_of(&f.path), src_line as i64 + 1)),
            FKind::Kn => {
                let map = if f.map.is_empty() { ember::compile(&f.text, ember::detect(&f.text)).ok()?.1 } else { f.map.clone() };
                let i = map.iter().position(|m| *m == src_line)?;
                Some((self.res_of(&f.path.with_extension("gd")), i as i64 + 1))
            }
            FKind::Cs | FKind::Plain => None,
        }
    }
    pub(super) fn toggle_breakpoint(&mut self, f: &OpenFile, line: u32) {
        if f.kind == FKind::Cs {
            notify(Level::Info, "Breakpoints do not work in C# scripts yet. GD.Print writes to the Output panel");
            return;
        }
        let set = self.breakpoints.entry(f.path.clone()).or_default();
        let on = if set.contains(&line) {
            set.remove(&line);
            false
        } else {
            set.insert(line);
            true
        };
        if let (Some((res, gl)), Some(d)) = (self.bp_target(f, line), &self.dbg) {
            if d.is_connected() {
                d.send("breakpoint", vec![dbg::Var::Str(res), dbg::Var::Int(gl), dbg::Var::Bool(on)]);
            }
        }
    }
    pub(super) fn stop_in_function(&mut self, f: &OpenFile, name: &str) -> Option<String> {
        let first_line = |text: &str| -> Option<u32> {
            let lines: Vec<&str> = text.split('\n').collect();
            let at = lines.iter().position(|l| super::code_extras::defines(l, name))?;
            lines
                .iter()
                .enumerate()
                .skip(at + 1)
                .find(|(_, l)| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
                .map(|(i, _)| i as u32)
        };
        let (path, line, text) = if let Some(line) = first_line(&f.text) {
            (f.path.clone(), line, f.text.clone())
        } else {
            let root = self.project()?;
            let mut files = vec![];
            crate::util::files::files_into(
                &root,
                &crate::util::files::hidden,
                &|p| p.extension().is_some_and(|x| x == "gd" || x == "kn"),
                &mut files,
            );
            files.into_iter().find_map(|p| {
                let text = std::fs::read_to_string(&p).ok()?;
                first_line(&text).map(|line| (p, line, text))
            })?
        };
        self.breakpoints.entry(path.clone()).or_default().insert(line);
        if path == f.path {
            if let (Some((res, gl)), Some(d)) = (self.bp_target(f, line), &self.dbg) {
                if d.is_connected() {
                    d.send("breakpoint", vec![dbg::Var::Str(res), dbg::Var::Int(gl), dbg::Var::Bool(true)]);
                }
            }
        } else {
            let other = self.new_open_file(path.clone(), text);
            if let (Some((res, gl)), Some(d)) = (self.bp_target(&other, line), &self.dbg) {
                if d.is_connected() {
                    d.send("breakpoint", vec![dbg::Var::Str(res), dbg::Var::Int(gl), dbg::Var::Bool(true)]);
                }
            }
        }
        Some(format!("{}:{}", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), line + 1))
    }

    pub(super) fn sync_breakpoints(&mut self) {
        let Some(d) = &self.dbg else { return };
        let mut sends = vec![];
        for (p, lines) in &self.breakpoints {
            let text = self
                .open_files
                .iter()
                .find(|f| &f.path == p)
                .map(|f| f.text.clone())
                .or_else(|| std::fs::read_to_string(p).ok())
                .unwrap_or_default();
            let mut f = self.new_open_file(p.clone(), text);
            if f.kind == FKind::Kn {
                f.map = ember::compile(&f.text, ember::detect(&f.text)).map(|x| x.1).unwrap_or_default();
            }
            for l in lines {
                if let Some((res, gl)) = self.bp_target(&f, *l) {
                    sends.push((res, gl));
                }
            }
        }
        d.send("set_skip_breakpoints", vec![dbg::Var::Bool(false)]);
        for (res, gl) in sends {
            d.send("breakpoint", vec![dbg::Var::Str(res), dbg::Var::Int(gl), dbg::Var::Bool(true)]);
        }
    }

    pub(super) fn template_diags(&mut self, root: &Path) {
        self.project_diags.retain(|(path, _)| !path.extension().is_some_and(|x| x == "json" || x == "kdlg"));
        if super::hub::kit_state(root, "text") == "Not installed" {
            return;
        }
        for line in super::text_tpl::scan(root) {
            let file_text = std::fs::read_to_string(&line.file).unwrap_or_default();
            let at = super::text_tpl::line_of(&file_text, &line.text);
            for problem in &line.problems {
                self.project_diags.push((
                    line.file.clone(),
                    ember::ast::Diag { line: at, col: 1, end: 1, msg: format!("Text template: {problem}"), warn: true, code: None },
                ));
            }
        }
    }

    /// Opens the source for a Godot location (res:// path and 1-based line), mapping generated GDScript back to the Ember file.
    pub(super) fn locate_and_open(&mut self, res: &str, line: i64) {
        let Some(root) = self.project() else { return };
        let rel = res.trim_start_matches("res://");
        let gd = root.join(rel);
        let kn = gd.with_extension("kn");
        let (path, l0) = if kn.is_file() && std::fs::read_to_string(&gd).map(|t| t.contains("kiln-generated-from")).unwrap_or(false) {
            let text = self
                .open_files
                .iter()
                .find(|f| f.path == kn)
                .map(|f| f.text.clone())
                .or_else(|| std::fs::read_to_string(&kn).ok())
                .unwrap_or_default();
            let map = ember::compile(&text, ember::detect(&text)).map(|x| x.1).unwrap_or_default();
            (kn, map.get((line - 1).max(0) as usize).copied().unwrap_or((line - 1).max(0) as u32))
        } else {
            (gd, (line - 1).max(0) as u32)
        };
        self.run(Act::OpenFile(path.clone()));
        if let Some(i) = self.open_files.iter().position(|f| f.path == path) {
            self.open_files[i].goto = Some((l0 as usize, 0));
        }
        self.exec = Some((path, l0));
    }

    pub(super) fn draw_file(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let i = self.center.saturating_sub(1);
        if i >= self.open_files.len() {
            self.center = 0;
            return;
        }
        let current = self.open_files[i].path.clone();
        let beside = self.xf.x.code.split.clone().filter(|p| *p != current).and_then(|p| self.open_files.iter().position(|o| o.path == p));
        let Some(other) = beside.filter(|_| ui.available_width() > 700.0) else {
            let mut f = self.open_files.remove(i);
            self.edit_file(ui, &mut f, acts);
            self.open_files.insert(i, f);
            return;
        };
        let (first, second) = if i < other { (i, other) } else { (other, i) };
        let mut b = self.open_files.remove(second);
        let mut a = self.open_files.remove(first);
        let (main, side) = if i < other { (&mut a, &mut b) } else { (&mut b, &mut a) };
        ui.columns(2, |columns| {
            self.edit_file(&mut columns[0], main, acts);
            columns[1].horizontal(|ui| {
                ui.label(
                    egui::RichText::new(side.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
                        .size(crate::theme::text::BODY)
                        .color(theme::BONE2),
                );
                if theme::sbtn(ui, "×").on_hover_text("Close the side view").clicked() {
                    self.xf.x.code.split = None;
                }
            });
            self.edit_file(&mut columns[1], side, acts);
        });
        self.open_files.insert(first, a);
        self.open_files.insert(second, b);
    }

    fn edit_file(&mut self, ui: &mut egui::Ui, f: &mut OpenFile, acts: &mut Vec<Act>) {
        if f.read_only {
            let stamp = std::fs::metadata(&f.path).and_then(|m| m.modified()).ok();
            if stamp.is_some()
                && ui.ctx().data(|d| d.get_temp::<Option<std::time::SystemTime>>(egui::Id::unique(("ro_stamp", &f.path)))) != Some(stamp)
            {
                if let Ok(t) = std::fs::read_to_string(&f.path) {
                    f.saved = t.clone();
                    f.text = t;
                }
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(("ro_stamp", &f.path)), stamp));
            }
        }
        let ctx = ui.ctx().clone();
        let style = Self::style_of(f);
        let code = Self::is_code(f);
        let res = self.res_of(&f.path);
        let shader: bool = f.path.extension().is_some_and(|e| e == "gdshader" || e == "gdshaderinc");
        let cs: bool = f.kind == FKind::Cs;
        if cs {
            self.cs_banner(ui);
            self.cs_edit(&ctx, f);
        }
        if code && !cs && hash_of(&f.text) != f.lint_hash && f.lint_at.elapsed() > Duration::from_millis(250) {
            f.lint_hash = hash_of(&f.text);
            f.lint_at = Instant::now();
            let engine_sent: bool = self.request_engine_lint(&f.path, f.kind, &f.text, false);
            if !(engine_sent && self.engine_lint_trusted()) {
                f.diags = crate::lang::ide::Checker::check(&mut super::ide_host::ScriptChecker { eng: self, style }, &f.path, &f.text);
            }
            if let Some(m) = &f.check_msg {
                if f.diags.iter().all(|d| d.warn) {
                    f.diags.push(Diag::err(0, 0, m.clone()));
                }
            }
            ctx.request_repaint_after(Duration::from_millis(300));
        } else if code && !cs && hash_of(&f.text) != f.lint_hash {
            ctx.request_repaint_after(Duration::from_millis(280));
        }
        let (cl, cc) = line_col(&f.text, f.cursor);
        let errs = f.diags.iter().filter(|d| !d.warn).count();
        let warns = f.diags.len() - errs;
        let (mut do_save, mut do_format, mut do_convert, mut do_find, mut do_goline, mut do_outline) =
            (false, false, false, false, false, false);
        let mut show_gd: bool = false;
        let paused = self.paused.is_some();
        egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 2)).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(&res).color(theme::BONE3));
                let badge = match f.kind {
                    FKind::Gd => "GDScript".to_string(),
                    FKind::Kn => format!("Ember · {}", if style == Style::Cs { "C#-like" } else { "GDScript-like" }),
                    FKind::Cs => "C#".to_string(),
                    FKind::Plain => "text".into(),
                };
                ui.label(egui::RichText::new(badge).color(theme::EMBER_HI).size(crate::theme::text::BODY));
                if f.read_only {
                    let from: String =
                        f.path.with_extension("kn").file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    ui.label(
                        egui::RichText::new(format!("read-only, made from {from}")).color(theme::BONE3).size(crate::theme::text::BODY),
                    );
                }
                let unsaved = f.text != f.saved;
                if theme::quiet_button(ui, if unsaved { "Save •" } else { "Save" }, "Ctrl+S").clicked() {
                    do_save = true;
                }
                if cs {
                    if theme::quiet_button(ui, "Format", "Re-lay the code out (Shift+Alt+F)").clicked() {
                        self.cs_format(f);
                    }
                    if theme::quiet_button(ui, "Quick fix", "Fixes and refactorings for this line (Alt+Enter)").clicked() {
                        self.cs_fixes(f);
                    }
                    let status = self.cs_status();
                    ui.label(egui::RichText::new(status).color(theme::BONE3).size(crate::theme::text::BODY));
                }
                if code && !cs {
                    if theme::quiet_button(ui, "Format", "Re-lay the code out (Shift+Alt+F)").clicked() {
                        do_format = true;
                    }
                }
                if shader
                    && f.path.extension().is_some_and(|e| e == "gdshader")
                    && ui
                        .selectable_label(self.xf.x.preview.code_open, "Preview")
                        .on_hover_text("Draw the shader beside the code as you type")
                        .clicked()
                {
                    self.xf.x.preview.code_open = !self.xf.x.preview.code_open;
                    self.xf.x.preview.asked_at = None;
                }
                if theme::quiet_button(ui, "Find", "Ctrl+F").clicked() {
                    do_find = true;
                }
                if f.kind == FKind::Kn && theme::quiet_button(ui, "GDScript", "See the GDScript made from this file (read-only)").clicked()
                {
                    show_gd = true;
                }
                let mut outline_on: bool = f.outline;
                if theme::chip_toggle(ui, &mut outline_on, "Outline").on_hover_text("Show the symbols of this script").clicked() {
                    do_outline = true;
                }
                if code && !cs {
                    let chosen: (usize, usize) = egui::text_edit::TextEditState::load(&ctx, egui::Id::unique(("ide_edit", &f.path)))
                        .and_then(|st| st.cursor.char_range())
                        .map(|r| {
                            let (a, b) = (r.primary.index.0, r.secondary.index.0);
                            (a.min(b), a.max(b))
                        })
                        .unwrap_or((f.cursor, f.cursor));
                    let convert = match f.kind {
                        FKind::Kn if style == Style::Cs => "Rewrite as GDScript-like",
                        FKind::Kn => "Rewrite as C#-like",
                        _ => "Rewrite as Ember C#-like",
                    };
                    self.code_more_menu(ui, f, chosen, acts, (convert, &mut do_convert, &mut do_goline));
                }
                if f.kind == FKind::Gd || f.kind == FKind::Kn {
                    let _ = paused;
                }
                ui.label(
                    egui::RichText::new(format!(
                        "Ln {}, Col {}   {} error{}  {} warning{}",
                        cl + 1,
                        cc + 1,
                        errs,
                        if errs == 1 { "" } else { "s" },
                        warns,
                        if warns == 1 { "" } else { "s" }
                    ))
                    .color(if errs > 0 { crate::theme::DANGER } else { theme::BONE3 })
                    .size(crate::theme::text::BODY),
                );
            });
        });
        if do_save {
            self.save_or_format(f);
        }
        if do_format {
            match ember::format(&f.text, style, &Self::class_hint(f)) {
                Ok(t) => {
                    f.text = t;
                }
                Err(d) => notify(Level::Error, format!("Cannot format: line {}: {}", d.line + 1, d.msg)),
            }
        }
        if do_convert {
            match f.kind {
                FKind::Kn => match ember::convert(&f.text, style, &Self::class_hint(f)) {
                    Ok(t) => f.text = t,
                    Err(d) => notify(Level::Error, format!("Cannot convert: line {}: {}", d.line + 1, d.msg)),
                },
                _ => match ember::convert(&f.text, Style::Gd, &Self::class_hint(f)) {
                    Ok(t) => self.convert_gd_file(f.path.clone(), &t, acts),
                    Err(d) => notify(Level::Error, format!("Cannot convert: line {}: {}", d.line + 1, d.msg)),
                },
            }
        }
        if do_find {
            f.find = Some(FindBar::opened(false));
        }
        if do_goline {
            acts.push(Act::Dlg(Dlg::GotoLine(String::new())));
        }
        if show_gd {
            acts.push(Act::OpenFile(f.path.with_extension("gd")));
        }
        if do_outline {
            f.outline = !f.outline;
        }
        if let Some(p) = self.paused.clone() {
            egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 2)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!("Paused{}", if p.error.is_empty() { String::new() } else { format!(": {}", p.error) }))
                            .color(theme::EMBER_HI),
                    );
                    for (glyph, label, keys, what) in super::menubar::DEBUG_STEPS {
                        if super::menubar::transport_button(ui, glyph, label, &format!("{label} ({keys})"), what == "continue").clicked() {
                            acts.push(Act::Debug(what));
                        }
                    }
                });
            });
        }
        // find bar: the same bar Code uses (ui::code::find)
        if f.find.is_some() {
            let mut picked: Option<(usize, usize)> = None;
            egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 2)).show(ui, |ui| {
                let mut t =
                    crate::ui::code::find::Target { text: &mut f.text, cursor: &mut f.cursor, goto: &mut f.goto, select: &mut picked };
                if let Some(message) = crate::ui::code::find::bar_ui(ui, &mut f.find, &mut t, egui::Id::unique(("ide_find_bar", &f.path))) {
                    notify(Level::Info, message);
                }
            });
            if picked.is_some() {
                self.pending_sel = picked;
            }
        }
        let selecting = egui::text_edit::TextEditState::load(&ctx, egui::Id::unique(("ide_edit", &f.path)))
            .and_then(|s| s.cursor.char_range())
            .is_some_and(|r| r.primary.index.0 != r.secondary.index.0);
        if cs
            && !selecting
            && ctx.memory(|m| m.has_focus(egui::Id::unique(("ide_edit", &f.path))))
            && let Some(hint) = self.cs_signature(f)
        {
            float_hint(&ctx, &f.path, |ui| {
                ui.label(egui::RichText::new(hint.replace('\n', "    ")).monospace().size(crate::theme::text::BODY).color(theme::EMBER_HI));
            });
        }
        if code && !cs && !selecting && ctx.memory(|m| m.has_focus(egui::Id::unique(("ide_edit", &f.path)))) {
            let (l, c) = line_col(&f.text, f.cursor);
            let key = egui::Id::unique(("sig", &f.path));
            let h = hash_of(&f.text) ^ (f.cursor as u64).wrapping_mul(0x9E37);
            let cached: Option<(u64, Option<ide::Sig2>)> = ctx.data(|d| d.get_temp(key));
            let sig = match cached {
                Some((hh, s)) if hh == h => s,
                _ => {
                    let s = ide::signature(&f.text, style, l, c, &self.db);
                    ctx.data_mut(|d| d.insert_temp(key, (h, s.clone())));
                    s
                }
            };
            let sent_hint: bool = sig.is_some() && self.request_engine_hint(&f.path, f.kind, &f.text, f.cursor);
            if sig.is_none() {
                self.clear_engine_hint();
            }
            let engine_hint: Option<String> = if sent_hint { self.engine_hint_for(&f.path) } else { None };
            if let Some(hint_text) = &engine_hint {
                float_hint(&ctx, &f.path, |ui| super::engine_complete::draw_hint(ui, hint_text));
            } else if let Some(sg) = sig {
                float_hint(&ctx, &f.path, |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.label(egui::RichText::new(format!("{}(", sg.name)).monospace().size(crate::theme::text::BODY).color(theme::BONE2));
                    for (i, p) in sg.params.iter().enumerate() {
                        if i > 0 {
                            ui.label(egui::RichText::new(", ").monospace().size(crate::theme::text::BODY).color(theme::BONE3));
                        }
                        ui.label(egui::RichText::new(p).monospace().size(crate::theme::text::BODY).strong().color(if i == sg.active {
                            theme::EMBER_HI
                        } else {
                            theme::BONE3
                        }));
                    }
                    ui.label(
                        egui::RichText::new(format!("){}", if sg.ret.is_empty() { String::new() } else { format!(" -> {}", sg.ret) }))
                            .monospace()
                            .size(crate::theme::text::BODY)
                            .color(theme::BONE2),
                    );
                });
            }
        }
        // editor: Code and Forge draw the very same widget (ui::code::widget::code_view); Forge adds its shortcuts, side panels and popups around it
        let id = egui::Id::unique(("ide_edit", &f.path));
        let focused = ctx.memory(|m| m.has_focus(id));
        let prefs: super::editor_prefs::EditorPrefs = self.xf.x.ep.prefs.clone();
        super::code_extras::undo_steps(&ctx, id, prefs.undo_pause);
        if self.xf.x.code.carets_for != f.path {
            self.xf.x.code.carets.clear();
            self.xf.x.code.carets_for = f.path.clone();
        }
        let folds: std::collections::BTreeSet<usize> = self.xf.x.code.folds.get(&f.path).cloned().unwrap_or_default();
        let marks: std::collections::BTreeSet<usize> = self.xf.x.code.bookmarks.get(&f.path).cloned().unwrap_or_default();
        let lang = match f.kind {
            FKind::Gd => widget::Lang::Gd,
            FKind::Kn => widget::Lang::Kn,
            FKind::Cs => widget::Lang::Cs,
            FKind::Plain if shader => widget::Lang::CLike,
            FKind::Plain => widget::Lang::Plain,
        };
        let bps: std::collections::BTreeSet<u32> = self.breakpoints.get(&f.path).cloned().unwrap_or_default();
        let special: std::collections::BTreeSet<u32> = bps
            .iter()
            .copied()
            .filter(|line| {
                self.bp_target(f, *line).is_some_and(|(res, gl)| self.bp_cond.get(&(res, gl)).is_some_and(|c| !c.trim().is_empty()))
            })
            .collect();
        let exec: Option<u32> = self.exec.as_ref().filter(|e| e.0 == f.path).map(|e| e.1);
        let hover_key = egui::Id::unique(("ide_hover_idx", &f.path));
        let hover_before: Option<usize> = ctx.data(|d| d.get_temp(hover_key));
        let tips: Vec<String> = match hover_before {
            Some(idx) => self.forge_tips(f, idx, style, cs, code),
            None => vec![],
        };
        let mut doc = widget::CodeDoc {
            path: f.path.clone(),
            text: f.text.clone(),
            cursor: f.cursor,
            diags: f.diags.clone(),
            tokens: f.tokens.clone(),
            tokens_hash: f.tokens_hash,
            folds: folds.clone(),
            marks: marks.clone(),
            breakpoints: bps,
            special,
            carets: self.xf.x.code.carets.clone(),
            goto: f.goto.take(),
            select: self.pending_sel.take(),
            edit_id: Some(id),
            lang_override: Some(lang),
            spelling: if prefs.spell_check && code { super::code_extras::spelling_marks(&ctx, &f.text, style) } else { vec![] },
            found: f.find.as_ref().map(|fb| crate::ui::code::find::find_all(&f.text, &fb.q)).unwrap_or_default(),
            ..Default::default()
        };
        let view_prefs = widget::ViewPrefs {
            font_size: ctx.data(|d| d.get_temp::<f32>(egui::Id::unique("ep_code_font"))).unwrap_or(13.5),
            tab_size: prefs.tab_size,
            line_numbers: prefs.line_numbers,
            auto_indent: prefs.auto_indent,
            wrap: prefs.wrap_lines,
            theme: prefs.code_theme,
            minimap: prefs.minimap && code,
            guides: true,
            whitespace: false,
        };
        let syms = if f.outline && code { Some(super::code_extras::symbols_of(&f.text, style, cs)) } else { None };
        let avail_y: f32 = ui.available_size_before_wrap().y;
        let before_text_len = f.text.len();
        let (res, jump) = {
            let mut around =
                ForgeAround { eng: &mut *self, f: &mut *f, acts: &mut *acts, id, style, code, shader, syms, avail_y, jump: None };
            let res = widget::code_view(ui, &mut doc, &view_prefs, exec, &tips, &mut around);
            (res, around.jump)
        };
        let _ = before_text_len;
        f.text = if f.read_only { f.saved.clone() } else { doc.text.clone() };
        f.cursor = doc.cursor;
        if let Some(g) = doc.goto.take() {
            f.goto = Some(g);
        }
        if doc.folds != folds {
            self.xf.x.code.folds.insert(f.path.clone(), doc.folds.clone());
        }
        if doc.marks != marks {
            self.xf.x.code.bookmarks.insert(f.path.clone(), doc.marks.clone());
        }
        self.xf.x.code.carets = doc.carets.clone();
        let gutter_click: Option<u32> = res.breakpoint_toggled;
        let gutter_rclick: Option<u32> = res.gutter_menu;
        let def_req: Option<usize> = res.definition;
        if let Some(i) = res.hover {
            ctx.data_mut(|d| d.insert_temp(hover_key, i));
        } else {
            ctx.data_mut(|d| {
                d.remove::<usize>(hover_key);
            });
        }
        if let Some(spot) = res.caret_top {
            ctx.data_mut(|d| d.insert_temp(egui::Id::unique(("ide_hint_at", &f.path)), spot));
        }
        if let (Some(response), Some(drop)) =
            (&res.response, res.response.as_ref().and_then(|r| r.dnd_release_payload::<super::types::NodeDrop>()))
        {
            let _ = response;
            let declare = ui.input(|i| i.modifiers.command);
            let text = super::types::node_drop_text(&drop, &f.path, declare);
            let at = res.pointer_index.unwrap_or(f.cursor);
            let (at, text) = if declare {
                let start = f.text.chars().take(at).collect::<String>().rfind('\n').map_or(0, |b| f.text[..=b].chars().count());
                (start, format!("{text}\n"))
            } else {
                (at, text)
            };
            let byte = f.text.char_indices().nth(at).map_or(f.text.len(), |(b, _)| b);
            f.text.insert_str(byte, &text);
            f.cursor = at + text.chars().count();
        }
        if code {
            if let Some(response) = &res.response {
                self.symbol_menu(response, f);
            }
        }
        if res.changed && focused && cs {
            self.cs_typed(f);
        }
        if res.changed && focused && code && !cs {
            let (l, c) = line_col(&f.text, f.cursor);
            let before: String = f.text.split('\n').nth(l).unwrap_or("").chars().take(c).collect();
            let trig = before.chars().last().is_some_and(|ch| ch.is_alphanumeric() || ch == '_' || ch == '.')
                && !quiet_spot(&before, style == ember::Style::Cs)
                && !naming_spot(&before, style == ember::Style::Cs);
            if trig && self.request_engine_completion(&f.path, f.kind, &f.text, f.cursor, false) {
            } else if trig {
                let (start, items) = ide::complete(&f.text, style, l, c, &self.db, &self.project_classes);
                let dot = before.ends_with('.');
                if !items.is_empty()
                    && (dot || c > start)
                    && !(items.len() == 1 && items[0].label == before.chars().skip(start).collect::<String>())
                {
                    f.comp = Some(Comp { items, sel: 0, start: char_idx(&f.text, l, start), at: f.cursor });
                } else {
                    f.comp = None;
                }
            } else {
                f.comp = None;
            }
        }
        if f.comp.as_ref().is_some_and(|c| c.at != f.cursor && !res.changed) {
            f.comp = None;
        }
        if let (Some(cp), Some(caret)) = (&mut f.comp, res.caret) {
            let at = caret + vec2(0.0, 2.0);
            let rows: Vec<(char, &str, &str)> = cp.items.iter().map(|it| (it.kind, it.label.as_str(), it.detail.as_str())).collect();
            let chosen = crate::lang::ide::popups::completion_popup(&ctx, id.with("comp"), at, &rows, cp.sel);
            if let Some(k) = chosen {
                cp.sel = k;
                self.comp_accept = true;
            }
        }
        if let Some(l) = jump {
            f.goto = Some((l as usize, 0));
        }
        if let Some(l) = gutter_click {
            self.toggle_breakpoint(f, l);
        }
        if let Some(l) = gutter_rclick {
            if !self.breakpoints.get(&f.path).is_some_and(|set| set.contains(&l)) {
                self.toggle_breakpoint(f, l);
            }
            if let Some((res, gl)) = self.bp_target(f, l) {
                let current: String = self.bp_cond.get(&(res.clone(), gl)).cloned().unwrap_or_default();
                self.bp_edit = Some((res, gl, current));
            }
        }
        if self.comp_accept {
            self.comp_accept = false;
            self.accept_completion(&ctx, f, id);
        }
        if let Some(idx) = def_req {
            self.go_to_definition(f, idx, style, false);
        }
        // actions requested by editor_keys
        if let Some(a) = self.editor_action.take() {
            match a {
                EditorAct::Definition => {
                    let idx = f.cursor;
                    self.go_to_definition(f, idx, style, true);
                }
                EditorAct::Docs => {
                    if !self.show_symbol_docs(&f.text, f.cursor) {
                        notify(Level::Info, "There is no documentation for that name");
                    }
                }
                EditorAct::References if cs => self.cs_references(f),
                EditorAct::Callers if cs => self.cs_callers(f),
                EditorAct::Implementations if cs => self.cs_implementations(f),
                EditorAct::Peek => self.cs_peek(f),
                EditorAct::SymbolsFile => self.cs_symbols(false),
                EditorAct::SymbolsProject => self.cs_symbols(true),
                EditorAct::FormatSave => {
                    if !self.cs_format_save(f) {
                        self.save_open_file(f);
                    }
                }
                EditorAct::Format if cs => self.cs_format(f),
                EditorAct::Rename if cs => {
                    let (l, c) = line_col(&f.text, f.cursor);
                    if let Some((w, _, _)) = ide::word_at(&f.text, l, c) {
                        acts.push(Act::Dlg(Dlg::Rename { path: f.path.clone(), old: w.clone(), new: w, project: false, local_line: None }));
                    }
                }
                EditorAct::References => {
                    let (l, c) = line_col(&f.text, f.cursor);
                    if let Some((w, _, _)) = ide::word_at(&f.text, l, c) {
                        let range = ide::function_range(&f.text, style, l as u32).filter(|_| self.is_local(f, style, &w, l));
                        let mut rows: Vec<(PathBuf, u32, u32, String)> = vec![];
                        for (a, b, _) in ide::references(&f.text, style, &w, range) {
                            rows.push((f.path.clone(), a, b, f.text.split('\n').nth(a as usize).unwrap_or("").trim().to_string()));
                        }
                        if range.is_none() {
                            rows.extend(self.project_refs(&w, &f.path, style));
                        }
                        acts.push(Act::Dlg(Dlg::Refs(format!("References to {w}"), rows)));
                    }
                }
                EditorAct::StopInFunction => {
                    let (l, c) = line_col(&f.text, f.cursor);
                    if let Some((w, _, _)) = ide::word_at(&f.text, l, c) {
                        match self.stop_in_function(f, &w) {
                            Some(place) => notify(Level::Info, format!("The game stops when {w}() starts ({place})")),
                            None => notify(Level::Warn, format!("No function called {w} was found in the game's scripts")),
                        }
                    }
                }
                EditorAct::Callers | EditorAct::Implementations => {
                    let (l, c) = line_col(&f.text, f.cursor);
                    if let Some((w, _, _)) = ide::word_at(&f.text, l, c) {
                        let mut rows: Vec<(PathBuf, u32, u32, String)> = ide::references(&f.text, style, &w, None)
                            .into_iter()
                            .map(|(a, b, _)| (f.path.clone(), a, b, f.text.split('\n').nth(a as usize).unwrap_or("").trim().to_string()))
                            .collect();
                        rows.extend(self.project_refs(&w, &f.path, style));
                        let callers = matches!(a, EditorAct::Callers);
                        rows.retain(
                            |row| if callers { super::code_extras::calls(&row.3, &w) } else { super::code_extras::defines(&row.3, &w) },
                        );
                        let title = if callers { format!("Calls to {w}") } else { format!("Where {w} is written") };
                        acts.push(Act::Dlg(Dlg::Refs(title, rows)));
                    }
                }
                EditorAct::Rename => {
                    let (l, c) = line_col(&f.text, f.cursor);
                    if let Some((w, _, _)) = ide::word_at(&f.text, l, c) {
                        let local = self.is_local(f, style, &w, l);
                        acts.push(Act::Dlg(Dlg::Rename {
                            path: f.path.clone(),
                            old: w.clone(),
                            new: w,
                            project: false,
                            local_line: if local { Some(l as u32) } else { None },
                        }));
                    }
                }
                EditorAct::Find(replace) => {
                    f.find = Some(FindBar::opened(replace));
                }
                EditorAct::FindNext(forward) => match f.find.clone() {
                    None => f.find = Some(FindBar::opened(false)),
                    Some(fb) => {
                        let mut picked: Option<(usize, usize)> = None;
                        let mut t = crate::ui::code::find::Target {
                            text: &mut f.text,
                            cursor: &mut f.cursor,
                            goto: &mut f.goto,
                            select: &mut picked,
                        };
                        crate::ui::code::find::step(&mut t, &fb.q, !forward);
                        if picked.is_some() {
                            self.pending_sel = picked;
                        }
                    }
                },
                EditorAct::Format => {
                    if let Ok(t) = ember::format(&f.text, style, &Self::class_hint(f)) {
                        f.text = t;
                    }
                }
                EditorAct::Save => self.save_or_format(f),
                EditorAct::TrimSpaces | EditorAct::IndentTabs | EditorAct::IndentSpaces => {
                    let ends_nl = f.text.ends_with('\n');
                    let lines: Vec<String> = f
                        .text
                        .lines()
                        .map(|line| {
                            let line = line.trim_end();
                            let body = line.trim_start_matches([' ', '\t']);
                            let lead = &line[..line.len() - body.len()];
                            let width: usize = lead.chars().map(|c| if c == '\t' { 4 } else { 1 }).sum();
                            match a {
                                EditorAct::IndentTabs => format!("{}{}{body}", "\t".repeat(width / 4), " ".repeat(width % 4)),
                                EditorAct::IndentSpaces => format!("{}{body}", " ".repeat(width)),
                                _ => line.to_string(),
                            }
                        })
                        .collect();
                    let mut text = lines.join("\n");
                    if ends_nl {
                        text.push('\n');
                    }
                    if text != f.text {
                        f.text = text;
                        f.cursor = f.cursor.min(f.text.chars().count());
                    }
                }
                EditorAct::GotoLine => acts.push(Act::Dlg(Dlg::GotoLine(String::new()))),
                EditorAct::Breakpoint => {
                    let (l, _) = line_col(&f.text, f.cursor);
                    self.toggle_breakpoint(f, l as u32);
                }
            }
        }
    }

    fn symbol_menu(&mut self, response: &egui::Response, f: &mut OpenFile) {
        let (line, column) = line_col(&f.text, f.cursor);
        let word = ide::word_at(&f.text, line, column).map(|w| w.0);
        let sharp = f.kind == FKind::Cs;
        response.context_menu(|ui| {
            ui.set_min_width(250.0);
            let mut row = |ui: &mut egui::Ui, on: bool, label: &str, keys: &str, act: EditorAct| {
                let glyph = match act {
                    EditorAct::Definition => "open",
                    EditorAct::Docs => "help",
                    EditorAct::References => "search",
                    EditorAct::Rename => "pen",
                    EditorAct::Callers => "linked",
                    EditorAct::Implementations => "layers",
                    EditorAct::StopInFunction => "stop",
                    EditorAct::Format | EditorAct::TrimSpaces | EditorAct::IndentTabs | EditorAct::IndentSpaces => "text",
                    EditorAct::Find(_) => "search",
                    _ => "menu",
                };
                if theme::editor_entry(ui, glyph, label, keys, on).on_disabled_hover_text("Put the cursor on a name first").clicked() {
                    self.editor_action = Some(act);
                    ui.close();
                }
            };
            let named = word.is_some();
            if let Some(w) = &word {
                ui.label(egui::RichText::new(w).monospace().color(theme::EMBER_HI));
                ui.separator();
            }
            row(ui, named, "Go to definition", "F12  or  Ctrl+click", EditorAct::Definition);
            row(ui, named, "Show documentation", "F1", EditorAct::Docs);
            row(ui, named, "Find all references", "Shift+F12", EditorAct::References);
            row(ui, named, "Rename everywhere…", "F2", EditorAct::Rename);
            row(ui, named, "Who calls this", "", EditorAct::Callers);
            row(ui, named, "Where it is written", "", EditorAct::Implementations);
            row(ui, named, "Stop when it starts", "", EditorAct::StopInFunction);
            ui.separator();
            row(ui, true, "Format the file", "Alt+Shift+F", EditorAct::Format);
            ui.menu_button("Whitespace", |ui| {
                row(ui, true, "Trim trailing whitespace", "", EditorAct::TrimSpaces);
                row(ui, true, "Convert indent to tabs", "", EditorAct::IndentTabs);
                row(ui, true, "Convert indent to spaces", "", EditorAct::IndentSpaces);
            });
            row(ui, true, "Find in this file", "Ctrl+F", EditorAct::Find(false));
            row(ui, true, "Go to line", "Ctrl+G", EditorAct::GotoLine);
            if sharp {
                if theme::editor_entry(ui, "sparkle", "Quick fixes…", "Ctrl+.", true).clicked() {
                    self.cs_fixes(f);
                    ui.close();
                }
                for (glyph, label, keys, act) in [
                    ("open", "Peek definition", "Alt+F12", EditorAct::Peek),
                    ("open", "Symbols in this file", "Ctrl+Shift+O", EditorAct::SymbolsFile),
                    ("search", "Symbols in the project", "Ctrl+T", EditorAct::SymbolsProject),
                    ("text", "Format, then save", "", EditorAct::FormatSave),
                ] {
                    if theme::editor_entry(ui, glyph, label, keys, true).clicked() {
                        self.editor_action = Some(act);
                        ui.close();
                    }
                }
            }
            ui.separator();
            if theme::editor_entry(ui, "duplicate", "Copy", "Ctrl+C", true).clicked() {
                let st = egui::text_edit::TextEditState::load(ui.ctx(), response.id);
                if let Some(r) = st.and_then(|s| s.cursor.char_range()) {
                    let (a, b) = (r.primary.index.0.min(r.secondary.index.0), r.primary.index.0.max(r.secondary.index.0));
                    if b > a {
                        ui.ctx().copy_text(f.text.chars().skip(a).take(b - a).collect());
                    }
                }
                ui.close();
            }
        });
    }

    fn is_local(&self, f: &OpenFile, style: Style, w: &str, line: usize) -> bool {
        let (mut s, _) = ember::parse_lenient(&f.text, style);
        if style == Style::Cs {
            ember::names::cs_to_gd(&mut s);
        }
        let l = ide::locals_at(&s, line as u32);
        l.iter().any(|x| x.name == w || (style == Style::Cs && ember::names::to_snake(&x.name) == ember::names::to_snake(w)))
    }

    pub(super) fn project_refs(&self, w: &str, skip: &Path, style: Style) -> Vec<(PathBuf, u32, u32, String)> {
        let Some(root) = self.project() else { return vec![] };
        let mut files = vec![];
        fn walk(d: &Path, out: &mut Vec<PathBuf>) {
            crate::util::files::files_into(d, &crate::util::files::hidden, &|p| p.extension().is_some_and(|x| x == "gd" || x == "kn"), out)
        }
        walk(&root, &mut files);
        let mut rows = vec![];
        for p in files {
            if p == skip {
                continue;
            }
            let Ok(t) = std::fs::read_to_string(&p) else { continue };
            let st = if p.extension().is_some_and(|x| x == "kn") { ember::detect(&t) } else { Style::Gd };
            let _ = style;
            for (a, b, _) in ide::references(&t, st, w, None) {
                rows.push((p.clone(), a, b, t.split('\n').nth(a as usize).unwrap_or("").trim().to_string()));
            }
        }
        rows
    }

    pub(super) fn accept_completion(&mut self, ctx: &egui::Context, f: &mut OpenFile, id: egui::Id) {
        let Some(cp) = f.comp.take() else { return };
        let Some(it) = cp.items.get(cp.sel) else { return };
        let before = f.text.clone();
        let (insert, idx) = completed(&it.insert, f.text.chars().nth(f.cursor));
        splice(&mut f.text, cp.start, f.cursor, &insert);
        let idx = cp.start + idx;
        let mut st = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
        st.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(idx))));
        st.store(ctx, id);
        f.cursor = idx;
        ctx.memory_mut(|m| m.request_focus(id));
        if f.kind == FKind::Cs {
            self.cs_accepted(&f.path, &before, cp.sel);
        }
    }

    fn editor_keys(
        &mut self,
        ctx: &egui::Context,
        f: &mut OpenFile,
        _id: egui::Id,
        style: Style,
        code: bool,
        _acts: &mut Vec<Act>,
    ) -> bool {
        use egui::{Key, Modifiers};
        let kc = |ctx: &egui::Context, m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        if let Some(cp) = &mut f.comp {
            if kc(ctx, Modifiers::NONE, Key::ArrowDown) {
                cp.sel = (cp.sel + 1).min(cp.items.len() - 1);
                return true;
            }
            if kc(ctx, Modifiers::NONE, Key::ArrowUp) {
                cp.sel = cp.sel.saturating_sub(1);
                return true;
            }
            if kc(ctx, Modifiers::NONE, Key::Escape) {
                f.comp = None;
                f.comp_shut = Some((hash_of(&f.text), f.cursor));
                return true;
            }
            if kc(ctx, Modifiers::NONE, Key::Enter) || kc(ctx, Modifiers::NONE, Key::Tab) {
                self.comp_accept = true;
                return true;
            }
        }
        let cmd = Modifiers::COMMAND;
        let (here, _) = line_col(&f.text, f.cursor);
        if kc(ctx, Modifiers::COMMAND | Modifiers::ALT, Key::B) {
            self.toggle_bookmark(&f.path, here);
            return true;
        }
        if kc(ctx, Modifiers::COMMAND | Modifiers::SHIFT, Key::B) {
            if let Some(target) = self.next_bookmark(&f.path, here, false) {
                f.goto = Some((target, 0));
            }
            return true;
        }
        if kc(ctx, cmd, Key::B) {
            if let Some(target) = self.next_bookmark(&f.path, here, true) {
                f.goto = Some((target, 0));
            }
            return true;
        }
        if kc(ctx, cmd, Key::S) {
            self.editor_action = Some(EditorAct::Save);
            return true;
        }
        if kc(ctx, cmd, Key::F) {
            self.editor_action = Some(EditorAct::Find(false));
            return true;
        }
        if kc(ctx, cmd, Key::H) {
            self.editor_action = Some(EditorAct::Find(true));
            return true;
        }
        if kc(ctx, cmd, Key::G) {
            self.editor_action = Some(EditorAct::GotoLine);
            return true;
        }
        if kc(ctx, cmd, Key::L) {
            self.editor_action = Some(EditorAct::GotoLine);
            return true;
        }
        if kc(ctx, cmd, Key::R) {
            self.editor_action = Some(EditorAct::Find(true));
            return true;
        }
        if kc(ctx, Modifiers::NONE, Key::F3) {
            self.editor_action = Some(EditorAct::FindNext(true));
            return true;
        }
        if kc(ctx, Modifiers::SHIFT, Key::F3) {
            self.editor_action = Some(EditorAct::FindNext(false));
            return true;
        }
        if !code {
            return true;
        }
        if f.kind == FKind::Cs {
            if kc(ctx, Modifiers::ALT, Key::Enter) || kc(ctx, cmd, Key::Period) {
                self.cs_fixes(f);
                return true;
            }
            if kc(ctx, cmd, Key::Space) {
                self.cs_ask_completion(f);
                return true;
            }
            for (mods, key, act) in [
                (Modifiers::ALT, Key::F12, EditorAct::Peek),
                (cmd | Modifiers::SHIFT, Key::O, EditorAct::SymbolsFile),
                (cmd, Key::T, EditorAct::SymbolsProject),
                (cmd, Key::F12, EditorAct::Implementations),
                (cmd | Modifiers::SHIFT, Key::H, EditorAct::Callers),
            ] {
                if kc(ctx, mods, key) {
                    self.editor_action = Some(act);
                    return true;
                }
            }
            if kc(ctx, Modifiers::ALT | Modifiers::SHIFT, Key::F) {
                self.cs_format(f);
                return true;
            }
        }
        if kc(ctx, Modifiers::NONE, Key::F1) {
            self.editor_action = Some(EditorAct::Docs);
            return true;
        }
        if kc(ctx, Modifiers::NONE, Key::F12) {
            self.editor_action = Some(EditorAct::Definition);
            return true;
        }
        if kc(ctx, Modifiers::SHIFT, Key::F12) {
            self.editor_action = Some(EditorAct::References);
            return true;
        }
        if kc(ctx, Modifiers::NONE, Key::F2) {
            self.editor_action = Some(EditorAct::Rename);
            return true;
        }
        if kc(ctx, Modifiers::NONE, Key::F9) {
            self.editor_action = Some(EditorAct::Breakpoint);
            return true;
        }
        if kc(ctx, Modifiers::ALT | Modifiers::SHIFT, Key::F) {
            self.editor_action = Some(EditorAct::Format);
            return true;
        }
        if kc(ctx, cmd, Key::Space) {
            if self.request_engine_completion(&f.path, f.kind, &f.text, f.cursor, true) {
                return true;
            }
            let (l, c) = line_col(&f.text, f.cursor);
            let (start, items) = ide::complete(&f.text, style, l, c, &self.db, &self.project_classes);
            if !items.is_empty() {
                f.comp = Some(Comp { items, sel: 0, start: char_idx(&f.text, l, start), at: f.cursor });
            }
            return true;
        }
        false
    }
}

impl Engine {
    pub(super) fn bp_condition_window(&mut self, ctx: &egui::Context) {
        let Some((res, gl, mut text)) = self.bp_edit.clone() else { return };
        let mut close: bool = false;
        let mut save: bool = false;
        egui::Window::new("Breakpoint condition").collapsible(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            theme::dialog_look(ui);
            ui.label(format!("{res}  line {gl}"));
            crate::forge_ui::callout(
                ui,
                crate::forge_ui::Tone::Teal,
                "The game only stops here when this is true. Leave it empty to stop every time.",
            );
            let edit = ui.add(egui::TextEdit::singleline(&mut text).hint_text("health < 3").desired_width(320.0));
            if edit.gained_focus() || ui.memory(|m| m.focused().is_none()) {
                edit.request_focus();
            }
            ui.horizontal(|ui| {
                if theme::primary_button(ui, "", "Save", "Keep this condition").clicked() {
                    save = true;
                }
                if crate::theme::btn(ui, "Cancel").clicked() {
                    close = true;
                }
            });
            if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                save = true;
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                close = true;
            }
        });
        if save {
            if text.trim().is_empty() {
                self.bp_cond.remove(&(res, gl));
            } else {
                self.bp_cond.insert((res, gl), text.trim().to_string());
            }
            self.bp_edit = None;
        } else if close {
            self.bp_edit = None;
        } else {
            self.bp_edit = Some((res, gl, text));
        }
    }
}

impl Engine {
    pub(super) fn lint_project(&mut self) -> bool {
        self.lint_project_forced(false)
    }

    pub(super) fn lint_project_forced(&mut self, force: bool) -> bool {
        let Some(root) = self.project() else {
            self.project_diags.clear();
            self.project_lint_pending = 0;
            return false;
        };
        fn walk(d: &Path, out: &mut Vec<PathBuf>) {
            crate::util::files::files_into(
                d,
                &|n| n.starts_with('.') || n == "addons",
                &|p| p.extension().is_some_and(|x| x == "gd" || x == "kn"),
                out,
            )
        }
        let mut files: Vec<PathBuf> = vec![];
        walk(&root, &mut files);
        files.retain(|p| {
            !(p.extension().is_some_and(|x| x == "gd")
                && p.with_extension("kn").is_file()
                && std::fs::read_to_string(p).is_ok_and(|t| t.contains("# kiln-generated-from:")))
        });
        let engine_ready: bool = self.engine_lint_ready();
        let signature: u64 = self.project_signature(&files);
        if engine_ready && !force && signature == self.xf.x.lint.project_signature {
            return false;
        }
        self.project_lint_pending = 0;
        if !engine_ready {
            self.project_diags.clear();
        } else {
            self.project_diags.retain(|(path, _)| files.contains(path));
        }
        let texts: Vec<String> = files
            .iter()
            .map(|p| {
                self.open_files
                    .iter()
                    .find(|f| &f.path == p)
                    .map(|f| f.text.clone())
                    .or_else(|| std::fs::read_to_string(p).ok())
                    .unwrap_or_default()
            })
            .collect();
        let world: u64 = hash_of(&format!(
            "{:?} {}",
            self.xf.x.lint.settings_stamp,
            std::fs::read_to_string(root.join("project.godot")).unwrap_or_default()
        ));
        let scripts: Vec<super::lint_scope::Script> = files
            .iter()
            .zip(&texts)
            .map(|(p, text)| super::lint_scope::Script { res: self.res_of(p), stamp: hash_of(text), text })
            .collect();
        let again = !engine_ready || force || self.xf.x.lint.world != world;
        let before = if again { Default::default() } else { std::mem::take(&mut self.xf.x.lint.seen) };
        let (wanted, seen) = super::lint_scope::to_check(&scripts, &before);
        drop(scripts);
        if engine_ready {
            self.xf.x.lint.world = world;
            self.xf.x.lint.seen = seen;
        } else {
            self.xf.x.lint.seen.clear();
        }
        for (index, (p, text)) in files.into_iter().zip(texts).enumerate() {
            if !wanted.contains(&index) {
                continue;
            }
            if engine_ready && self.request_project_lint(&p, &text) {
                continue;
            }
            self.project_diags.retain(|(path, _)| path != &p);
            let style = if p.extension().is_some_and(|x| x == "kn") { ember::detect(&text) } else { ember::Style::Gd };
            let lint_options = super::lint_settings::options_for(Some(&root), &p);
            for d in eide::lint_with(&text, style, &self.db, &self.project_classes, &lint_options) {
                self.project_diags.push((p.clone(), d));
            }
        }
        self.template_diags(&root);
        if engine_ready {
            self.xf.x.lint.project_signature = signature;
        }
        self.project_lint_pending > 0
    }

    pub(super) fn fix_errors_first(&mut self) {
        let lines: Vec<String> =
            self.visible_log().into_iter().rev().filter(|m| m.starts_with("SCRIPT ERROR") || m.starts_with("ERROR")).take(40).collect();
        let count: usize = lines.len().clamp(1, 99);
        let first: String = lines.first().cloned().unwrap_or_else(|| "A script could not be compiled. See Problems and Output.".into());
        self.dlg = Some(Dlg::FixErrors { count, first });
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/ide_ui/save_safety_tests.rs"]
mod save_safety_tests;

fn float_hint(ctx: &egui::Context, path: &Path, add: impl FnOnce(&mut egui::Ui)) {
    let Some(at) = ctx.data(|d| d.get_temp::<egui::Pos2>(egui::Id::unique(("ide_hint_at", path)))) else { return };
    egui::Area::new(egui::Id::unique(("ide_hint", path)))
        .order(egui::Order::Foreground)
        .pivot(egui::Align2::LEFT_BOTTOM)
        .fixed_pos(at - egui::vec2(0.0, 3.0))
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.horizontal(add);
            });
        });
}

pub(super) fn naming_spot(before: &str, braces: bool) -> bool {
    let trimmed: &str = before.trim_end_matches(|c: char| c.is_alphanumeric() || c == '_');
    if trimmed.len() == before.len() || trimmed.ends_with('.') {
        return false;
    }
    let mut toks: Vec<String> = vec![];
    let mut word = String::new();
    for c in trimmed.chars() {
        if c.is_alphanumeric() || c == '_' {
            word.push(c);
            continue;
        }
        if !word.is_empty() {
            toks.push(std::mem::take(&mut word));
        }
        if !c.is_whitespace() {
            toks.push(c.to_string());
        }
    }
    if !word.is_empty() {
        toks.push(word);
    }
    let is_word = |t: &str| t.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_');
    let Some(last) = toks.last().map(String::as_str) else { return false };
    if !braces {
        if matches!(last, "var" | "const" | "func" | "class" | "signal" | "enum" | "class_name" | "for") {
            return true;
        }
        let in_params =
            toks.iter().any(|t| t == "func") && toks.iter().filter(|t| *t == "(").count() > toks.iter().filter(|t| *t == ")").count();
        return in_params && matches!(last, "(" | ",");
    }
    const NOT_TYPES: [&str; 18] = [
        "return", "new", "case", "in", "is", "as", "else", "await", "throw", "yield", "using", "goto", "out", "ref", "typeof", "nameof",
        "sizeof", "default",
    ];
    if matches!(last, "class" | "struct" | "interface" | "enum" | "namespace" | "signal" | "delegate") {
        return true;
    }
    let type_end = if last == ">" || last == "]" { toks.len() >= 2 } else { is_word(last) && !NOT_TYPES.contains(&last) };
    if !type_end {
        return false;
    }
    let mut i: usize = toks.len() - 1;
    if last == ">" || last == "]" {
        let (open, close) = if last == ">" { ("<", ">") } else { ("[", "]") };
        let mut depth: i32 = 0;
        loop {
            if toks[i] == close {
                depth += 1;
            } else if toks[i] == open {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            if i == 0 {
                return false;
            }
            i -= 1;
        }
        if i == 0 || !is_word(&toks[i - 1]) {
            return false;
        }
        i -= 1;
    }
    while i >= 2 && toks[i - 1] == "." && is_word(&toks[i - 2]) {
        i -= 2;
    }
    match i.checked_sub(1).map(|k| toks[k].as_str()) {
        None => true,
        Some(prev) => {
            matches!(
                prev,
                "(" | ","
                    | "{"
                    | ";"
                    | "]"
                    | "public"
                    | "private"
                    | "protected"
                    | "internal"
                    | "static"
                    | "const"
                    | "readonly"
                    | "override"
                    | "virtual"
                    | "partial"
                    | "async"
                    | "abstract"
                    | "sealed"
                    | "params"
                    | "this"
            )
        }
    }
}

pub(super) fn quiet_spot(before: &str, braces: bool) -> bool {
    let mut quote: Option<char> = None;
    let mut chars = before.chars().peekable();
    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                if c == '\\' {
                    chars.next();
                } else if c == q {
                    quote = None;
                }
            }
            None => match c {
                '"' | '\'' => quote = Some(c),
                '#' if !braces => return true,
                '/' if braces && chars.peek() == Some(&'/') => return true,
                _ => {}
            },
        }
    }
    quote.is_some()
}
