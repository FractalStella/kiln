use super::Setup;
use crate::ui::code::highlight::token_colour;
use crate::ui::code::text::hash_of;
use crate::ui::tip::{Block, BlockKind, Tip};
use crate::util::{
    rpc,
    uri::{of_path, to_path},
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

/// What the protocol calls a question about a text that has changed since.
const TEXT_CHANGED: i64 = -32801;
pub const QUIET_CODES: [&str; 2] = ["CA1050", "IDE0130"];

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub line: u32,
    pub col: u32,
    pub end_line: u32,
    pub end: u32,
    pub severity: u8,
    /// Code that does nothing: drawn faint instead of underlined.
    pub faded: bool,
    pub code: String,
    pub message: String,
    pub raw: Value,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub label: String,
    pub insert: String,
    pub detail: String,
    pub kind: char,
    pub sort: String,
    pub filter: String,
    pub raw: Value,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub file: PathBuf,
    pub line: u32,
    pub col: u32,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Edit {
    pub from: (u32, u32),
    pub to: (u32, u32),
    pub text: String,
    /// The server isn't sure of it, so the user decides: whether it is ticked. None for a sure one.
    pub ticked: Option<bool>,
}
pub type FileEdits = Vec<(PathBuf, Vec<Edit>)>;

#[derive(Clone, Debug)]
pub enum Reply {
    Completion {
        file: PathBuf,
        text: String,
        cursor: usize,
        items: Vec<Suggestion>,
    },
    /// `text` is the file as it was when this was asked for.
    Extra {
        file: PathBuf,
        text: String,
        edits: Vec<Edit>,
    },
    Hover {
        file: PathBuf,
        key: (u64, usize),
        tip: Option<Tip>,
    },
    Signature {
        file: PathBuf,
        text: Option<String>,
    },
    Definition {
        spots: Vec<Spot>,
        tell: bool,
    },
    /// The definition is a page to read: `godot:Node2D.position` or `ember:tween`.
    Page(String),
    /// The server has something to tell the user.
    Told {
        warning: bool,
        message: String,
    },
    References {
        word: String,
        spots: Vec<Spot>,
    },
    Renamed {
        edits: FileEdits,
        asked: Asked,
    },
    Formatted {
        file: PathBuf,
        edits: Vec<Edit>,
        asked: Asked,
    },
    Actions {
        file: PathBuf,
        actions: Vec<Value>,
        asked: Asked,
    },
    Applied {
        title: String,
        edits: FileEdits,
        asked: Asked,
    },
    Failed {
        what: &'static str,
        message: String,
    },
    Places {
        title: String,
        spots: Vec<Spot>,
    },
    Symbols {
        query: String,
        items: Vec<(String, String, Spot)>,
    },
    Tokens {
        file: PathBuf,
        hash: u64,
        spans: Vec<(u32, u32, u32, String)>,
    },
}

/// The texts the server knew when it was asked for changes. The places in its answer fit those texts only.
#[derive(Clone, Debug, Default)]
pub struct Asked(HashMap<PathBuf, u64>);

impl Asked {
    pub fn of<'a>(texts: impl IntoIterator<Item = (&'a Path, &'a str)>) -> Asked {
        Asked(texts.into_iter().map(|(file, text)| (file.to_path_buf(), hash_of(text))).collect())
    }

    /// Whether `file`, which now holds `text`, is still what the server answered about. It read a file it was not told
    /// about from the disk.
    pub fn fits(&self, file: &Path, text: &str) -> bool {
        match self.0.get(file) {
            Some(hash) => *hash == hash_of(text),
            None => std::fs::read_to_string(file).is_ok_and(|disk| disk == text || disk.replace("\r\n", "\n") == text),
        }
    }
}

enum Want {
    Initialize,
    Diagnostics(PathBuf, i64),
    Completion(PathBuf, String, usize),
    Resolve(PathBuf, String),
    Hover(PathBuf, (u64, usize)),
    Signature(PathBuf),
    Definition(bool),
    References(String),
    Rename(Asked),
    Format(PathBuf, Asked),
    Actions(PathBuf, Asked),
    Action(String, Asked),
    Places(String),
    PrepareCalls(String),
    PrepareTypes(String, bool),
    Symbols(String),
    Tokens(PathBuf, u64),
    Organize(Asked),
}

struct Doc {
    version: i64,
    text: String,
    marks: Vec<Mark>,
    due: Option<Instant>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Restoring,
    Starting,
    Loading,
    Ready,
    Stopped,
}

pub fn to_utf16(text: &str, line: usize, col: usize) -> u32 {
    text.split('\n').nth(line).map_or(col, |l| l.chars().take(col).map(char::len_utf16).sum()) as u32
}
pub fn from_utf16(text: &str, line: u32, units: u32) -> u32 {
    let Some(l) = text.split('\n').nth(line as usize) else { return units };
    let (mut seen, mut chars) = (0u32, 0u32);
    for c in l.chars() {
        if seen >= units {
            break;
        }
        seen += c.len_utf16() as u32;
        chars += 1;
    }
    chars
}

pub fn end_of(text: &str) -> (u32, u32) {
    let line = text.matches('\n').count();
    let last = text.rsplit('\n').next().unwrap_or_default();
    (line as u32, last.encode_utf16().count() as u32)
}

pub fn offset(text: &str, line: u32, units: u32) -> usize {
    let mut at = 0;
    for (i, l) in text.split_inclusive('\n').enumerate() {
        if i as u32 == line {
            let mut seen = 0;
            for (b, c) in l.char_indices() {
                if seen >= units || c == '\n' || c == '\r' {
                    return at + b;
                }
                seen += c.len_utf16() as u32;
            }
            return at + l.len();
        }
        at += l.len();
    }
    text.len()
}

/// Where a completion answer still fits what is on screen: the start of the word being typed and what has been typed of it.
/// None when the person typed on or moved away since the question was asked. Shared by Code and Forge so both behave the same.
pub fn completion_fit(open_text: &str, open_cursor: usize, asked_text: &str, asked_cursor: usize) -> Option<(usize, String)> {
    use crate::ui::code::text::word_start;
    let start = word_start(asked_text, asked_cursor);
    let same_before = open_text.chars().take(start).eq(asked_text.chars().take(start));
    if !same_before || open_cursor < start || word_start(open_text, open_cursor) != start {
        return None;
    }
    Some((start, open_text.chars().skip(start).take(open_cursor - start).collect()))
}

/// Applies extra edits (such as added using lines) and keeps the caret on the same line and column as the text above it grows.
pub fn apply_extra(text: &str, cursor: usize, edits: &[Edit]) -> (String, usize) {
    use crate::ui::code::text::{char_idx, line_col};
    let (line, col) = line_col(text, cursor);
    let added: usize = edits
        .iter()
        .filter(|e| (e.to.0 as usize) < line)
        .map(|e| e.text.matches('\n').count().saturating_sub((e.to.0 - e.from.0) as usize))
        .sum();
    let new_text = apply(text, edits);
    let at = char_idx(&new_text, line + added, col);
    (new_text, at)
}

pub fn apply(text: &str, edits: &[Edit]) -> String {
    let mut spans: Vec<(usize, usize, usize, &str)> = edits
        .iter()
        .enumerate()
        .map(|(k, e)| (offset(text, e.from.0, e.from.1), offset(text, e.to.0, e.to.1), k, e.text.as_str()))
        .collect();
    spans.sort_by_key(|s| (s.0, s.1, s.2));
    let mut out = String::new();
    let mut done = 0;
    for (a, b, _, insert) in spans {
        if a < done {
            continue;
        }
        out.push_str(&text[done..a]);
        out.push_str(insert);
        done = b.max(a);
    }
    out.push_str(&text[done..]);
    out
}

fn position(v: &Value) -> (u32, u32) {
    (v["line"].as_u64().unwrap_or(0) as u32, v["character"].as_u64().unwrap_or(0) as u32)
}
fn edit_of(v: &Value) -> Option<Edit> {
    let range = v.get("range").or_else(|| v.get("replace"))?;
    Some(Edit { from: position(&range["start"]), to: position(&range["end"]), text: v["newText"].as_str()?.to_string(), ticked: None })
}
fn edits_of(v: &Value) -> Vec<Edit> {
    v.as_array().map(|a| a.iter().filter_map(edit_of).collect()).unwrap_or_default()
}

pub fn workspace_edits(v: &Value) -> FileEdits {
    let mut out: FileEdits = vec![];
    if let Some(list) = v["documentChanges"].as_array() {
        for change in list {
            if let Some(p) = change["textDocument"]["uri"].as_str().and_then(to_path) {
                let unsure = |a: &Value| v["changeAnnotations"][a["annotationId"].as_str()?]["needsConfirmation"].as_bool();
                let edits = change["edits"].as_array().into_iter().flatten();
                let edits = edits.filter_map(|e| Some(Edit { ticked: unsure(e).filter(|u| *u).map(|_| false), ..edit_of(e)? }));
                out.push((p, edits.collect()));
            }
        }
    } else if let Some(map) = v["changes"].as_object() {
        for (k, edits) in map {
            if let Some(p) = to_path(k) {
                out.push((p, edits_of(edits)));
            }
        }
    }
    out
}

fn spots_of(v: &Value) -> Vec<Spot> {
    let list = match v {
        Value::Array(a) => a.clone(),
        Value::Object(_) => vec![v.clone()],
        _ => vec![],
    };
    list.iter()
        .filter_map(|l| {
            let target = l["uri"].as_str().or_else(|| l["targetUri"].as_str())?;
            let range = l.get("range").or_else(|| l.get("targetSelectionRange"))?;
            let (line, col) = position(&range["start"]);
            Some(Spot { file: to_path(target)?, line, col })
        })
        .collect()
}

pub fn kind_letter(kind: u64) -> char {
    match kind {
        2 | 4 => 'm',
        3 => 'f',
        5 | 6 | 10 => 'v',
        7 | 8 | 13 | 22 | 25 => 't',
        14 => 'k',
        20 | 21 => 'p',
        23 => 's',
        _ => ' ',
    }
}

fn suggestion(item: &Value, defaults: &Value) -> Suggestion {
    let mut raw = item.clone();
    if raw.get("data").is_none()
        && let Some(d) = defaults.get("data")
    {
        raw["data"] = d.clone();
    }
    let label = item["label"].as_str().unwrap_or_default().to_string();
    let insert = item["textEdit"]["newText"]
        .as_str()
        .or_else(|| item["textEditText"].as_str())
        .or_else(|| item["insertText"].as_str())
        .unwrap_or(&label)
        .to_string();
    let detail = item["labelDetails"]["description"].as_str().or_else(|| item["detail"].as_str()).unwrap_or_default().to_string();
    let sort = item["sortText"].as_str().unwrap_or(&label).to_string();
    let filter = item["filterText"].as_str().unwrap_or(&label).to_string();
    Suggestion { label, insert, detail, kind: kind_letter(item["kind"].as_u64().unwrap_or(0)), sort, filter, raw }
}

pub fn match_rank(filter: &str, typed: &str) -> Option<u8> {
    if typed.is_empty() {
        return Some(0);
    }
    if filter.starts_with(typed) {
        return Some(0);
    }
    let (f, t) = (filter.to_lowercase(), typed.to_lowercase());
    if f.starts_with(&t) {
        return Some(1);
    }
    let capitals: String =
        filter.chars().enumerate().filter(|(i, c)| *i == 0 || c.is_uppercase()).map(|(_, c)| c.to_ascii_lowercase()).collect();
    if capitals.starts_with(&t) {
        return Some(2);
    }
    if t.chars().count() > 2 && f.contains(&t) {
        return Some(3);
    }
    None
}

pub fn narrow(items: &[Suggestion], typed: &str, limit: usize) -> Vec<Suggestion> {
    let mut ranked: Vec<(u8, &Suggestion)> = items.iter().filter_map(|s| match_rank(&s.filter, typed).map(|r| (r, s))).collect();
    ranked.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.sort.cmp(&b.1.sort)).then_with(|| a.1.label.cmp(&b.1.label)));
    ranked.into_iter().take(limit).map(|r| r.1.clone()).collect()
}

fn setting(section: &str) -> Value {
    let key = section.rsplit('|').next().unwrap_or(section);
    match key {
        "completion.dotnet_show_completion_items_from_unimported_namespaces"
        | "completion.dotnet_show_name_completion_suggestions"
        | "completion.dotnet_provide_regex_completions"
        | "symbol_search.dotnet_search_reference_assemblies" => json!(true),
        "background_analysis.dotnet_analyzer_diagnostics_scope" | "background_analysis.dotnet_compiler_diagnostics_scope" => {
            json!("openFiles")
        }
        _ => Value::Null,
    }
}

fn item_spot(v: &Value) -> Option<Spot> {
    let range = v.get("selectionRange").or_else(|| v.get("range"))?;
    let (line, col) = position(&range["start"]);
    Some(Spot { file: to_path(v["uri"].as_str()?)?, line, col })
}

pub fn hierarchy_spots(v: &Value) -> Vec<Spot> {
    v.as_array().map(|a| a.iter().filter_map(|x| item_spot(x.get("from").unwrap_or(x))).collect()).unwrap_or_default()
}

pub fn symbols_of(v: &Value) -> Vec<(String, String, Spot)> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| {
                    let location = x.get("location")?;
                    let spot = spots_of(location).into_iter().next()?;
                    let name = x["name"].as_str()?.to_string();
                    let detail = x["containerName"].as_str().unwrap_or_default().to_string();
                    Some((name, detail, spot))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Errors that only mean "not loaded yet" while the packages or the project are still loading.
const UNRESOLVED_WHILE_LOADING: [&str; 6] = ["CS0103", "CS0246", "CS0234", "CS0012", "CS1061", "CS0518"];

/// A place that is a page instead of a file.
fn page_of(v: &Value) -> Option<String> {
    let first = v.as_array().map_or(v, |list| list.first().unwrap_or(&Value::Null));
    first["uri"].as_str().filter(|uri| ["godot:", "ember:"].iter().any(|kind| uri.starts_with(kind))).map(String::from)
}

/// What Ember shows for the word under the pointer, in the colours of the code.
fn blocks_of(v: &Value) -> Option<Tip> {
    let block = |b: &Value| {
        let kind = match b["kind"].as_str()? {
            "code" => BlockKind::Code,
            "error" => BlockKind::Error,
            "warning" => BlockKind::Warning,
            "hint" => BlockKind::Hint,
            _ => BlockKind::Text,
        };
        let part = |p: &Value| Some((p["text"].as_str()?.to_string(), p["colour"].as_str().and_then(token_colour)));
        Some(Block { kind, parts: b["parts"].as_array()?.iter().filter_map(part).collect() })
    };
    let blocks: Vec<Block> = v["blocks"].as_array()?.iter().filter_map(block).collect();
    (!blocks.is_empty()).then_some(Tip::Blocks(blocks))
}

/// Hints (severity 4) are never drawn, but a quick fix of a server for the whole project can be about one.
fn marks_of(items: &Value, text: &str, whole_project: bool) -> Vec<Mark> {
    let mut marks: Vec<Mark> = items
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|d| {
                    let severity = d["severity"].as_u64().unwrap_or(1) as u8;
                    if severity > if whole_project { 4 } else { 3 } || QUIET_CODES.iter().any(|q| d["code"].as_str() == Some(q)) {
                        return None;
                    }
                    let (line, a) = position(&d["range"]["start"]);
                    let (end_line, b) = position(&d["range"]["end"]);
                    let code = d["code"]
                        .as_str()
                        .map(String::from)
                        .unwrap_or_else(|| d["code"].as_i64().map(|n| n.to_string()).unwrap_or_default());
                    Some(Mark {
                        line,
                        col: from_utf16(&text, line, a),
                        end_line,
                        end: from_utf16(&text, end_line, b),
                        severity,
                        faded: whole_project && d["tags"].as_array().is_some_and(|tags| tags.iter().any(|t| t == 1)),
                        code,
                        message: d["message"].as_str().unwrap_or_default().to_string(),
                        raw: d.clone(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    marks.sort_by_key(|m| (m.severity, m.line, m.col));
    marks
}

pub fn decode_tokens(data: &[u32], legend: &[String], text: &str) -> Vec<(u32, u32, u32, String)> {
    let mut out = Vec::new();
    let (mut line, mut start) = (0u32, 0u32);
    for chunk in data.chunks_exact(5) {
        let (dl, ds, len, kind) = (chunk[0], chunk[1], chunk[2], chunk[3] as usize);
        if dl > 0 {
            line += dl;
            start = ds;
        } else {
            start += ds;
        }
        let Some(name) = legend.get(kind) else { continue };
        let a = from_utf16(text, line, start);
        let b = from_utf16(text, line, start + len);
        out.push((line, a, b, name.clone()));
    }
    out
}

fn capabilities() -> Value {
    json!({"workspace": {"configuration": true, "workspaceFolders": true, "diagnostics": {"refreshSupport": true}, "workspaceEdit": {"documentChanges": true, "changeAnnotationSupport": {"groupsOnLabel": false}}},
        "textDocument": {"diagnostic": {"dynamicRegistration": true}, "synchronization": {"didSave": true},
            "completion": {"completionItem": {"snippetSupport": false, "labelDetailsSupport": true, "resolveSupport": {"properties": ["additionalTextEdits", "documentation", "detail"]}}, "completionList": {"itemDefaults": ["data", "editRange"]}},
            "hover": {"contentFormat": ["plaintext"]}, "semanticTokens": {"requests": {"full": true}, "tokenTypes": ["namespace", "type", "class", "enum", "interface", "struct", "typeParameter", "parameter", "variable", "property", "enumMember", "event", "function", "method", "macro", "keyword", "comment", "string", "number", "operator", "decorator", "gameWord", "unit", "nodePath", "staticField", "constant", "state", "tag"], "tokenModifiers": [], "formats": ["relative"]}, "signatureHelp": {"signatureInformation": {"parameterInformation": {"labelOffsetSupport": false}}},
            "codeAction": {"codeActionLiteralSupport": {"codeActionKind": {"valueSet": ["quickfix", "refactor", "source"]}}, "resolveSupport": {"properties": ["edit"]}, "dataSupport": true}}})
}

enum Start {
    State(State),
    Running(Child, mpsc::Sender<Value>),
    Message(Value),
    Error(String),
    Closed,
}

/// Passes messages both ways until the server closes. False when nobody listens any more.
fn converse(child: Child, mut stdin: ChildStdin, stdout: ChildStdout, tell: &impl Fn(Start) -> bool) -> bool {
    let (send, sends) = mpsc::channel::<Value>();
    std::thread::spawn(move || {
        for message in sends {
            if rpc::send(&mut stdin, &message).is_err() {
                break;
            }
        }
    });
    if !tell(Start::Running(child, send)) {
        return false;
    }
    let mut reader = BufReader::new(stdout);
    while let Some(m) = rpc::read(&mut reader) {
        if !tell(Start::Message(m)) {
            return false;
        }
    }
    true
}

pub struct Server {
    pub root: PathBuf,
    pub state: State,
    pub error: Option<String>,
    child: Option<Child>,
    out: Option<mpsc::Sender<Value>>,
    inbox: mpsc::Receiver<Start>,
    next: i64,
    wanted: HashMap<i64, Want>,
    docs: HashMap<PathBuf, Doc>,
    /// The marks of files that are not open.
    elsewhere: HashMap<PathBuf, Vec<Mark>>,
    queued: Vec<Value>,
    replies: Vec<Reply>,
    project: PathBuf,
    pub fresh_marks: Vec<PathBuf>,
    pub language: String,
    pub name: String,
    roslyn: bool,
    /// As `Spec::whole_project`.
    pub whole_project: bool,
    legend: Vec<String>,
    /// The letters that this server has suggestions after.
    triggers: Vec<char>,
}

impl Drop for Server {
    fn drop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

impl Server {
    pub fn start(setup: Setup, root: PathBuf, project: PathBuf, wake: impl Fn() + Send + 'static) -> Server {
        let (tx, rx) = mpsc::channel();
        let (folder, file) = (root.clone(), project.clone());
        std::thread::spawn(move || {
            let tell = |s: Start| {
                let ok = tx.send(s).is_ok();
                wake();
                ok
            };
            tell(Start::State(State::Restoring));
            match setup.command().current_dir(&folder).arg("restore").arg(&file).arg("-v").arg("quiet").output() {
                Ok(out) if !out.status.success() => {
                    let text = String::from_utf8_lossy(&out.stdout).into_owned();
                    tell(Start::Error(format!(
                        "Could not get the project's packages: {}",
                        text.lines().find(|l| l.contains("error")).unwrap_or("see the build output")
                    )));
                }
                Err(e) => {
                    tell(Start::Error(format!("Could not start the .NET SDK: {e}")));
                    tell(Start::Closed);
                    return;
                }
                _ => {}
            }
            tell(Start::State(State::Starting));
            let logs = setup.root.join("logs");
            let mut command = setup.command();
            command
                .current_dir(&folder)
                .arg(setup.language_server())
                .args(["--stdio", "--logLevel", "Warning", "--telemetryLevel", "off", "--extensionLogDirectory"])
                .arg(&logs)
                .arg("--clientProcessId")
                .arg(std::process::id().to_string())
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            let mut child = match command.spawn() {
                Ok(c) => c,
                Err(e) => {
                    tell(Start::Error(format!("Could not start the C# checker: {e}")));
                    tell(Start::Closed);
                    return;
                }
            };
            let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
                let _ = child.kill();
                return;
            };
            let last = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
            let errors = child.stderr.take().map(|pipe| {
                let last = last.clone();
                std::thread::spawn(move || {
                    for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                        if !line.trim().is_empty()
                            && !line.trim_start().starts_with("at ")
                            && let Ok(mut l) = last.lock()
                        {
                            *l = line.trim().chars().take(200).collect();
                        }
                    }
                })
            });
            if !converse(child, stdin, stdout, &tell) {
                return;
            }
            if let Some(t) = errors {
                let _ = t.join();
            }
            if let Some(why) = last.lock().ok().filter(|l| !l.is_empty()).map(|l| l.clone()) {
                tell(Start::Error(format!("C#: the checker stopped: {why}")));
            }
            tell(Start::Closed);
        });
        Server {
            root,
            state: State::Restoring,
            error: None,
            child: None,
            out: None,
            inbox: rx,
            next: 0,
            wanted: HashMap::new(),
            docs: HashMap::new(),
            elsewhere: HashMap::new(),
            queued: vec![],
            replies: vec![],
            project,
            fresh_marks: vec![],
            language: "csharp".into(),
            name: "C#".into(),
            roslyn: true,
            whole_project: false,
            legend: vec![],
            triggers: vec![],
        }
    }

    pub fn start_generic(
        program: PathBuf,
        args: Vec<String>,
        root: PathBuf,
        language: &str,
        name: &str,
        wake: impl Fn() + Send + 'static,
    ) -> Server {
        let (tx, rx) = mpsc::channel();
        let folder = root.clone();
        std::thread::spawn(move || {
            let tell = |s: Start| {
                let ok = tx.send(s).is_ok();
                wake();
                ok
            };
            tell(Start::State(State::Starting));
            let mut command = crate::quiet_command::quiet_command(&program);
            command.current_dir(&folder).args(&args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
            let mut child = match command.spawn() {
                Ok(c) => c,
                Err(e) => {
                    tell(Start::Error(format!("Could not start {}: {e}", program.display())));
                    tell(Start::Closed);
                    return;
                }
            };
            let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
                let _ = child.kill();
                return;
            };
            if !converse(child, stdin, stdout, &tell) {
                return;
            }
            tell(Start::Closed);
        });
        Server {
            root: root.clone(),
            state: State::Starting,
            error: None,
            child: None,
            out: None,
            inbox: rx,
            next: 0,
            wanted: HashMap::new(),
            docs: HashMap::new(),
            elsewhere: HashMap::new(),
            queued: vec![],
            replies: vec![],
            project: root,
            fresh_marks: vec![],
            language: language.to_string(),
            name: name.to_string(),
            roslyn: false,
            whole_project: false,
            legend: vec![],
            triggers: vec![],
        }
    }

    fn send(&self, mut message: Value) {
        if let Some(out) = &self.out {
            message["jsonrpc"] = json!("2.0");
            let _ = out.send(message);
        }
    }
    fn notify(&mut self, method: &str, params: Value) {
        let m = json!({"method": method, "params": params});
        if matches!(self.state, State::Loading | State::Ready) {
            self.send(m);
        } else {
            self.queued.push(m);
        }
    }
    fn ask(&mut self, method: &str, params: Value, want: Want) {
        self.next += 1;
        let id = self.next;
        self.wanted.insert(id, want);
        self.send(json!({"id": id, "method": method, "params": params}));
    }

    pub fn ready(&self) -> bool {
        self.state == State::Ready
    }
    pub fn completing(&self) -> bool {
        self.wanted.values().any(|w| matches!(w, Want::Completion(..)))
    }
    pub fn status(&self) -> String {
        if let Some(e) = &self.error {
            return e.clone();
        }
        let what = match self.state {
            State::Restoring => "getting packages…",
            State::Starting => "starting the checker…",
            State::Loading => "reading your code…",
            State::Ready => "ready",
            State::Stopped => "the checker stopped",
        };
        format!("{}: {what}", self.name)
    }

    pub fn sync(&mut self, file: &Path, text: &str) {
        let target = of_path(file);
        match self.docs.get_mut(file) {
            None => {
                self.docs.insert(
                    file.to_path_buf(),
                    Doc {
                        version: 1,
                        text: text.to_string(),
                        marks: self.elsewhere.remove(file).unwrap_or_default(),
                        due: Some(Instant::now()),
                    },
                );
                self.notify(
                    "textDocument/didOpen",
                    json!({"textDocument": {"uri": target, "languageId": self.language.clone(), "version": 1, "text": text}}),
                );
            }
            Some(d) if d.text != text => {
                let end = end_of(&d.text);
                d.version += 1;
                d.text = text.to_string();
                d.due = Some(Instant::now() + Duration::from_millis(300));
                let version = d.version;
                // Roslyn ignores a didChange without a range: always send the whole old range.
                self.notify("textDocument/didChange", json!({"textDocument": {"uri": target, "version": version}, "contentChanges": [{"range": {"start": {"line": 0, "character": 0}, "end": {"line": end.0, "character": end.1}}, "text": text}]}));
            }
            _ => {}
        }
    }
    pub fn saved(&mut self, file: &Path) {
        if self.docs.contains_key(file) {
            self.notify("textDocument/didSave", json!({"textDocument": {"uri": of_path(file)}}));
            self.recheck();
        }
    }
    pub fn close(&mut self, file: &Path) {
        if let Some(doc) = self.docs.remove(file) {
            // Such a server speaks up again only when they change.
            if self.whole_project && !doc.marks.is_empty() {
                self.elsewhere.insert(file.to_path_buf(), doc.marks);
            }
            self.notify("textDocument/didClose", json!({"textDocument": {"uri": of_path(file)}}));
        }
    }
    /// Tells the server what every file it knows holds now; `text_of` says None for one that is closed.
    pub fn sync_all(&mut self, text_of: impl Fn(&Path) -> Option<String>) {
        for file in self.docs.keys().cloned().collect::<Vec<_>>() {
            match text_of(&file) {
                Some(text) => self.sync(&file, &text),
                None => self.close(&file),
            }
        }
    }
    fn asked(&self) -> Asked {
        Asked::of(self.docs.iter().map(|(file, d)| (file.as_path(), d.text.as_str())))
    }
    pub fn recheck(&mut self) {
        for d in self.docs.values_mut() {
            d.due = Some(Instant::now());
        }
    }
    /// The marks of the files that are not open here, from a server that looks at the whole project.
    pub fn marks_elsewhere(&self) -> impl Iterator<Item = (&PathBuf, &Vec<Mark>)> {
        self.elsewhere.iter()
    }
    pub fn suggests_after(&self, letter: char) -> bool {
        self.triggers.contains(&letter)
    }
    pub fn marks(&self, file: &Path) -> &[Mark] {
        self.docs.get(file).map_or(&[], |d| d.marks.as_slice())
    }

    fn at(&self, file: &Path, line: usize, col: usize) -> Value {
        let units = self.docs.get(file).map_or(col as u32, |d| to_utf16(&d.text, line, col));
        json!({"textDocument": {"uri": of_path(file)}, "position": {"line": line, "character": units}})
    }
    pub fn complete(&mut self, file: &Path, line: usize, col: usize, cursor: usize, trigger: Option<char>) {
        if !self.ready() {
            return;
        }
        self.wanted.retain(|_, w| !matches!(w, Want::Completion(..)));
        let text = self.docs.get(file).map_or_else(String::new, |d| d.text.clone());
        let mut params = self.at(file, line, col);
        params["context"] = match trigger {
            Some(c) => json!({"triggerKind": 2, "triggerCharacter": c.to_string()}),
            None => json!({"triggerKind": 1}),
        };
        self.ask("textDocument/completion", params, Want::Completion(file.to_path_buf(), text, cursor));
    }
    pub fn resolve(&mut self, file: &Path, item: &Value) {
        if self.ready() {
            let text = self.docs.get(file).map_or_else(String::new, |d| d.text.clone());
            self.ask("completionItem/resolve", item.clone(), Want::Resolve(file.to_path_buf(), text));
        }
    }
    pub fn hover(&mut self, file: &Path, line: usize, col: usize, key: (u64, usize)) {
        if self.ready() {
            let p = self.at(file, line, col);
            let method = if self.language == crate::lang::dot_ember::EXT { "ember/hover" } else { "textDocument/hover" };
            self.ask(method, p, Want::Hover(file.to_path_buf(), key));
        }
    }
    pub fn signature(&mut self, file: &Path, line: usize, col: usize) {
        if self.ready() {
            self.wanted.retain(|_, w| !matches!(w, Want::Signature(_)));
            let p = self.at(file, line, col);
            self.ask("textDocument/signatureHelp", p, Want::Signature(file.to_path_buf()));
        }
    }
    pub fn definition(&mut self, file: &Path, line: usize, col: usize, tell: bool) {
        if self.ready() {
            let p = self.at(file, line, col);
            self.ask("textDocument/definition", p, Want::Definition(tell));
        }
    }
    pub fn references(&mut self, file: &Path, line: usize, col: usize, word: &str) {
        if self.ready() {
            let mut p = self.at(file, line, col);
            p["context"] = json!({"includeDeclaration": true});
            self.ask("textDocument/references", p, Want::References(word.to_string()));
        }
    }
    pub fn implementations(&mut self, file: &Path, line: usize, col: usize, word: &str) {
        if self.ready() {
            let p = self.at(file, line, col);
            self.ask("textDocument/implementation", p, Want::Places(format!("Where {word} is implemented")));
        }
    }
    pub fn callers(&mut self, file: &Path, line: usize, col: usize, word: &str) {
        if self.ready() {
            let p = self.at(file, line, col);
            self.ask("textDocument/prepareCallHierarchy", p, Want::PrepareCalls(word.to_string()));
        }
    }
    pub fn types(&mut self, file: &Path, line: usize, col: usize, word: &str, derived: bool) {
        if self.ready() {
            let p = self.at(file, line, col);
            self.ask("textDocument/prepareTypeHierarchy", p, Want::PrepareTypes(word.to_string(), derived));
        }
    }
    pub fn symbols(&mut self, query: &str) {
        if self.ready() {
            self.ask("workspace/symbol", json!({"query": query}), Want::Symbols(query.to_string()));
        }
    }
    pub fn semantic_tokens(&mut self, file: &Path, hash: u64) {
        if self.ready() && !self.legend.is_empty() && self.docs.contains_key(file) {
            self.wanted.retain(|_, w| !matches!(w, Want::Tokens(f, _) if f == file));
            self.ask(
                "textDocument/semanticTokens/full",
                json!({"textDocument": {"uri": of_path(file)}}),
                Want::Tokens(file.to_path_buf(), hash),
            );
        }
    }
    pub fn rename(&mut self, file: &Path, line: usize, col: usize, to: &str) {
        if self.ready() {
            let mut p = self.at(file, line, col);
            p["newName"] = json!(to);
            let asked = self.asked();
            self.ask("textDocument/rename", p, Want::Rename(asked));
        }
    }
    pub fn format(&mut self, file: &Path, tab: u32) {
        if self.ready() {
            let asked = self.asked();
            self.ask(
                "textDocument/formatting",
                json!({"textDocument": {"uri": of_path(file)}, "options": {"tabSize": tab, "insertSpaces": true}}),
                Want::Format(file.to_path_buf(), asked),
            );
        }
    }
    /// The answer to `format` is no longer wanted.
    pub fn forget_format(&mut self) {
        self.wanted.retain(|_, w| !matches!(w, Want::Format(..)));
    }
    pub fn actions(&mut self, file: &Path, line: usize, col: usize) {
        if !self.ready() {
            return;
        }
        let units = self.docs.get(file).map_or(col as u32, |d| to_utf16(&d.text, line, col));
        let here: Vec<Value> = self.marks(file).iter().filter(|m| m.line as usize == line).map(|m| m.raw.clone()).collect();
        let range = here.first().map_or_else(
            || json!({"start": {"line": line, "character": units}, "end": {"line": line, "character": units}}),
            |d| d["range"].clone(),
        );
        let asked = self.asked();
        self.ask(
            "textDocument/codeAction",
            json!({"textDocument": {"uri": of_path(file)}, "range": range, "context": {"diagnostics": here, "triggerKind": 1}}),
            Want::Actions(file.to_path_buf(), asked),
        );
    }
    pub fn organize(&mut self, file: &Path) {
        if !self.ready() {
            return;
        }
        let end = self.docs.get(file).map(|d| end_of(&d.text)).unwrap_or((0, 0));
        let asked = self.asked();
        self.ask(
            "textDocument/codeAction",
            json!({"textDocument": {"uri": of_path(file)}, "range": {"start": {"line": 0, "character": 0}, "end": {"line": end.0, "character": end.1}}, "context": {"diagnostics": [], "only": ["source.organizeImports"], "triggerKind": 1}}),
            Want::Organize(asked),
        );
    }
    /// `asked` comes with the list the action is from.
    pub fn run_action(&mut self, action: &Value, asked: Asked) {
        let title = action["title"].as_str().unwrap_or("change").to_string();
        if action.get("edit").is_some() {
            let edits = workspace_edits(&action["edit"]);
            self.replies.push(Reply::Applied { title, edits, asked });
        } else {
            self.ask("codeAction/resolve", action.clone(), Want::Action(title, asked));
        }
    }

    pub fn poll(&mut self) -> Vec<Reply> {
        while let Ok(event) = self.inbox.try_recv() {
            match event {
                Start::State(s) => self.state = s,
                Start::Error(e) => self.error = Some(e),
                Start::Closed => {
                    self.state = State::Stopped;
                    self.wanted.clear();
                }
                Start::Running(child, out) => {
                    self.child = Some(child);
                    self.out = Some(out);
                    let folder = of_path(&self.root);
                    let name = self.root.file_name().map_or_else(|| "game".into(), |n| n.to_string_lossy().into_owned());
                    self.ask("initialize", json!({"processId": std::process::id(), "rootUri": folder, "workspaceFolders": [{"uri": folder, "name": name}], "capabilities": capabilities()}), Want::Initialize);
                }
                Start::Message(m) => self.receive(m),
            }
        }
        if self.ready() && self.roslyn {
            let now = Instant::now();
            let due: Vec<(PathBuf, i64)> = self
                .docs
                .iter_mut()
                .filter(|(_, d)| d.due.is_some_and(|t| t <= now))
                .map(|(p, d)| {
                    d.due = None;
                    (p.clone(), d.version)
                })
                .collect();
            for (file, version) in due {
                self.ask("textDocument/diagnostic", json!({"textDocument": {"uri": of_path(&file)}}), Want::Diagnostics(file, version));
            }
        }
        std::mem::take(&mut self.replies)
    }

    pub fn busy(&self) -> bool {
        !matches!(self.state, State::Ready | State::Stopped) || !self.wanted.is_empty() || self.docs.values().any(|d| d.due.is_some())
    }

    fn receive(&mut self, m: Value) {
        if let Some(method) = m["method"].as_str() {
            if let Some(id) = m.get("id") {
                let result = if method == "workspace/configuration" {
                    Value::Array(
                        m["params"]["items"]
                            .as_array()
                            .map(|a| a.iter().map(|i| setting(i["section"].as_str().unwrap_or_default())).collect())
                            .unwrap_or_default(),
                    )
                } else {
                    Value::Null
                };
                self.send(json!({"id": id, "result": result}));
                if method == "workspace/diagnostic/refresh" {
                    self.recheck();
                }
            } else if method == "textDocument/publishDiagnostics" {
                let Some(file) = m["params"]["uri"].as_str().and_then(to_path) else { return };
                if let Some(doc) = self.docs.get_mut(&file) {
                    let text = doc.text.clone();
                    doc.marks = marks_of(&m["params"]["diagnostics"], &text, self.whole_project);
                    if self.state != State::Ready {
                        // Packages are still being fetched or the project is still loading: "name does not exist" would be a false alarm.
                        doc.marks.retain(|mark| !UNRESOLVED_WHILE_LOADING.contains(&mark.code.as_str()));
                    }
                    self.fresh_marks.push(file);
                } else if self.whole_project {
                    let text = std::fs::read_to_string(&file).unwrap_or_default();
                    let marks = marks_of(&m["params"]["diagnostics"], &text, true);
                    if marks.is_empty() {
                        self.elsewhere.remove(&file);
                    } else {
                        self.elsewhere.insert(file.clone(), marks);
                    }
                    self.fresh_marks.push(file);
                }
            } else if method == "window/showMessage" {
                let message = m["params"]["message"].as_str().unwrap_or_default().to_string();
                // 1 is an error, 2 a warning, the others are news.
                if let Some(kind @ 1..=2) = m["params"]["type"].as_u64() {
                    self.replies.push(Reply::Told { warning: kind == 2, message });
                }
            } else if method == "workspace/projectInitializationComplete" {
                self.state = State::Ready;
                self.recheck();
            }
            return;
        }
        let Some(want) = m["id"].as_i64().and_then(|id| self.wanted.remove(&id)) else { return };
        if let Some(error) = m.get("error") {
            let what = match want {
                Want::Rename(_) => "rename",
                Want::Format(..) => "format",
                Want::Action(..) => "apply that fix",
                Want::Places(_) => "find where it is implemented",
                Want::PrepareCalls(_) => "list callers",
                Want::PrepareTypes(..) => "list related types",
                Want::Symbols(_) => "search symbols",
                _ => return,
            };
            let message = match error["message"].as_str() {
                _ if error["code"] == TEXT_CHANGED => "the text changed meanwhile. Try again",
                said => said.unwrap_or("unknown error"),
            };
            self.replies.push(Reply::Failed { what, message: message.to_string() });
            return;
        }
        let r = &m["result"];
        match want {
            Want::Initialize => {
                self.legend = crate::util::json::strings(&r["capabilities"]["semanticTokensProvider"]["legend"]["tokenTypes"]);
                let after = crate::util::json::strings(&r["capabilities"]["completionProvider"]["triggerCharacters"]);
                self.triggers = after.iter().filter_map(|t| t.chars().next()).collect();
                self.send(json!({"method": "initialized", "params": {}}));
                if self.roslyn {
                    let sln = self.project.extension().is_some_and(|e| e == "sln" || e == "slnx");
                    if sln {
                        self.send(json!({"method": "solution/open", "params": {"solution": of_path(&self.project)}}));
                    } else {
                        self.send(json!({"method": "project/open", "params": {"projects": [of_path(&self.project)]}}));
                    }
                    self.state = State::Loading;
                } else {
                    self.state = State::Ready;
                }
                for queued in std::mem::take(&mut self.queued) {
                    self.send(queued);
                }
            }
            Want::Diagnostics(file, version) => {
                let Some(doc) = self.docs.get_mut(&file) else { return };
                if doc.version != version || r["kind"] == "unchanged" {
                    return;
                }
                let text = doc.text.clone();
                doc.marks = marks_of(&r["items"], &text, self.whole_project);
                doc.marks.sort_by_key(|m| (m.severity, m.line, m.col));
                self.fresh_marks.push(file);
            }
            Want::Completion(file, text, cursor) => {
                let list = r["items"].as_array().or_else(|| r.as_array()).cloned().unwrap_or_default();
                let items = list.iter().map(|i| suggestion(i, &r["itemDefaults"])).collect();
                self.replies.push(Reply::Completion { file, text, cursor, items });
            }
            Want::Resolve(file, text) => {
                let edits = edits_of(&r["additionalTextEdits"]);
                if !edits.is_empty() {
                    self.replies.push(Reply::Extra { file, text, edits });
                }
            }
            Want::Hover(file, key) => {
                let text = r["contents"]["value"]
                    .as_str()
                    .or_else(|| r["contents"].as_str())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());
                let tip = blocks_of(r).or(text.map(Tip::Plain));
                self.replies.push(Reply::Hover { file, key, tip });
            }
            Want::Signature(file) => {
                let active = r["activeSignature"].as_u64().unwrap_or(0) as usize;
                let text = r["signatures"].as_array().and_then(|a| {
                    a.get(active).or_else(|| a.first()).map(|s| {
                        let mut t = s["label"].as_str().unwrap_or_default().to_string();
                        let k = s["activeParameter"].as_u64().or_else(|| r["activeParameter"].as_u64()).unwrap_or(0) as usize;
                        if let Some(p) = s["parameters"].as_array().and_then(|p| p.get(k)).and_then(|p| p["label"].as_str()) {
                            t.push_str(&format!("\nnow: {p}"));
                        }
                        if a.len() > 1 {
                            t.push_str(&format!("\n{} versions", a.len()));
                        }
                        t
                    })
                });
                self.replies.push(Reply::Signature { file, text });
            }
            Want::Definition(_) if page_of(r).is_some() => self.replies.extend(page_of(r).map(Reply::Page)),
            Want::Definition(tell) => self.replies.push(Reply::Definition { spots: spots_of(r), tell }),
            Want::References(word) => self.replies.push(Reply::References { word, spots: spots_of(r) }),
            Want::Rename(asked) => self.replies.push(Reply::Renamed { edits: workspace_edits(r), asked }),
            Want::Format(file, asked) => self.replies.push(Reply::Formatted { file, edits: edits_of(r), asked }),
            Want::Actions(file, asked) => {
                let actions = r
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|a| a.get("disabled").is_none() && (a.get("edit").is_some() || a.get("data").is_some()))
                    .collect();
                self.replies.push(Reply::Actions { file, actions, asked });
            }
            Want::Organize(asked) => {
                let list = r.as_array().cloned().unwrap_or_default();
                match list.into_iter().find(|a| a.get("edit").is_some() || a.get("data").is_some()) {
                    Some(a) => self.run_action(&a, asked),
                    None => self.replies.push(Reply::Failed { what: "sort usings", message: "nothing to remove or sort".into() }),
                }
            }
            Want::Action(title, asked) => {
                self.replies.push(Reply::Applied { title, edits: workspace_edits(&r["edit"]), asked });
            }
            Want::Places(title) => {
                let spots = if r.get("from").is_some() || r.as_array().is_some_and(|a| a.first().is_some_and(|x| x.get("from").is_some())) {
                    hierarchy_spots(r)
                } else if r.as_array().is_some_and(|a| a.first().is_some_and(|x| x.get("selectionRange").is_some())) {
                    r.as_array().map(|a| a.iter().filter_map(item_spot).collect()).unwrap_or_default()
                } else {
                    spots_of(r)
                };
                self.replies.push(Reply::Places { title, spots });
            }
            Want::PrepareCalls(word) => match r.as_array().and_then(|a| a.first()).cloned() {
                Some(item) => self.ask("callHierarchy/incomingCalls", json!({"item": item}), Want::Places(format!("What calls {word}"))),
                None => self.replies.push(Reply::Places { title: format!("What calls {word}"), spots: vec![] }),
            },
            Want::PrepareTypes(word, derived) => {
                let title = if derived { format!("Types based on {word}") } else { format!("What {word} is based on") };
                match r.as_array().and_then(|a| a.first()).cloned() {
                    Some(item) => {
                        let method = if derived { "typeHierarchy/subtypes" } else { "typeHierarchy/supertypes" };
                        self.ask(method, json!({"item": item}), Want::Places(title));
                    }
                    None => self.replies.push(Reply::Places { title, spots: vec![] }),
                }
            }
            Want::Symbols(query) => self.replies.push(Reply::Symbols { query, items: symbols_of(r) }),
            Want::Tokens(file, hash) => {
                let Some(doc) = self.docs.get(&file) else { return };
                let data: Vec<u32> =
                    r["data"].as_array().map(|a| a.iter().filter_map(|v| v.as_u64().map(|n| n as u32)).collect()).unwrap_or_default();
                let spans = decode_tokens(&data, &self.legend, &doc.text);
                self.replies.push(Reply::Tokens { file, hash, spans });
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/services/csharp/server/tests.rs"]
mod tests;
