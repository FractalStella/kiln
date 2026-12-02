use super::*;
use crate::ember::{self, Diag, Style, ide};
use eframe::egui::{
    FontId, Rect, Stroke, pos2,
    text::{CCursor, CCursorRange, LayoutJob, TextFormat},
    vec2,
};
use std::hash::{Hash, Hasher};

pub(super) const CODE_THEMES: [&str; 3] = ["Kiln", "Calm", "High contrast"];
const CODE_COLOURS: [[Color32; 7]; 3] = [
    [
        Color32::from_rgb(240, 140, 90),
        Color32::from_rgb(110, 175, 240),
        Color32::from_rgb(150, 205, 120),
        Color32::from_rgb(220, 180, 110),
        Color32::from_rgb(120, 108, 100),
        Color32::from_rgb(235, 220, 170),
        Color32::from_rgb(190, 150, 230),
    ],
    [
        Color32::from_rgb(200, 160, 220),
        Color32::from_rgb(130, 190, 200),
        Color32::from_rgb(170, 200, 150),
        Color32::from_rgb(210, 190, 150),
        Color32::from_rgb(110, 115, 120),
        Color32::from_rgb(210, 210, 200),
        Color32::from_rgb(160, 170, 220),
    ],
    [
        Color32::from_rgb(255, 170, 60),
        Color32::from_rgb(90, 200, 255),
        Color32::from_rgb(140, 240, 110),
        Color32::from_rgb(255, 220, 90),
        Color32::from_rgb(170, 160, 150),
        Color32::from_rgb(255, 255, 255),
        Color32::from_rgb(230, 140, 255),
    ],
];
pub(super) static CODE_THEME: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub(super) fn hash_of(s: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}
pub(super) fn kind_of_path(p: &Path) -> FKind {
    match p.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "gd" => FKind::Gd,
        "kn" => FKind::Kn,
        "cs" => FKind::Cs,
        _ => FKind::Plain,
    }
}

pub(super) fn char_idx(text: &str, line: usize, col: usize) -> usize {
    let mut idx = 0;
    for (i, l) in text.split('\n').enumerate() {
        if i == line {
            return idx + col.min(l.chars().count());
        }
        idx += l.chars().count() + 1;
    }
    text.chars().count()
}
pub(super) fn line_col(text: &str, idx: usize) -> (usize, usize) {
    let (mut line, mut col) = (0, 0);
    for (i, c) in text.chars().enumerate() {
        if i == idx {
            break;
        }
        if c == '\n' {
            line += 1;
            col = 0;
        } else {
            col += 1;
        }
    }
    (line, col)
}
pub(super) fn splice(text: &mut String, a: usize, b: usize, ins: &str) {
    let bi = |i: usize| text.char_indices().nth(i).map(|x| x.0).unwrap_or(text.len());
    let (x, y) = (bi(a), bi(b));
    text.replace_range(x..y, ins);
}
fn line_range(text: &str, line: usize) -> (usize, usize) {
    let mut idx = 0;
    for (i, l) in text.split('\n').enumerate() {
        let n = l.chars().count();
        if i == line {
            return (idx, idx + n);
        }
        idx += n + 1;
    }
    (idx, idx)
}

pub(super) fn highlight_as(text: &str, style: Style, plain: bool, font: FontId, real_cs: bool) -> LayoutJob {
    let mut job = LayoutJob::default();
    let cs: Vec<char> = text.chars().collect();
    let n = cs.len();
    let mut i = 0;
    const REAL_CS: &[&str] = &[
        "abstract",
        "as",
        "async",
        "await",
        "base",
        "bool",
        "break",
        "byte",
        "case",
        "catch",
        "char",
        "checked",
        "class",
        "const",
        "continue",
        "decimal",
        "default",
        "delegate",
        "do",
        "double",
        "else",
        "enum",
        "event",
        "explicit",
        "extern",
        "false",
        "finally",
        "fixed",
        "float",
        "for",
        "foreach",
        "get",
        "goto",
        "if",
        "implicit",
        "in",
        "init",
        "int",
        "interface",
        "internal",
        "is",
        "lock",
        "long",
        "nameof",
        "namespace",
        "new",
        "null",
        "object",
        "operator",
        "out",
        "override",
        "params",
        "partial",
        "private",
        "protected",
        "public",
        "readonly",
        "record",
        "ref",
        "required",
        "return",
        "sbyte",
        "sealed",
        "set",
        "short",
        "sizeof",
        "stackalloc",
        "static",
        "string",
        "struct",
        "switch",
        "this",
        "throw",
        "true",
        "try",
        "typeof",
        "uint",
        "ulong",
        "unchecked",
        "unsafe",
        "ushort",
        "using",
        "value",
        "var",
        "virtual",
        "void",
        "volatile",
        "when",
        "where",
        "while",
        "with",
        "yield",
    ];
    let kw: &[&str] = if style == Style::Gd {
        ide::KEYWORDS_GD
    } else if real_cs {
        REAL_CS
    } else {
        ide::KEYWORDS_CS
    };
    let [col_kw, col_ty, col_str, col_num, col_cm, col_fn, col_an] =
        CODE_COLOURS[(CODE_THEME.load(std::sync::atomic::Ordering::Relaxed) as usize).min(CODE_COLOURS.len() - 1)];
    let mut push = |s: &str, c: Color32| {
        job.append(s, 0.0, TextFormat { font_id: font.clone(), color: c, ..Default::default() });
    };
    while i < n {
        let c = cs[i];
        let s0 = i;
        if !plain && ((style == Style::Gd && c == '#') || (style == Style::Cs && c == '/' && i + 1 < n && cs[i + 1] == '/')) {
            while i < n && cs[i] != '\n' {
                i += 1;
            }
            push(&cs[s0..i].iter().collect::<String>(), col_cm);
        } else if !plain && style == Style::Cs && c == '/' && i + 1 < n && cs[i + 1] == '*' {
            i += 2;
            while i + 1 < n && !(cs[i] == '*' && cs[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(n);
            push(&cs[s0..i].iter().collect::<String>(), col_cm);
        } else if !plain && (c == '"' || c == '\'') {
            let q = c;
            i += 1;
            while i < n && cs[i] != q && cs[i] != '\n' {
                if cs[i] == '\\' {
                    i += 1;
                }
                i += 1;
            }
            i = (i + 1).min(n);
            push(&cs[s0..i].iter().collect::<String>(), col_str);
        } else if !plain && c.is_ascii_digit() {
            while i < n && (cs[i].is_ascii_alphanumeric() || cs[i] == '.' || cs[i] == '_') {
                i += 1;
            }
            push(&cs[s0..i].iter().collect::<String>(), col_num);
        } else if !plain && (c == '@' || c == '$') {
            i += 1;
            while i < n && (cs[i].is_alphanumeric() || matches!(cs[i], '_' | '/')) {
                i += 1;
            }
            push(&cs[s0..i].iter().collect::<String>(), col_an);
        } else if !plain && (c.is_alphabetic() || c == '_') {
            while i < n && (cs[i].is_alphanumeric() || cs[i] == '_') {
                i += 1;
            }
            let w: String = cs[s0..i].iter().collect();
            let mut j = i;
            while j < n && cs[j] == ' ' {
                j += 1;
            }
            let call = j < n && cs[j] == '(';
            push(
                &w,
                if kw.contains(&w.as_str()) {
                    col_kw
                } else if crate::ember::names::is_type(&w) {
                    col_ty
                } else if call {
                    col_fn
                } else {
                    theme::BONE
                },
            );
        } else {
            i += 1;
            while i < n && !(cs[i].is_alphanumeric() || matches!(cs[i], '_' | '#' | '"' | '\'' | '@' | '$' | '/')) {
                i += 1;
            }
            push(&cs[s0..i].iter().collect::<String>(), theme::BONE2);
        }
    }
    job
}

fn zig(p: &egui::Painter, a: egui::Pos2, b: egui::Pos2, c: Color32) {
    let mut pts = vec![];
    let mut x = a.x;
    let mut up = false;
    while x < b.x {
        pts.push(pos2(x, a.y + if up { 0.0 } else { 2.0 }));
        x += 2.0;
        up = !up;
    }
    pts.push(pos2(b.x, a.y));
    if pts.len() > 1 {
        p.add(egui::Shape::line(pts, Stroke::new(1.0, c)));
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
                        crate::engine_command::engine_command(bin)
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

fn completed(insert: &str, next: Option<char>) -> (String, usize) {
    let n = insert.chars().count();
    match insert.strip_suffix('(') {
        Some(name) if next == Some('(') => (name.to_string(), n - 1),
        Some(_) if next.is_none_or(|c| c.is_whitespace() || matches!(c, ')' | ']' | '}' | ',' | ';' | ':' | '.')) => {
            (format!("{insert})"), n)
        }
        _ => (insert.to_string(), n),
    }
}

fn empty_pair(text: &str, at: usize) -> bool {
    if at == 0 {
        return false;
    }
    let mut around = text.chars().skip(at - 1);
    matches!(
        (around.next(), around.next()),
        (Some('('), Some(')')) | (Some('['), Some(']')) | (Some('{'), Some('}')) | (Some('"'), Some('"')) | (Some('\''), Some('\''))
    )
}

#[cfg(test)]
pub(super) fn highlight(text: &str, style: Style, plain: bool, font: FontId) -> LayoutJob {
    highlight_as(text, style, plain, font, false)
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/engine/ide_ui/typing_tests.rs"]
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
            goto: None,
            find: None,
            outline: false,
            cursor: 0,
            hover: (0, 0, None),
            check_msg: None,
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

    /// Writes the file; for Ember scripts also writes the generated GDScript next to it.
    pub(super) fn save_open_file(&mut self, f: &mut OpenFile) {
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
        if let Err(e) = crate::project::write_bytes_atomic(&target, f.text.as_bytes()) {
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
        if crate::util::save_file(&p, t).is_err() {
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
            crate::util::files_into(d, &crate::util::hidden, &|p| p.extension().is_some_and(|x| x == "gd"), out)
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
            crate::util::files_into(d, &crate::util::hidden, &|p| p.extension().is_some_and(|x| x == "kn"), out)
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

    pub(super) fn scan_project_classes(&mut self) {
        let Some(root) = self.project() else { return };
        let mut classes: Vec<String> = vec![];
        let mut parents = HashMap::new();
        fn walk(d: &Path, out: &mut Vec<PathBuf>) {
            crate::util::files_into(d, &crate::util::hidden, &|p| p.extension().is_some_and(|x| x == "gd"), out)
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
            crate::util::files_into(&root, &crate::util::hidden, &|p| p.extension().is_some_and(|x| x == "gd" || x == "kn"), &mut files);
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
                        .size(12.0)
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
                let lint_options = super::lint_settings::options_for(self.project().as_deref(), &f.path);
                f.diags = ide::lint_with(&f.text, style, &self.db, &self.project_classes, &lint_options);
                if let Some(project) = self.project() {
                    f.diags.extend(super::engine_lint::kiln_extra_diags(&project, &f.path, &f.text));
                }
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
                ui.label(egui::RichText::new(badge).color(theme::EMBER_HI).size(12.0));
                let unsaved = f.text != f.saved;
                let save = egui::RichText::new(if unsaved { "Save •" } else { "Save" }).color(if unsaved { theme::WARN } else { theme::BONE });
                if ui.add(egui::Button::new(save).frame_when_inactive(unsaved)).on_hover_text("Ctrl+S").clicked() {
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
                    ui.label(egui::RichText::new(status).color(theme::BONE3).size(12.0));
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
                if theme::quiet_button(ui, "Outline", "Show the symbols of this script").clicked() {
                    do_outline = true;
                }
                if code && !cs {
                    let chosen: (usize, usize) = egui::text_edit::TextEditState::load(&ctx, egui::Id::new(("ide_edit", &f.path)))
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
                    .size(12.0),
                );
            });
        });
        if do_save {
            self.save_open_file(f);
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
            f.find = Some(FindBar { q: String::new(), repl: String::new(), replace: false, case: false, focus: true });
        }
        if do_goline {
            acts.push(Act::Dlg(Dlg::GotoLine(String::new())));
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
        // find bar
        let mut find_next: Option<bool> = ui.ctx().data_mut(|d| d.remove_temp::<bool>(egui::Id::new("kiln_find_step")));
        let mut replace_one = false;
        let mut replace_all = false;
        let mut close_find = false;
        if let Some(fb) = &mut f.find {
            egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 2)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let r = ui.add(egui::TextEdit::singleline(&mut fb.q).hint_text("Find").desired_width(180.0));
                    if fb.focus {
                        r.request_focus();
                        fb.focus = false;
                    }
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        find_next = Some(!ui.input(|i| i.modifiers.shift));
                        r.request_focus();
                    }
                    if fb.replace {
                        ui.add(egui::TextEdit::singleline(&mut fb.repl).hint_text("Replace").desired_width(160.0));
                    }
                    crate::forge_ui::toggle(ui, &mut fb.case, "Aa", "");
                    if ui.button("↑").clicked() {
                        find_next = Some(false);
                    }
                    if ui.button("↓").clicked() {
                        find_next = Some(true);
                    }
                    if ui.button(if fb.replace { "Hide replace" } else { "Replace…" }).clicked() {
                        fb.replace = !fb.replace;
                    }
                    if fb.replace {
                        if ui.button("Replace").clicked() {
                            replace_one = true;
                        }
                        if ui.button("All").clicked() {
                            replace_all = true;
                        }
                    }
                    let n = if fb.q.is_empty() {
                        0
                    } else if fb.case {
                        f.text.matches(&fb.q).count()
                    } else {
                        f.text.to_lowercase().matches(&fb.q.to_lowercase()).count()
                    };
                    ui.label(egui::RichText::new(format!("{n} found")).color(theme::BONE3).size(12.0));
                    if ui.button("x").clicked() {
                        close_find = true;
                    }
                });
            });
        }
        if let Some(fb) = f.find.clone() {
            if !fb.q.is_empty() {
                let hay = if fb.case { f.text.clone() } else { f.text.to_lowercase() };
                let nd = if fb.case { fb.q.clone() } else { fb.q.to_lowercase() };
                let nl = nd.chars().count();
                let positions: Vec<usize> = hay.match_indices(&nd).map(|(b, _)| hay[..b].chars().count()).collect();
                if let Some(fwd) = find_next {
                    if !positions.is_empty() {
                        let cur = f.cursor;
                        let pick = if fwd {
                            positions
                                .iter()
                                .find(|p| {
                                    **p >= cur + if f.cursor > 0 { 0 } else { 0 }
                                        && **p > cur.saturating_sub(0).min(usize::MAX).saturating_sub(if cur == 0 { 1 } else { 0 })
                                })
                                .or(positions.first())
                        } else {
                            positions.iter().rev().find(|p| **p + nl <= cur.saturating_sub(1)).or(positions.last())
                        };
                        if let Some(p) = pick {
                            let (l, c) = line_col(&f.text, *p);
                            f.goto = Some((l, c));
                            self.pending_sel = Some((*p, *p + nl));
                        }
                    }
                }
                if replace_one {
                    if let Some(p) = positions.iter().find(|p| **p >= f.cursor.saturating_sub(nl)) {
                        splice(&mut f.text, *p, *p + nl, &fb.repl);
                    }
                }
                if replace_all {
                    for p in positions.iter().rev() {
                        splice(&mut f.text, *p, *p + nl, &fb.repl);
                    }
                }
            }
        }
        if close_find {
            f.find = None;
        }
        let selecting = egui::text_edit::TextEditState::load(&ctx, egui::Id::new(("ide_edit", &f.path)))
            .and_then(|s| s.cursor.char_range())
            .is_some_and(|r| r.primary.index.0 != r.secondary.index.0);
        if cs
            && !selecting
            && ctx.memory(|m| m.has_focus(egui::Id::new(("ide_edit", &f.path))))
            && let Some(hint) = self.cs_signature(f)
        {
            float_hint(&ctx, &f.path, |ui| {
                ui.label(egui::RichText::new(hint.replace('\n', "    ")).monospace().size(12.0).color(theme::EMBER_HI));
            });
        }
        if code && !cs && !selecting && ctx.memory(|m| m.has_focus(egui::Id::new(("ide_edit", &f.path)))) {
            let (l, c) = line_col(&f.text, f.cursor);
            let key = egui::Id::new(("sig", &f.path));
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
                    ui.label(egui::RichText::new(format!("{}(", sg.name)).monospace().size(12.0).color(theme::BONE2));
                    for (i, p) in sg.params.iter().enumerate() {
                        if i > 0 {
                            ui.label(egui::RichText::new(", ").monospace().size(12.0).color(theme::BONE3));
                        }
                        ui.label(egui::RichText::new(p).monospace().size(12.0).strong().color(if i == sg.active {
                            theme::EMBER_HI
                        } else {
                            theme::BONE3
                        }));
                    }
                    ui.label(
                        egui::RichText::new(format!("){}", if sg.ret.is_empty() { String::new() } else { format!(" -> {}", sg.ret) }))
                            .monospace()
                            .size(12.0)
                            .color(theme::BONE2),
                    );
                });
            }
        }
        // editor
        let id = egui::Id::new(("ide_edit", &f.path));
        let focused = ctx.memory(|m| m.has_focus(id));
        let prefs: super::editor_prefs::EditorPrefs = self.xf.x.ep.prefs.clone();
        CODE_THEME.store(prefs.code_theme, std::sync::atomic::Ordering::Relaxed);
        super::code_extras::undo_steps(&ctx, id, prefs.undo_pause);
        let before_text: Option<String> = (self.xf.x.code.folds.get(&f.path).is_some_and(|s| !s.is_empty())
            || self.xf.x.code.bookmarks.get(&f.path).is_some_and(|s| !s.is_empty()))
        .then(|| f.text.clone());
        if focused && code {
            self.multi_caret_keys(&ctx, f, id);
        }
        if focused {
            self.editor_keys(&ctx, f, id, style, code, acts);
        }
        let before_cursor: usize = f.cursor;
        let folds: std::collections::BTreeSet<usize> = self.xf.x.code.folds.get(&f.path).cloned().unwrap_or_default();
        let hidden: std::collections::BTreeSet<usize> =
            if folds.is_empty() { Default::default() } else { super::code_extras::hidden_lines(&f.text, &folds) };
        let marks: std::collections::BTreeSet<usize> = self.xf.x.code.bookmarks.get(&f.path).cloned().unwrap_or_default();
        let font = FontId::monospace(ui.ctx().data(|d| d.get_temp::<f32>(egui::Id::new("ep_code_font"))).unwrap_or(13.5));
        let plain = !code;
        let fcl = font.clone();
        let folded = folds.clone();
        let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap: f32| {
            let mut job = highlight_as(buf.as_str(), if shader { Style::Cs } else { style }, plain && !shader, fcl.clone(), cs);
            if !folded.is_empty() {
                super::code_extras::hide_lines(&mut job, &super::code_extras::hidden_lines(buf.as_str(), &folded));
            }
            job.wrap.max_width = wrap;
            ui.ctx().fonts_mut(|fo| fo.layout_job(job))
        };
        let mut gutter_click: Option<u32> = None;
        let mut gutter_rclick: Option<u32> = None;
        let mut def_req: Option<usize> = None;
        let outline_w = if f.outline { 200.0 } else { 0.0 };
        let syms = if f.outline && code { Some(super::code_extras::symbols_of(&f.text, style, cs)) } else { None };
        let avail = ui.available_size_before_wrap();
        let mut jump: Option<u32> = None;
        let list_w: f32 =
            if self.xf.x.code.scripts_open && code { 192.0 } else { 0.0 } + if shader && self.xf.x.preview.code_open { 244.0 } else { 0.0 };
        let map_w: f32 = if prefs.minimap && code { 70.0 } else { 0.0 };
        let mut fold_click: Option<u32> = None;
        ui.horizontal_top(|ui| {
            if self.xf.x.code.scripts_open && code {
                let current: PathBuf = f.path.clone();
                self.script_list(ui, &current, (avail.y - 12.0).max(80.0), acts);
            }
            let sideways: bool = !prefs.wrap_lines;
            egui::ScrollArea::new([sideways, true])
                .id_salt(("ide_scroll", &f.path))
                .auto_shrink([false, false])
                .max_width((avail.x - outline_w - list_w - map_w).max(100.0))
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        let gx = ui.cursor().left();
                        ui.add_space(60.0);
                        let mut te = egui::TextEdit::multiline(&mut f.text)
                            .id(id)
                            .font(egui::TextStyle::Monospace)
                            .layouter(&mut layouter)
                            .desired_width(if sideways { f32::INFINITY } else { ui.available_width() })
                            .desired_rows(((avail.y - 60.0) / 17.0).max(8.0) as usize)
                            .lock_focus(true)
                            .frame(egui::Frame::NONE);
                        if let Some((a, b)) = self.pending_sel.take() {
                            let mut st = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
                            st.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(a), CCursor::new(b))));
                            st.store(&ctx, id);
                            ctx.memory_mut(|m| m.request_focus(id));
                            te = te.id(id);
                        }
                        let out = te.show(ui);
                        let top = out.galley_pos;
                        let galley = out.galley.clone();
                        if let (Some(drop), Some(pointer)) = (out.response.dnd_release_payload::<super::types::NodeDrop>(), ui.input(|i| i.pointer.interact_pos())) {
                            let declare = ui.input(|i| i.modifiers.command);
                            let text = super::types::node_drop_text(&drop, &f.path, declare);
                            let at = galley.cursor_from_pos(pointer - top).index.0;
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
                        let painter = ui.painter();
                        if let Some(moved) =
                            super::code_extras::drag_text(&ctx, id, &out.response, &galley, top, &mut f.text, out.cursor_range)
                        {
                            f.cursor = moved;
                        } else if let Some(r) = out.cursor_range {
                            f.cursor = r.primary.index.0;
                        }
                        if let Some((l, c)) = f.goto.take() {
                            let idx = char_idx(&f.text, l, c);
                            let rc = galley.pos_from_cursor(CCursor::new(idx));
                            let target = Rect::from_min_size(top + rc.min.to_vec2(), vec2(10.0, 24.0));
                            ui.scroll_to_rect(target.expand2(vec2(0.0, 60.0)), Some(egui::Align::Center));
                            let mut st = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
                            if self.pending_sel.is_none() {
                                st.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(idx))));
                                st.store(&ctx, id);
                                f.cursor = idx;
                            }
                        }
                        // gutter
                        let mut line = 0u32;
                        let bps = self.breakpoints.get(&f.path).cloned().unwrap_or_default();
                        let exec = self.exec.as_ref().filter(|e| e.0 == f.path).map(|e| e.1);
                        let gutter = Rect::from_min_max(pos2(gx, out.response.rect.top()), pos2(gx + 60.0, out.response.rect.bottom()));
                        let (cur_line, _) = line_col(&f.text, f.cursor);
                        let source_lines: Vec<&str> = f.text.split('\n').collect();
                        let mut line_start: bool = true;
                        for row in &galley.rows {
                            let y = top.y + row.pos.y;
                            let r = Rect::from_min_size(pos2(gx, y), vec2(56.0, row.height()));
                            if hidden.contains(&(line as usize)) {
                                if row.ends_with_newline {
                                    line += 1;
                                    line_start = true;
                                }
                                continue;
                            }
                            if line_start {
                                let at = line as usize;
                                if marks.contains(&at) {
                                    painter.rect_filled(
                                        Rect::from_min_size(pos2(gx, y + 2.0), vec2(3.0, (row.height() - 4.0).max(2.0))),
                                        1.0,
                                        Color32::from_rgb(96, 170, 240),
                                    );
                                }
                                if code
                                    && (folds.contains(&at)
                                        || (ui.rect_contains_pointer(gutter) && super::code_extras::block_end(&source_lines, at).is_some()))
                                {
                                    let mark = if folds.contains(&at) { "▸" } else { "▾" };
                                    painter.text(
                                        pos2(gx + 57.0, y + row.height() * 0.5),
                                        egui::Align2::CENTER_CENTER,
                                        mark,
                                        FontId::monospace(11.0),
                                        if folds.contains(&at) { theme::EMBER_HI } else { theme::BONE3 },
                                    );
                                }
                            }
                            let numbered: bool = line_start && prefs.line_numbers;
                            line_start = row.ends_with_newline;
                            if line as usize == cur_line && focused {
                                painter.rect_filled(
                                    Rect::from_min_size(pos2(gx + 56.0, y), vec2(2000.0, row.height())),
                                    0.0,
                                    Color32::from_white_alpha(8),
                                );
                            }
                            if exec == Some(line) {
                                painter.rect_filled(
                                    Rect::from_min_size(pos2(gx, y), vec2(2400.0, row.height())),
                                    0.0,
                                    theme::EMBER.gamma_multiply(0.22),
                                );
                            }
                            let mid = pos2(gx + 9.0, y + row.height() * 0.5);
                            if bps.contains(&line) {
                                let conditional: bool = self
                                    .bp_target(f, line)
                                    .is_some_and(|(res, gl)| self.bp_cond.get(&(res, gl)).is_some_and(|c| !c.trim().is_empty()));
                                painter.circle_filled(
                                    mid,
                                    5.0,
                                    if conditional { Color32::from_rgb(235, 165, 50) } else { Color32::from_rgb(225, 70, 60) },
                                );
                            }
                            if exec == Some(line) {
                                painter.add(egui::Shape::convex_polygon(
                                    vec![mid + vec2(-3.0, -4.5), mid + vec2(4.5, 0.0), mid + vec2(-3.0, 4.5)],
                                    if bps.contains(&line) { Color32::WHITE } else { theme::EMBER_HI },
                                    Stroke::NONE,
                                ));
                            }
                            if let Some(d) = f.diags.iter().filter(|d| d.line == line).max_by_key(|d| !d.warn) {
                                painter.circle_filled(
                                    pos2(gx + 22.0, y + row.height() * 0.5),
                                    3.0,
                                    if d.warn { crate::theme::WARN } else { crate::theme::DANGER },
                                );
                            }
                            if numbered {
                                painter.text(
                                    pos2(gx + 50.0, y + row.height() * 0.5),
                                    egui::Align2::RIGHT_CENTER,
                                    (line + 1).to_string(),
                                    FontId::monospace(12.0),
                                    if line as usize == cur_line { theme::BONE } else { theme::BONE3 },
                                );
                            }
                            let _ = r;
                            if row.ends_with_newline || true {
                                if row.ends_with_newline {
                                    line += 1;
                                }
                            }
                        }
                        let gr = ui.interact(gutter, id.with("gutter"), egui::Sense::click());
                        if gr.secondary_clicked() {
                            if let Some(p) = gr.interact_pointer_pos() {
                                let mut l = 0u32;
                                for row in &galley.rows {
                                    let y = top.y + row.pos.y;
                                    if p.y >= y && p.y < y + row.height() {
                                        gutter_rclick = Some(l);
                                        break;
                                    }
                                    if row.ends_with_newline {
                                        l += 1;
                                    }
                                }
                            }
                        }
                        if gr.clicked() {
                            if let Some(p) = gr.interact_pointer_pos() {
                                let mut l = 0u32;
                                for row in &galley.rows {
                                    let y = top.y + row.pos.y;
                                    if p.y >= y && p.y < y + row.height() && !hidden.contains(&(l as usize)) {
                                        if p.x > gx + 52.0 && super::code_extras::block_end(&source_lines, l as usize).is_some() {
                                            fold_click = Some(l);
                                        } else {
                                            gutter_click = Some(l);
                                        }
                                        break;
                                    }
                                    if row.ends_with_newline {
                                        l += 1;
                                    }
                                }
                            }
                        }
                        // squiggles
                        if !self.xf.x.code.carets.is_empty() && self.xf.x.code.carets_for == f.path {
                            for caret in &self.xf.x.code.carets {
                                let rc = galley.pos_from_cursor(CCursor::new(*caret));
                                painter.line_segment(
                                    [top + rc.left_top().to_vec2(), top + rc.left_bottom().to_vec2()],
                                    Stroke::new(1.5, theme::EMBER_HI),
                                );
                            }
                        }
                        if out.response.clicked() {
                            if ui.input(|i| i.modifiers.alt) {
                                if self.xf.x.code.carets_for != f.path {
                                    self.xf.x.code.carets.clear();
                                    self.xf.x.code.carets_for = f.path.clone();
                                }
                                if before_cursor != f.cursor {
                                    self.xf.x.code.carets.push(before_cursor);
                                }
                            } else {
                                self.xf.x.code.carets.clear();
                            }
                        }
                        for d in f.diags.iter().filter(|d| !hidden.contains(&(d.line as usize))) {
                            let a = char_idx(&f.text, d.line as usize, d.col as usize);
                            let b = char_idx(&f.text, d.line as usize, d.end.max(d.col + 1) as usize);
                            let (ra, rb) = (galley.pos_from_cursor(CCursor::new(a)), galley.pos_from_cursor(CCursor::new(b)));
                            if (ra.min.y - rb.min.y).abs() < 1.0 {
                                zig(
                                    painter,
                                    top + vec2(ra.min.x, ra.max.y - 1.0),
                                    top + vec2(rb.min.x.max(ra.min.x + 6.0), ra.max.y - 1.0),
                                    if d.warn { crate::theme::WARN } else { crate::theme::DANGER },
                                );
                            }
                        }
                        {
                            let mut lens: std::collections::BTreeMap<u32, &crate::ember::Diag> = std::collections::BTreeMap::new();
                            for d in f.diags.iter().filter(|d| !hidden.contains(&(d.line as usize))) {
                                let keep = lens.get(&d.line).is_none_or(|old| old.warn && !d.warn);
                                if keep {
                                    lens.insert(d.line, d);
                                }
                            }
                            let lens_font = egui::FontId::proportional(12.0);
                            for (line, d) in lens {
                                let end = char_idx(&f.text, line as usize, usize::MAX);
                                let at = galley.pos_from_cursor(CCursor::new(end));
                                let x = top.x + at.max.x + 24.0;
                                let room = painter.clip_rect().right() - x - 8.0;
                                if room < 60.0 {
                                    continue;
                                }
                                let ink = if d.warn { crate::theme::WARN } else { crate::theme::DANGER };
                                let first: String = d.msg.lines().next().unwrap_or("").to_string();
                                let shown = crate::theme::elide(painter, &first, &lens_font, room, false);
                                let y = top.y + (at.min.y + at.max.y) * 0.5;
                                let band = Rect::from_min_max(pos2(x - 8.0, top.y + at.min.y + 1.0), pos2(x + room.min(painter.layout_no_wrap(shown.clone(), lens_font.clone(), ink).size().x + 8.0), top.y + at.max.y - 1.0));
                                painter.rect_filled(band, 3.0, ink.gamma_multiply(0.10));
                                painter.text(pos2(x, y), egui::Align2::LEFT_CENTER, shown, lens_font.clone(), ink.gamma_multiply(0.85));
                            }
                        }
                        if prefs.spell_check && code {
                            for (a, b) in super::code_extras::spelling_marks(&ctx, &f.text, style) {
                                let (ra, rb) = (galley.pos_from_cursor(CCursor::new(a)), galley.pos_from_cursor(CCursor::new(b)));
                                let (la, _) = line_col(&f.text, a);
                                if (ra.min.y - rb.min.y).abs() < 1.0 && !hidden.contains(&la) {
                                    zig(painter, top + vec2(ra.min.x, ra.max.y - 1.0), top + vec2(rb.min.x, ra.max.y - 1.0), theme::TEAL);
                                }
                            }
                        }
                        if focused && code {
                            if let Some((a, b)) = super::brackets::matching(&f.text, style, f.cursor) {
                                for at in [a, b] {
                                    let (start, end) =
                                        (galley.pos_from_cursor(CCursor::new(at)), galley.pos_from_cursor(CCursor::new(at + 1)));
                                    let cell = Rect::from_min_max(
                                        top + start.min.to_vec2(),
                                        pos2(top.x + end.min.x.max(start.min.x + 6.0), top.y + start.max.y),
                                    );
                                    painter.rect_filled(cell, 2.0, theme::EMBER.gamma_multiply(0.28));
                                    painter.rect_stroke(
                                        cell,
                                        2.0,
                                        Stroke::new(1.0, theme::EMBER.gamma_multiply(0.7)),
                                        egui::StrokeKind::Inside,
                                    );
                                }
                            }
                        }
                        // hover and ctrl+click
                        if out.response.hovered() {
                            if let Some(pp) = ui.input(|i| i.pointer.hover_pos()) {
                                let c = galley.cursor_from_pos(pp - top);
                                let idx = c.index.0;
                                let (hl, hc) = line_col(&f.text, idx);
                                let mut tip: Vec<String> = f
                                    .diags
                                    .iter()
                                    .filter(|d| d.line as usize == hl && (d.col as usize) <= hc && hc <= d.end.max(d.col + 1) as usize)
                                    .map(|d| d.display())
                                    .collect();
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
                                            (Some(a), Some(b)) => Some(format!(
                                                "{a}\n\u{1}\n{b}{}",
                                                more.map(|m| format!("\n\u{1}\n{m}")).unwrap_or_default()
                                            )),
                                            (Some(a), None) => Some(a),
                                            (None, Some(b)) => {
                                                Some(format!("\u{2}{b}{}", more.map(|m| format!("\n\u{1}\n{m}")).unwrap_or_default()))
                                            }
                                            (None, None) => None,
                                        };
                                        f.hover = (hash_of(&f.text), idx, text);
                                    }
                                    if let Some(h) = &f.hover.2 {
                                        tip.push(h.clone());
                                    }
                                    if self.request_engine_lookup(
                                        &f.path,
                                        f.kind,
                                        &f.text,
                                        idx,
                                        super::engine_complete::LookupPurpose::Hover,
                                    ) {
                                        if let Some(info) = self.engine_hover_info(&f.path, hash_of(&f.text), idx) {
                                            tip.push(info);
                                        }
                                    }
                                }
                                if !tip.is_empty() {
                                    egui::Tooltip::always_open(ctx.clone(), ui.layer_id(), id.with("tip"), egui::PopupAnchor::Pointer)
                                        .show(|ui| {
                                            ui.set_max_width(420.0);
                                            for t in &tip {
                                                let mut parts = t.split("\n\u{1}\n");
                                                let first = parts.next().unwrap_or("");
                                                if !first.starts_with('\u{2}') {
                                                    ui.label(egui::RichText::new(first).monospace().size(12.0));
                                                } else {
                                                    ui.label(egui::RichText::new(first.trim_start_matches('\u{2}')).size(12.0));
                                                }
                                                for (i, extra) in parts.enumerate() {
                                                    ui.label(
                                                        egui::RichText::new(extra)
                                                            .size(if i == 0 { 12.0 } else { 11.0 })
                                                            .color(if i == 0 { theme::BONE } else { theme::BONE3 }),
                                                    );
                                                }
                                            }
                                        });
                                }
                                if code && ui.input(|i| i.modifiers.command && i.pointer.primary_clicked()) {
                                    def_req = Some(idx);
                                }
                                if code && ui.input(|i| i.pointer.secondary_pressed()) {
                                    f.cursor = idx;
                                    let mut st = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
                                    if st.cursor.char_range().is_none_or(|r| r.primary.index.0 == r.secondary.index.0) {
                                        st.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(idx))));
                                        st.store(&ctx, id);
                                    }
                                }
                            }
                        }
                        if code {
                            self.symbol_menu(&out.response, f);
                        }
                        {
                            let at = galley.pos_from_cursor(CCursor::new(f.cursor));
                            let spot = top + at.left_top().to_vec2();
                            ctx.data_mut(|d| d.insert_temp(egui::Id::new(("ide_hint_at", &f.path)), spot));
                        }
                        // completion popup
                        if out.response.changed() && focused && cs {
                            self.cs_typed(f);
                        }
                        if out.response.changed() && focused && code && !cs {
                            let (l, c) = line_col(&f.text, f.cursor);
                            let before: String = f.text.split('\n').nth(l).unwrap_or("").chars().take(c).collect();
                            let trig = before.chars().last().is_some_and(|ch| ch.is_alphanumeric() || ch == '_' || ch == '.')
                                && !quiet_spot(&before, style == ember::Style::Cs);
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
                        if f.comp.as_ref().is_some_and(|c| c.at != f.cursor && !out.response.changed()) {
                            f.comp = None;
                        }
                        if let Some(cp) = &mut f.comp {
                            let rc = galley.pos_from_cursor(CCursor::new(f.cursor));
                            let at = top + rc.left_bottom().to_vec2() + vec2(0.0, 2.0);
                            let mut chosen: Option<usize> = None;
                            egui::Area::new(id.with("comp")).order(egui::Order::Foreground).fixed_pos(at).show(&ctx, |ui| {
                                egui::Frame::popup(ui.style()).show(ui, |ui| {
                                    ui.set_min_width(280.0);
                                    let from = cp.sel.saturating_sub(5);
                                    for (k, it) in cp.items.iter().enumerate().skip(from).take(10) {
                                        let col = match it.kind {
                                            'f' | 'm' => Color32::from_rgb(235, 220, 170),
                                            'p' | 'v' => theme::BONE,
                                            's' => Color32::from_rgb(190, 150, 230),
                                            't' => Color32::from_rgb(110, 175, 240),
                                            'k' => Color32::from_rgb(240, 140, 90),
                                            _ => theme::BONE2,
                                        };
                                        let r = ui.selectable_label(
                                            k == cp.sel,
                                            egui::RichText::new(format!("{}  {}", it.kind, it.label)).monospace().color(col),
                                        );
                                        if r.clicked() {
                                            chosen = Some(k);
                                        }
                                    }
                                    if let Some(it) = cp.items.get(cp.sel) {
                                        ui.separator();
                                        ui.label(egui::RichText::new(&it.detail).size(12.0).color(theme::BONE3));
                                    }
                                });
                            });
                            if let Some(k) = chosen {
                                cp.sel = k;
                                self.comp_accept = true;
                            }
                        }
                    });
                });
            if shader && self.xf.x.preview.code_open {
                let text: String = f.text.clone();
                self.shader_side_panel(ui, &text, (avail.y - 12.0).max(80.0));
            }
            if map_w > 0.0 {
                let (here, _) = line_col(&f.text, f.cursor);
                let marks = super::code_extras::minimap_marks(ui, &f.path, &f.text, style, cs);
                if let Some(target) = Engine::minimap(ui, &f.text, here, (avail.y - 12.0).max(80.0), &marks) {
                    jump = Some(target as u32);
                }
            }
            if let Some(s) = &syms {
                egui::Frame::NONE.show(ui, |ui| {
                    ui.set_width(outline_w);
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
                                        egui::Label::new(egui::RichText::new(format!("{g}  {}", m.name)).color(c).size(12.0))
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
            }
        });
        if let Some(l) = jump {
            f.goto = Some((l as usize, 0));
        }
        if let Some(l) = fold_click {
            let set = self.xf.x.code.folds.entry(f.path.clone()).or_default();
            if !set.remove(&(l as usize)) {
                set.insert(l as usize);
                let (cl, _) = line_col(&f.text, f.cursor);
                let lines: Vec<&str> = f.text.split('\n').collect();
                if super::code_extras::block_end(&lines, l as usize).is_some_and(|end| cl > l as usize && cl <= end) {
                    f.goto = Some((l as usize, 0));
                }
            }
            ctx.request_repaint();
        } else if !folds.is_empty() {
            let (cl, _) = line_col(&f.text, f.cursor);
            if hidden.contains(&cl) {
                let text = f.text.clone();
                self.unfold_at(&f.path, &text, cl);
                ctx.request_repaint();
            }
        }
        if let Some(old) = before_text {
            if old != f.text {
                for map in [&mut self.xf.x.code.folds, &mut self.xf.x.code.bookmarks] {
                    if let Some(set) = map.get_mut(&f.path) {
                        super::code_extras::shift_marks(&old, &f.text, set);
                    }
                }
            }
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
                    f.find = Some(FindBar { q: String::new(), repl: String::new(), replace, case: false, focus: true });
                }
                EditorAct::FindNext(forward) => {
                    if f.find.is_none() {
                        f.find = Some(FindBar { q: String::new(), repl: String::new(), replace: false, case: false, focus: true });
                    } else {
                        ctx.data_mut(|d| d.insert_temp(egui::Id::new("kiln_find_step"), forward));
                    }
                }
                EditorAct::Format => {
                    if let Ok(t) = ember::format(&f.text, style, &Self::class_hint(f)) {
                        f.text = t;
                    }
                }
                EditorAct::Save => self.save_open_file(f),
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

    fn symbol_menu(&mut self, response: &egui::Response, f: &OpenFile) {
        let (line, column) = line_col(&f.text, f.cursor);
        let word = ide::word_at(&f.text, line, column).map(|w| w.0);
        let sharp = f.kind == FKind::Cs;
        response.context_menu(|ui| {
            ui.set_min_width(250.0);
            let mut row = |ui: &mut egui::Ui, on: bool, label: &str, keys: &str, act: EditorAct| {
                if ui
                    .add_enabled(on, egui::Button::new(label).shortcut_text(keys))
                    .on_disabled_hover_text("Put the cursor on a name first")
                    .clicked()
                {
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
            if sharp && ui.add(egui::Button::new("Quick fixes…").shortcut_text("Ctrl+.")).clicked() {
                self.cs_fixes(f);
                ui.close();
            }
            ui.separator();
            if ui.button("Copy").clicked() {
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
            crate::util::files_into(d, &crate::util::hidden, &|p| p.extension().is_some_and(|x| x == "gd" || x == "kn"), out)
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

    fn editor_keys(&mut self, ctx: &egui::Context, f: &mut OpenFile, id: egui::Id, style: Style, code: bool, _acts: &mut Vec<Act>) {
        use egui::{Key, Modifiers};
        let mut st = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
        let (a, b) = st
            .cursor
            .char_range()
            .map(|r| {
                let (x, y) = (r.primary.index.0, r.secondary.index.0);
                (x.min(y), x.max(y))
            })
            .unwrap_or((f.cursor, f.cursor));
        let set_cursor = |ctx: &egui::Context, st: &mut egui::text_edit::TextEditState, a: usize, b: usize| {
            st.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(a), CCursor::new(b))));
            st.clone().store(ctx, id);
        };
        let kc = |ctx: &egui::Context, m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        if let Some(cp) = &mut f.comp {
            if kc(ctx, Modifiers::NONE, Key::ArrowDown) {
                cp.sel = (cp.sel + 1).min(cp.items.len() - 1);
                return;
            }
            if kc(ctx, Modifiers::NONE, Key::ArrowUp) {
                cp.sel = cp.sel.saturating_sub(1);
                return;
            }
            if kc(ctx, Modifiers::NONE, Key::Escape) {
                f.comp = None;
                return;
            }
            if kc(ctx, Modifiers::NONE, Key::Enter) || kc(ctx, Modifiers::NONE, Key::Tab) {
                self.comp_accept = true;
                return;
            }
        }
        let cmd = Modifiers::COMMAND;
        let (here, _) = line_col(&f.text, f.cursor);
        if kc(ctx, Modifiers::COMMAND | Modifiers::ALT, Key::B) {
            self.toggle_bookmark(&f.path, here);
            return;
        }
        if kc(ctx, Modifiers::COMMAND | Modifiers::SHIFT, Key::B) {
            if let Some(target) = self.next_bookmark(&f.path, here, false) {
                f.goto = Some((target, 0));
            }
            return;
        }
        if kc(ctx, cmd, Key::B) {
            if let Some(target) = self.next_bookmark(&f.path, here, true) {
                f.goto = Some((target, 0));
            }
            return;
        }
        if kc(ctx, cmd, Key::S) {
            self.editor_action = Some(EditorAct::Save);
            return;
        }
        if kc(ctx, cmd, Key::F) {
            self.editor_action = Some(EditorAct::Find(false));
            return;
        }
        if kc(ctx, cmd, Key::H) {
            self.editor_action = Some(EditorAct::Find(true));
            return;
        }
        if kc(ctx, cmd, Key::G) {
            self.editor_action = Some(EditorAct::GotoLine);
            return;
        }
        if kc(ctx, cmd, Key::L) {
            self.editor_action = Some(EditorAct::GotoLine);
            return;
        }
        if kc(ctx, cmd, Key::R) {
            self.editor_action = Some(EditorAct::Find(true));
            return;
        }
        if kc(ctx, Modifiers::NONE, Key::F3) {
            self.editor_action = Some(EditorAct::FindNext(true));
            return;
        }
        if kc(ctx, Modifiers::SHIFT, Key::F3) {
            self.editor_action = Some(EditorAct::FindNext(false));
            return;
        }
        if !code {
            return;
        }
        if f.kind == FKind::Cs {
            if kc(ctx, Modifiers::ALT, Key::Enter) || kc(ctx, cmd, Key::Period) {
                self.cs_fixes(f);
                return;
            }
            if kc(ctx, cmd, Key::Space) {
                self.cs_ask_completion(f);
                return;
            }
            if kc(ctx, Modifiers::ALT | Modifiers::SHIFT, Key::F) {
                self.cs_format(f);
                return;
            }
        }
        if kc(ctx, Modifiers::NONE, Key::F1) {
            self.editor_action = Some(EditorAct::Docs);
            return;
        }
        if kc(ctx, Modifiers::NONE, Key::F12) {
            self.editor_action = Some(EditorAct::Definition);
            return;
        }
        if kc(ctx, Modifiers::SHIFT, Key::F12) {
            self.editor_action = Some(EditorAct::References);
            return;
        }
        if kc(ctx, Modifiers::NONE, Key::F2) {
            self.editor_action = Some(EditorAct::Rename);
            return;
        }
        if kc(ctx, Modifiers::NONE, Key::F9) {
            self.editor_action = Some(EditorAct::Breakpoint);
            return;
        }
        if kc(ctx, Modifiers::ALT | Modifiers::SHIFT, Key::F) {
            self.editor_action = Some(EditorAct::Format);
            return;
        }
        if kc(ctx, cmd, Key::Space) {
            if self.request_engine_completion(&f.path, f.kind, &f.text, f.cursor, true) {
                return;
            }
            let (l, c) = line_col(&f.text, f.cursor);
            let (start, items) = ide::complete(&f.text, style, l, c, &self.db, &self.project_classes);
            if !items.is_empty() {
                f.comp = Some(Comp { items, sel: 0, start: char_idx(&f.text, l, start), at: f.cursor });
            }
            return;
        }
        let comment = if style == Style::Gd { "# " } else { "// " };
        let (la, _) = line_col(&f.text, a);
        let (lb, _) = line_col(&f.text, b);
        let lb = if b > a && line_col(&f.text, b).1 == 0 && lb > la { lb - 1 } else { lb };
        if kc(ctx, cmd, Key::Slash) {
            let lines: Vec<String> = f.text.split('\n').map(String::from).collect();
            let all = (la..=lb).all(|l| lines.get(l).is_some_and(|x| x.trim().is_empty() || x.trim_start().starts_with(comment.trim())));
            let mut out = lines.clone();
            for l in la..=lb {
                if let Some(x) = out.get_mut(l) {
                    if x.trim().is_empty() {
                        continue;
                    }
                    let ind = x.len() - x.trim_start().len();
                    if all {
                        let rest = x[ind..].trim_start_matches(comment.trim()).trim_start_matches(' ').to_string();
                        *x = format!("{}{}", &x[..ind], rest);
                    } else {
                        *x = format!("{}{}{}", &x[..ind], comment, &x[ind..]);
                    }
                }
            }
            f.text = out.join("\n");
            return;
        }
        if kc(ctx, cmd, Key::D) {
            let (s0, e0) = line_range(&f.text, lb);
            let first = line_range(&f.text, la).0;
            let block: String = f.text.chars().skip(first).take(e0 - first).collect();
            splice(&mut f.text, e0, e0, &format!("\n{block}"));
            let shift = e0 - first + 1;
            set_cursor(ctx, &mut st, a + shift, b + shift);
            let _ = s0;
            return;
        }
        if kc(ctx, Modifiers::COMMAND | Modifiers::SHIFT, Key::K) {
            let first = line_range(&f.text, la).0;
            let (_, e0) = line_range(&f.text, lb);
            let end = (e0 + 1).min(f.text.chars().count());
            let start = if end == f.text.chars().count() && first > 0 { first - 1 } else { first };
            splice(&mut f.text, start, end, "");
            set_cursor(ctx, &mut st, start, start);
            return;
        }
        if kc(ctx, Modifiers::ALT, Key::ArrowUp) || kc(ctx, Modifiers::ALT, Key::ArrowDown) {
            let up = ctx.input(|i| i.key_down(Key::ArrowUp));
            let mut lines: Vec<String> = f.text.split('\n').map(String::from).collect();
            if up && la > 0 {
                let l = lines.remove(la - 1);
                lines.insert(lb, l);
                let sh = lines[lb].chars().count() + 1;
                f.text = lines.join("\n");
                set_cursor(ctx, &mut st, a.saturating_sub(sh), b.saturating_sub(sh));
            } else if !up && lb + 1 < lines.len() {
                let l = lines.remove(lb + 1);
                lines.insert(la, l);
                let sh = lines[la].chars().count() + 1;
                f.text = lines.join("\n");
                set_cursor(ctx, &mut st, a + sh, b + sh);
            }
            return;
        }
        let spaces: String = " ".repeat(self.xf.x.ep.prefs.tab_size.max(1) as usize);
        let unit: &str = if style == Style::Gd { "\t" } else { &spaces };
        if kc(ctx, Modifiers::SHIFT, Key::Tab) {
            let mut lines: Vec<String> = f.text.split('\n').map(String::from).collect();
            for l in la..=lb {
                if let Some(x) = lines.get_mut(l) {
                    if x.starts_with('\t') {
                        x.remove(0);
                    } else {
                        let n = x.chars().take(4).take_while(|c| *c == ' ').count();
                        x.drain(..n);
                    }
                }
            }
            f.text = lines.join("\n");
            return;
        }
        if kc(ctx, Modifiers::NONE, Key::Tab) {
            if la != lb {
                let mut lines: Vec<String> = f.text.split('\n').map(String::from).collect();
                for l in la..=lb {
                    if let Some(x) = lines.get_mut(l) {
                        if !x.is_empty() {
                            x.insert_str(0, unit);
                        }
                    }
                }
                f.text = lines.join("\n");
            } else {
                splice(&mut f.text, a, b, unit);
                let n = a + unit.chars().count();
                set_cursor(ctx, &mut st, n, n);
            }
            return;
        }
        if self.xf.x.ep.prefs.auto_indent && kc(ctx, Modifiers::NONE, Key::Enter) {
            let (l, c) = line_col(&f.text, a);
            let line = f.text.split('\n').nth(l).unwrap_or("").to_string();
            let before: String = line.chars().take(c).collect();
            let indent: String = line.chars().take_while(|ch| *ch == ' ' || *ch == '\t').collect();
            let trimmed = before.trim_end();
            let opens = if style == Style::Gd { trimmed.ends_with(':') } else { trimmed.ends_with('{') };
            let after: String = line.chars().skip(c).collect();
            let mut ins = format!("\n{indent}{}", if opens { unit } else { "" });
            let n_cursor = ins.chars().count();
            if style == Style::Cs && opens && after.trim_start().starts_with('}') {
                ins.push_str(&format!("\n{indent}"));
            }
            splice(&mut f.text, a, b, &ins);
            let pos = a + n_cursor;
            set_cursor(ctx, &mut st, pos, pos);
        }
        if code
            && a == b
            && empty_pair(&f.text, a)
            && ctx.input(|i| i.key_pressed(Key::Backspace) && i.modifiers.is_none())
            && kc(ctx, Modifiers::NONE, Key::Backspace)
        {
            splice(&mut f.text, a - 1, a + 1, "");
            set_cursor(ctx, &mut st, a - 1, a - 1);
            f.cursor = a - 1;
            return;
        }
        if code && a == b {
            let typed: Option<String> =
                ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Text(t) = e { Some(t.clone()) } else { None }));
            if let Some(t) = typed.filter(|t| t.chars().count() == 1) {
                let ch: char = t.chars().next().unwrap_or(' ');
                let next: Option<char> = f.text.chars().nth(b);
                let prev: Option<char> = if a > 0 { f.text.chars().nth(a - 1) } else { None };
                let closer: bool = matches!(ch, ')' | ']' | '}' | '"' | '\'');
                let close: Option<char> = match ch {
                    '(' => Some(')'),
                    '[' => Some(']'),
                    '{' => Some('}'),
                    '"' => Some('"'),
                    '\'' => Some('\''),
                    _ => None,
                };
                let quote: bool = ch == '"' || ch == '\'';
                let swallow = |ctx: &egui::Context| ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(x) if *x == t)));
                if closer && next == Some(ch) {
                    swallow(ctx);
                    set_cursor(ctx, &mut st, a + 1, a + 1);
                    f.cursor = a + 1;
                } else if let Some(close) = close {
                    let room: bool = next.map_or(true, |n| n.is_whitespace() || matches!(n, ')' | ']' | '}' | ',' | ':' | ';'));
                    let word_before: bool = quote && prev.is_some_and(|p| p.is_alphanumeric() || p == '\\');
                    if room && !word_before {
                        swallow(ctx);
                        splice(&mut f.text, a, a, &format!("{ch}{close}"));
                        set_cursor(ctx, &mut st, a + 1, a + 1);
                        f.cursor = a + 1;
                    }
                }
            }
        }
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
                if ui.button("Cancel").clicked() {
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
            crate::util::files_into(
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
#[path = "../../../../tests/unit/modules/engine/ide_ui/save_safety_tests.rs"]
mod save_safety_tests;

fn float_hint(ctx: &egui::Context, path: &Path, add: impl FnOnce(&mut egui::Ui)) {
    let Some(at) = ctx.data(|d| d.get_temp::<egui::Pos2>(egui::Id::new(("ide_hint_at", path)))) else { return };
    egui::Area::new(egui::Id::new(("ide_hint", path)))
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
