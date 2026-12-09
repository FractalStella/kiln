use crate::theme;
use eframe::egui::{self, Color32, RichText, text::LayoutJob};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Tok {
    Text(String, usize, usize),
    Tag(String, usize, usize),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Node {
    Text(String),
    Tag(String),
    If(Vec<(String, Vec<Node>)>),
}

const PRONOUNS: &[(&str, [&str; 5])] = &[
    ("she", ["she", "her", "her", "hers", "herself"]),
    ("he", ["he", "him", "his", "his", "himself"]),
    ("they", ["they", "them", "their", "theirs", "themself"]),
    ("it", ["it", "it", "its", "its", "itself"]),
];
const PRONOUN_TAGS: &[&str] = &["they", "them", "their", "theirs", "themself"];
const VERBS: &[(&str, [&str; 2])] = &[
    ("is", ["is", "are"]),
    ("are", ["is", "are"]),
    ("was", ["was", "were"]),
    ("were", ["was", "were"]),
    ("has", ["has", "have"]),
    ("have", ["has", "have"]),
    ("does", ["does", "do"]),
    ("do", ["does", "do"]),
];

pub(super) fn tokens(text: &str) -> Vec<Tok> {
    let mut out = vec![];
    let mut buffer = String::new();
    let mut start = 0;
    let bytes: Vec<(usize, char)> = text.char_indices().collect();
    let mut i = 0;
    while i < bytes.len() {
        let (at, c) = bytes[i];
        let next = bytes.get(i + 1).map(|x| x.1);
        if c == '\\' && matches!(next, Some('{') | Some('}')) {
            if buffer.is_empty() {
                start = at;
            }
            buffer.push(next.unwrap_or('{'));
            i += 2;
        } else if c == '{' {
            match text[at + 1..].find('}') {
                Some(close) => {
                    if !buffer.is_empty() {
                        out.push(Tok::Text(std::mem::take(&mut buffer), start, at));
                    }
                    let end = at + 1 + close;
                    out.push(Tok::Tag(text[at + 1..end].trim().to_string(), at, end + 1));
                    while i < bytes.len() && bytes[i].0 <= end {
                        i += 1;
                    }
                    start = end + 1;
                }
                None => {
                    if buffer.is_empty() {
                        start = at;
                    }
                    buffer.push(c);
                    i += 1;
                }
            }
        } else {
            if buffer.is_empty() {
                start = at;
            }
            buffer.push(c);
            i += 1;
        }
    }
    if !buffer.is_empty() {
        out.push(Tok::Text(buffer, start, text.len()));
    }
    out
}

fn keyword(tag: &str, word: &str) -> bool {
    tag == word || tag.starts_with(&format!("{word} "))
}

fn block(toks: &[Tok], start: usize, stops: &[&str], problems: &mut Vec<String>) -> (Vec<Node>, usize, String) {
    let mut nodes = vec![];
    let mut i = start;
    while i < toks.len() {
        let tag = match &toks[i] {
            Tok::Text(s, ..) => {
                nodes.push(Node::Text(s.clone()));
                i += 1;
                continue;
            }
            Tok::Tag(s, ..) => s.clone(),
        };
        if let Some(stop) = stops.iter().find(|stop| keyword(&tag, stop)) {
            return (nodes, i, stop.to_string());
        }
        if keyword(&tag, "if") {
            let mut branches = vec![];
            let mut cond = tag[2..].trim().to_string();
            let mut cursor = i + 1;
            loop {
                let (inner, at, stop) = block(toks, cursor, &["elif", "else", "end"], problems);
                branches.push((cond.clone(), inner));
                cursor = at;
                if stop.is_empty() {
                    problems.push(format!("{{if {cond}}} is never closed with {{end}}"));
                    break;
                }
                let closing = match &toks[cursor] {
                    Tok::Tag(s, ..) => s.clone(),
                    Tok::Text(..) => String::new(),
                };
                cursor += 1;
                if stop == "end" {
                    break;
                }
                cond = if stop == "elif" { closing[4.min(closing.len())..].trim().to_string() } else { String::new() };
            }
            nodes.push(Node::If(branches));
            i = cursor;
        } else if keyword(&tag, "elif") || keyword(&tag, "else") || tag == "end" {
            problems.push(format!("{{{tag}}} without a matching {{if}}"));
            i += 1;
        } else {
            nodes.push(Node::Tag(tag));
            i += 1;
        }
    }
    (nodes, i, String::new())
}

pub(super) fn parse(text: &str) -> (Vec<Node>, Vec<String>) {
    let mut problems = vec![];
    let (nodes, ..) = block(&tokens(text), 0, &[], &mut problems);
    (nodes, problems)
}

fn operand(text: &str, ctx: &Map<String, Value>, bare_is_text: bool) -> Value {
    let s = text.trim();
    if s.len() >= 2 && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\''))) {
        return json!(&s[1..s.len() - 1]);
    }
    if let Ok(i) = s.parse::<i64>() {
        return json!(i);
    }
    if let Ok(x) = s.parse::<f64>() {
        return json!(x);
    }
    match s {
        "true" => return json!(true),
        "false" => return json!(false),
        _ => {}
    }
    if let Some(v) = ctx.get(s) {
        return v.clone();
    }
    if bare_is_text { json!(s) } else { Value::Null }
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().unwrap_or(0.0) != 0.0,
        Value::String(s) => !s.is_empty() && s != "false" && s != "0",
        _ => true,
    }
}

fn compare(left: &Value, op: &str, right: &Value) -> bool {
    let num = |v: &Value| v.as_f64();
    let text = |v: &Value| match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        o => o.to_string(),
    };
    let (l, r) = (
        if left.is_null() && right.is_number() { json!(0) } else { left.clone() },
        if right.is_null() && left.is_number() { json!(0) } else { right.clone() },
    );
    if let (Some(a), Some(b)) = (num(&l), num(&r)) {
        return match op {
            "==" => a == b,
            "!=" => a != b,
            ">" => a > b,
            ">=" => a >= b,
            "<" => a < b,
            "<=" => a <= b,
            _ => false,
        };
    }
    let (a, b) = (text(&l), text(&r));
    match op {
        "==" => a == b,
        "!=" => a != b,
        ">" => a > b,
        ">=" => a >= b,
        "<" => a < b,
        "<=" => a <= b,
        _ => false,
    }
}

fn atom(text: &str, ctx: &Map<String, Value>) -> bool {
    let s = text.trim();
    if let Some(rest) = s.strip_prefix("not ") {
        return !atom(rest, ctx);
    }
    for op in ["==", "!=", ">=", "<=", ">", "<"] {
        if let Some(at) = s.find(&format!(" {op} ")) {
            return compare(&operand(&s[..at], ctx, false), op, &operand(&s[at + op.len() + 2..], ctx, true));
        }
    }
    truthy(&operand(s, ctx, false))
}

pub(super) fn check(condition: &str, ctx: &Map<String, Value>) -> bool {
    condition.split(" or ").any(|group| group.split(" and ").all(|part| atom(part, ctx)))
}

fn capital(word: &str) -> String {
    let mut c = word.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn show(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        o => o.to_string(),
    }
}

fn tag(tag: &str, ctx: &Map<String, Value>, warnings: &mut Vec<String>) -> String {
    if let Some(rest) = tag.strip_prefix('~') {
        return rest.split('|').next().unwrap_or("").to_string();
    }
    if let Some(rest) = tag.strip_prefix('#') {
        if let Some((name, forms)) = rest.split_once(':') {
            let forms: Vec<&str> = forms.split('|').collect();
            if forms.len() == 2 {
                let count = ctx.get(name.trim()).and_then(|v| v.as_f64().or_else(|| show(v).parse().ok())).unwrap_or(0.0) as i64;
                return if count == 1 { forms[0] } else { forms[1] }.to_string();
            }
        }
        warnings.push(format!("bad plural tag {{{tag}}}"));
        return format!("{{{tag}}}");
    }
    if let Some((head, who)) = tag.split_once(':') {
        let lower = head.trim().to_lowercase();
        let raw = ctx.get(who.trim()).map(show).unwrap_or_default().to_lowercase();
        let set = PRONOUNS.iter().find(|p| p.0 == raw).unwrap_or(&PRONOUNS[2]);
        let cap = |w: &str| if head.trim() != lower { capital(w) } else { w.to_string() };
        if let Some(i) = PRONOUN_TAGS.iter().position(|t| *t == lower) {
            return cap(set.1[i]);
        }
        if let Some(verb) = VERBS.iter().find(|v| v.0 == lower) {
            return cap(verb.1[if set.0 == "they" { 1 } else { 0 }]);
        }
        if lower == "s" {
            return if set.0 == "they" { String::new() } else { "s".into() };
        }
    }
    if let Some(v) = ctx.get(tag) {
        return show(v);
    }
    warnings.push(format!("unknown value {{{tag}}}"));
    format!("{{{tag}}}")
}

fn run(nodes: &[Node], ctx: &Map<String, Value>, warnings: &mut Vec<String>) -> String {
    let mut out = String::new();
    for node in nodes {
        match node {
            Node::Text(s) => out.push_str(s),
            Node::Tag(t) => out.push_str(&tag(t, ctx, warnings)),
            Node::If(branches) => {
                if let Some((_, inner)) = branches.iter().find(|(cond, _)| cond.is_empty() || check(cond, ctx)) {
                    out.push_str(&run(inner, ctx, warnings));
                }
            }
        }
    }
    out
}

pub(super) fn render(text: &str, ctx: &Map<String, Value>) -> (String, Vec<String>) {
    let (nodes, mut problems) = parse(text);
    let out = run(&nodes, ctx, &mut problems);
    (out, problems)
}

pub(super) fn lint(text: &str, known: &dyn Fn(&str) -> bool) -> Vec<String> {
    let (nodes, mut problems) = parse(text);
    for name in super::flags::template_reads(text) {
        if !known(&name) {
            problems.push(format!("{{{name}}} is never set anywhere"));
        }
    }
    problems.extend(dead_branches(&nodes));
    problems.sort();
    problems.dedup();
    problems
}

pub(super) fn dead_branches(nodes: &[Node]) -> Vec<String> {
    let mut out = vec![];
    for node in nodes {
        if let Node::If(branches) = node {
            let mut seen: Vec<&str> = vec![];
            let mut always = false;
            for (cond, inner) in branches {
                let shown = if cond.is_empty() { "else".to_string() } else { format!("if {cond}") };
                if always {
                    out.push(format!("{{{shown}}} can never run: an earlier branch is always true"));
                } else if !cond.is_empty() && seen.contains(&cond.as_str()) {
                    out.push(format!("{{{shown}}} repeats an earlier condition and can never run"));
                }
                if cond == "true" || cond.is_empty() {
                    always = true;
                }
                if cond == "false" {
                    out.push(format!("{{{shown}}} is never true"));
                }
                if inner.iter().all(|n| matches!(n, Node::Text(t) if t.trim().is_empty())) && !cond.is_empty() && branches.len() == 1 {
                    out.push(format!("{{{shown}}} has nothing inside"));
                }
                seen.push(cond);
                out.extend(dead_branches(inner));
            }
        }
    }
    out
}

pub(super) fn conditions(nodes: &[Node], out: &mut Vec<String>) {
    for node in nodes {
        if let Node::If(branches) = node {
            for (cond, inner) in branches {
                if !cond.is_empty() {
                    out.push(cond.clone());
                }
                conditions(inner, out);
            }
        }
    }
}

pub(super) fn is_template(text: &str) -> bool {
    text.contains('{') && text.contains('}')
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Line {
    pub place: String,
    pub file: PathBuf,
    pub text: String,
    pub problems: Vec<String>,
    pub conditions: usize,
}

pub(super) fn scan(project: &Path) -> Vec<Line> {
    let rows = super::flags::scan(project);
    let known = |name: &str| rows.iter().any(|r| r.name == name && (!r.sets.is_empty() || r.provided));
    let mut lines = vec![];
    let mut files = vec![];
    super::hub::walk_files_pub(project, &project.join("events"), &mut files, &["json"]);
    let mut stories = vec![];
    super::hub::walk_files_pub(project, project, &mut stories, &["kdlg"]);
    for (file, story) in files.iter().map(|f| (f, false)).chain(stories.iter().map(|f| (f, true))) {
        let Some(v) = std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { continue };
        let mut texts = std::collections::BTreeMap::new();
        if story {
            super::po::story_texts(&v, &mut texts);
        } else {
            super::studio::collect_texts_pub(&v, &mut texts);
        }
        let place = file.strip_prefix(project).unwrap_or(file).to_string_lossy().replace('\\', "/");
        for text in texts.into_values().filter(|t| is_template(t)) {
            let (nodes, _) = parse(&text);
            let mut conds = vec![];
            conditions(&nodes, &mut conds);
            lines.push(Line { place: place.clone(), file: file.clone(), problems: lint(&text, &known), conditions: conds.len(), text });
        }
    }
    lines
}

pub(super) fn line_of(file_text: &str, text: &str) -> u32 {
    let needle = serde_json::to_string(text).unwrap_or_default();
    let needle = needle.trim_matches('"');
    file_text.find(needle).map(|at| file_text[..at].matches('\n').count() as u32 + 1).unwrap_or(1)
}

pub(super) fn highlight(text: &str, size: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let font = egui::FontId::monospace(size);
    let mut last = 0;
    for tok in tokens(text) {
        let (start, end, colour) = match &tok {
            Tok::Text(_, a, b) => (*a, *b, theme::BONE),
            Tok::Tag(t, a, b) => {
                let c = if keyword(t, "if") || keyword(t, "elif") || t == "else" || t == "end" {
                    Color32::from_rgb(255, 122, 46)
                } else if t.starts_with('#') || t.starts_with('~') {
                    Color32::from_rgb(196, 140, 255)
                } else if t.contains(':') {
                    Color32::from_rgb(120, 200, 160)
                } else {
                    Color32::from_rgb(110, 180, 255)
                };
                (*a, *b, c)
            }
        };
        if start > last {
            job.append(&text[last..start], 0.0, egui::TextFormat::simple(font.clone(), theme::BONE));
        }
        job.append(&text[start..end], 0.0, egui::TextFormat::simple(font.clone(), colour));
        last = end;
    }
    if last < text.len() {
        job.append(&text[last..], 0.0, egui::TextFormat::simple(font, theme::BONE));
    }
    job
}

#[derive(Default)]
pub(super) struct TextTemplates {
    project: PathBuf,
    lines: Vec<Line>,
    scanned: Option<std::time::Instant>,
    query: String,
    only_problems: bool,
    draft: String,
    samples: Map<String, Value>,
    new_name: String,
}

impl TextTemplates {
    fn samples_path(project: &Path) -> PathBuf {
        project.join("kiln/text_samples.json")
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, project: &Path) {
        if self.project != project {
            *self = TextTemplates { project: project.to_path_buf(), ..Default::default() };
            self.samples = std::fs::read_to_string(Self::samples_path(project))
                .ok()
                .and_then(|t| serde_json::from_str::<Map<String, Value>>(&t).ok())
                .unwrap_or_default();
            self.draft = "{They:hero} {is:hero} here with {gold} {#gold:coin|coins}.".into();
        }
        if self.scanned.is_none_or(|t| t.elapsed().as_secs() > 5) {
            self.lines = scan(project);
            self.scanned = Some(std::time::Instant::now());
        }
        let total = self.lines.len();
        let bad = self.lines.iter().filter(|l| !l.problems.is_empty()).count();
        let branches: usize = self.lines.iter().map(|l| l.conditions).sum();
        crate::forge_ui::callout(
            ui,
            crate::forge_ui::Tone::Teal,
            &format!(
                "{total} lines use templates in events and Story files, {branches} conditions, {bad} with problems. Problems also show in the Problems panel."
            ),
        );
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(380.0);
                theme::row(ui, |ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("search text").desired_width(200.0));
                    crate::forge_ui::toggle(ui, &mut self.only_problems, "Only problems", "");
                });
                let query = self.query.to_lowercase();
                egui::ScrollArea::vertical().id_salt("tpl_lines").max_height(440.0).show(ui, |ui| {
                    for line in self.lines.iter().filter(|l| {
                        (!self.only_problems || !l.problems.is_empty()) && (query.is_empty() || l.text.to_lowercase().contains(&query))
                    }) {
                        let mark = if line.problems.is_empty() { "" } else { "⚠ " };
                        let response = ui.selectable_label(self.draft == line.text, format!("{mark}{}\n{}", line.place, line.text));
                        if response.clicked() {
                            self.draft = line.text.clone();
                        }
                        if !line.problems.is_empty() {
                            response.on_hover_text(line.problems.join("\n"));
                        }
                    }
                });
            });
            ui.vertical(|ui| {
                ui.label(RichText::new("Try a line").color(theme::BONE2));
                let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, wrap: f32| {
                    let mut job = highlight(text.as_str(), 13.0);
                    job.wrap.max_width = wrap;
                    ui.fonts_mut(|f| f.layout_job(job))
                };
                ui.add(egui::TextEdit::multiline(&mut self.draft).desired_rows(3).desired_width(f32::INFINITY).layouter(&mut layouter));
                let (out, warnings) = render(&self.draft, &self.samples);
                ui.label(RichText::new("Preview").color(theme::BONE2));
                ui.label(RichText::new(out).size(crate::theme::text::HEADING).color(theme::BONE));
                let rows = super::flags::scan(project);
                let known = |name: &str| {
                    self.samples.contains_key(name) || rows.iter().any(|r| r.name == name && (!r.sets.is_empty() || r.provided))
                };
                let mut problems = lint(&self.draft, &known);
                problems.extend(warnings.into_iter().filter(|w| !w.starts_with("unknown value")));
                problems.sort();
                problems.dedup();
                for p in &problems {
                    crate::forge_ui::callout(ui, crate::forge_ui::Tone::Gold, p);
                }
                ui.separator();
                ui.label(RichText::new("Sample values (saved in kiln/text_samples.json)").color(theme::BONE2));
                let mut changed = false;
                let mut remove = None;
                for name in super::flags::template_reads(&self.draft) {
                    if !self.samples.contains_key(&name) {
                        self.samples.insert(name, json!(""));
                        changed = true;
                    }
                }
                for (name, value) in self.samples.iter_mut() {
                    theme::row(ui, |ui| {
                        crate::forge_ui::left_label(ui, name, 130.0, theme::ROW_H, theme::BONE2);
                        let mut text = show(value);
                        if ui.add(egui::TextEdit::singleline(&mut text).desired_width(140.0)).changed() {
                            *value = text.parse::<i64>().map(|i| json!(i)).unwrap_or_else(|_| match text.as_str() {
                                "true" => json!(true),
                                "false" => json!(false),
                                _ => json!(text),
                            });
                            changed = true;
                        }
                        if matches!(show(value).as_str(), "she" | "he" | "they" | "it") || name == "hero" {
                            for p in ["she", "he", "they", "it"] {
                                if ui.small_button(p).clicked() {
                                    *value = json!(p);
                                    changed = true;
                                }
                            }
                        }
                        if theme::sbtn(ui, "x").clicked() {
                            remove = Some(name.clone());
                        }
                    });
                }
                if let Some(name) = remove {
                    self.samples.remove(&name);
                    changed = true;
                }
                theme::row(ui, |ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.new_name).hint_text("name").desired_width(130.0));
                    if ui.add_enabled(!self.new_name.trim().is_empty(), egui::Button::new("+ Value")).clicked() {
                        self.samples.insert(self.new_name.trim().to_string(), json!(""));
                        self.new_name.clear();
                        changed = true;
                    }
                });
                if changed {
                    let text = serde_json::to_string_pretty(&self.samples).unwrap_or_default() + "\n";
                    let _ = crate::util::files::save_file(Self::samples_path(project), text.as_bytes());
                }
            });
        });
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/text_tpl/tests.rs"]
mod tests;
