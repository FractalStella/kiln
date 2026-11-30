use super::Setup;
use serde_json::{json, Value};
use std::{collections::HashMap, io::{BufRead, BufReader, Read, Write}, path::{Path, PathBuf}, process::{Child, Stdio}, sync::mpsc, time::{Duration, Instant}};

pub const QUIET_CODES: [&str; 2] = ["CA1050", "IDE0130"];

#[derive(Clone, Debug, PartialEq)]
pub struct Mark { pub line: u32, pub col: u32, pub end_line: u32, pub end: u32, pub severity: u8, pub code: String, pub message: String, pub raw: Value }
#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion { pub label: String, pub insert: String, pub detail: String, pub kind: char, pub sort: String, pub filter: String, pub raw: Value }
#[derive(Clone, Debug, PartialEq)]
pub struct Spot { pub file: PathBuf, pub line: u32, pub col: u32 }
#[derive(Clone, Debug, PartialEq)]
pub struct Edit { pub from: (u32, u32), pub to: (u32, u32), pub text: String }
pub type FileEdits = Vec<(PathBuf, Vec<Edit>)>;

#[derive(Clone, Debug)]
pub enum Reply {
    Completion { file: PathBuf, text: String, cursor: usize, items: Vec<Suggestion> },
    Extra { file: PathBuf, edits: Vec<Edit> },
    Hover { file: PathBuf, key: (u64, usize), text: Option<String> },
    Signature { file: PathBuf, text: Option<String> },
    Definition { spots: Vec<Spot>, tell: bool },
    References { word: String, spots: Vec<Spot> },
    Renamed { edits: FileEdits },
    Formatted { file: PathBuf, edits: Vec<Edit> },
    Actions { file: PathBuf, actions: Vec<Value> },
    Applied { title: String, edits: FileEdits },
    Failed { what: &'static str, message: String },
}

enum Want { Initialize, Diagnostics(PathBuf, i64), Completion(PathBuf, String, usize), Resolve(PathBuf), Hover(PathBuf, (u64, usize)), Signature(PathBuf), Definition(bool), References(String), Rename, Format(PathBuf), Actions(PathBuf), Action(String) }

struct Doc { version: i64, text: String, marks: Vec<Mark>, due: Option<Instant> }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State { Restoring, Starting, Loading, Ready, Stopped }

pub fn uri(path: &Path) -> String {
    let mut out = String::from("file://");
    let text = path.to_string_lossy().replace('\\', "/");
    if !text.starts_with('/') { out.push('/'); }
    for b in text.bytes() { if b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~' | b':') { out.push(b as char); } else { out.push_str(&format!("%{b:02X}")); } }
    out
}

pub fn path_of(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?; let raw = rest.as_bytes(); let mut out = vec![]; let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'%' && i + 2 < raw.len() && let Some(v) = std::str::from_utf8(&raw[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) { out.push(v); i += 3; continue; }
        out.push(raw[i]); i += 1;
    }
    let mut text = String::from_utf8(out).ok()?;
    if cfg!(windows) && text.len() > 2 && text.as_bytes()[0] == b'/' && text.as_bytes()[2] == b':' { text.remove(0); }
    Some(PathBuf::from(text))
}

pub fn to_utf16(text: &str, line: usize, col: usize) -> u32 { text.split('\n').nth(line).map_or(col, |l| l.chars().take(col).map(char::len_utf16).sum()) as u32 }
pub fn from_utf16(text: &str, line: u32, units: u32) -> u32 {
    let Some(l) = text.split('\n').nth(line as usize) else { return units };
    let (mut seen, mut chars) = (0u32, 0u32);
    for c in l.chars() { if seen >= units { break; } seen += c.len_utf16() as u32; chars += 1; }
    chars
}

pub fn end_of(text: &str) -> (u32, u32) { let line = text.matches('\n').count(); let last = text.rsplit('\n').next().unwrap_or_default(); (line as u32, last.encode_utf16().count() as u32) }

pub fn offset(text: &str, line: u32, units: u32) -> usize {
    let mut at = 0;
    for (i, l) in text.split_inclusive('\n').enumerate() {
        if i as u32 == line { let mut seen = 0; for (b, c) in l.char_indices() { if seen >= units || c == '\n' || c == '\r' { return at + b; } seen += c.len_utf16() as u32; } return at + l.len(); }
        at += l.len();
    }
    text.len()
}

pub fn apply(text: &str, edits: &[Edit]) -> String {
    let mut spans: Vec<(usize, usize, usize, &str)> = edits.iter().enumerate().map(|(k, e)| (offset(text, e.from.0, e.from.1), offset(text, e.to.0, e.to.1), k, e.text.as_str())).collect();
    spans.sort_by_key(|s| (s.0, s.1, s.2));
    let mut out = String::new(); let mut done = 0;
    for (a, b, _, insert) in spans { if a < done { continue; } out.push_str(&text[done..a]); out.push_str(insert); done = b.max(a); }
    out.push_str(&text[done..]); out
}

fn position(v: &Value) -> (u32, u32) { (v["line"].as_u64().unwrap_or(0) as u32, v["character"].as_u64().unwrap_or(0) as u32) }
fn edit_of(v: &Value) -> Option<Edit> { let range = v.get("range").or_else(|| v.get("replace"))?; Some(Edit { from: position(&range["start"]), to: position(&range["end"]), text: v["newText"].as_str()?.to_string() }) }
fn edits_of(v: &Value) -> Vec<Edit> { v.as_array().map(|a| a.iter().filter_map(edit_of).collect()).unwrap_or_default() }

pub fn workspace_edits(v: &Value) -> FileEdits {
    let mut out: FileEdits = vec![];
    if let Some(list) = v["documentChanges"].as_array() { for change in list { if let Some(p) = change["textDocument"]["uri"].as_str().and_then(path_of) { out.push((p, edits_of(&change["edits"]))); } } }
    else if let Some(map) = v["changes"].as_object() { for (k, edits) in map { if let Some(p) = path_of(k) { out.push((p, edits_of(edits))); } } }
    out
}

fn spots_of(v: &Value) -> Vec<Spot> {
    let list = match v { Value::Array(a) => a.clone(), Value::Object(_) => vec![v.clone()], _ => vec![] };
    list.iter().filter_map(|l| { let target = l["uri"].as_str().or_else(|| l["targetUri"].as_str())?; let range = l.get("range").or_else(|| l.get("targetSelectionRange"))?; let (line, col) = position(&range["start"]); Some(Spot { file: path_of(target)?, line, col }) }).collect()
}

pub fn kind_letter(kind: u64) -> char { match kind { 2 | 4 => 'm', 3 => 'f', 5 | 6 | 10 => 'v', 7 | 8 | 13 | 22 | 25 => 't', 14 => 'k', 20 | 21 => 'p', 23 => 's', _ => ' ' } }

fn suggestion(item: &Value, defaults: &Value) -> Suggestion {
    let mut raw = item.clone();
    if raw.get("data").is_none() && let Some(d) = defaults.get("data") { raw["data"] = d.clone(); }
    let label = item["label"].as_str().unwrap_or_default().to_string();
    let insert = item["textEdit"]["newText"].as_str().or_else(|| item["textEditText"].as_str()).or_else(|| item["insertText"].as_str()).unwrap_or(&label).to_string();
    let detail = item["labelDetails"]["description"].as_str().or_else(|| item["detail"].as_str()).unwrap_or_default().to_string();
    let sort = item["sortText"].as_str().unwrap_or(&label).to_string(); let filter = item["filterText"].as_str().unwrap_or(&label).to_string();
    Suggestion { label, insert, detail, kind: kind_letter(item["kind"].as_u64().unwrap_or(0)), sort, filter, raw }
}

pub fn match_rank(filter: &str, typed: &str) -> Option<u8> {
    if typed.is_empty() { return Some(0); }
    if filter.starts_with(typed) { return Some(0); }
    let (f, t) = (filter.to_lowercase(), typed.to_lowercase());
    if f.starts_with(&t) { return Some(1); }
    let capitals: String = filter.chars().enumerate().filter(|(i, c)| *i == 0 || c.is_uppercase()).map(|(_, c)| c.to_ascii_lowercase()).collect();
    if capitals.starts_with(&t) { return Some(2); }
    if t.chars().count() > 2 && f.contains(&t) { return Some(3); }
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
        "completion.dotnet_show_completion_items_from_unimported_namespaces" | "completion.dotnet_show_name_completion_suggestions" | "completion.dotnet_provide_regex_completions" | "symbol_search.dotnet_search_reference_assemblies" => json!(true),
        "background_analysis.dotnet_analyzer_diagnostics_scope" | "background_analysis.dotnet_compiler_diagnostics_scope" => json!("openFiles"),
        _ => Value::Null,
    }
}

fn capabilities() -> Value {
    json!({"workspace": {"configuration": true, "workspaceFolders": true, "diagnostics": {"refreshSupport": true}, "workspaceEdit": {"documentChanges": true}},
        "textDocument": {"diagnostic": {"dynamicRegistration": true}, "synchronization": {"didSave": true},
            "completion": {"completionItem": {"snippetSupport": false, "labelDetailsSupport": true, "resolveSupport": {"properties": ["additionalTextEdits", "documentation", "detail"]}}, "completionList": {"itemDefaults": ["data", "editRange"]}},
            "hover": {"contentFormat": ["plaintext"]}, "signatureHelp": {"signatureInformation": {"parameterInformation": {"labelOffsetSupport": false}}},
            "codeAction": {"codeActionLiteralSupport": {"codeActionKind": {"valueSet": ["quickfix", "refactor", "source"]}}, "resolveSupport": {"properties": ["edit"]}, "dataSupport": true}}})
}

fn read_message<R: BufRead>(r: &mut R) -> Option<Value> {
    let mut length = 0usize;
    loop { let mut line = String::new(); if r.read_line(&mut line).ok()? == 0 { return None; } let t = line.trim(); if t.is_empty() { break; } if let Some(v) = t.to_ascii_lowercase().strip_prefix("content-length:") { length = v.trim().parse().ok()?; } }
    let mut body = vec![0u8; length]; r.read_exact(&mut body).ok()?; serde_json::from_slice(&body).ok()
}

enum Start { State(State), Running(Child, mpsc::Sender<Value>), Message(Value), Error(String), Closed }

pub struct Server {
    pub root: PathBuf, pub state: State, pub error: Option<String>,
    child: Option<Child>, out: Option<mpsc::Sender<Value>>, inbox: mpsc::Receiver<Start>,
    next: i64, wanted: HashMap<i64, Want>, docs: HashMap<PathBuf, Doc>, queued: Vec<Value>, replies: Vec<Reply>,
    project: PathBuf, pub fresh_marks: Vec<PathBuf>,
}

impl Drop for Server { fn drop(&mut self) { if let Some(mut c) = self.child.take() { let _ = c.kill(); let _ = c.wait(); } } }

impl Server {
    pub fn start(setup: Setup, root: PathBuf, project: PathBuf, wake: impl Fn() + Send + 'static) -> Server {
        let (tx, rx) = mpsc::channel();
        let (folder, file) = (root.clone(), project.clone());
        std::thread::spawn(move || {
            let tell = |s: Start| { let ok = tx.send(s).is_ok(); wake(); ok };
            tell(Start::State(State::Restoring));
            match setup.command().current_dir(&folder).arg("restore").arg(&file).arg("-v").arg("quiet").output() {
                Ok(out) if !out.status.success() => { let text = String::from_utf8_lossy(&out.stdout).into_owned(); tell(Start::Error(format!("Could not get the project's packages: {}", text.lines().find(|l| l.contains("error")).unwrap_or("see the build output")))); }
                Err(e) => { tell(Start::Error(format!("Could not start the .NET SDK: {e}"))); tell(Start::Closed); return; }
                _ => {}
            }
            tell(Start::State(State::Starting));
            let logs = setup.root.join("logs");
            let mut command = setup.command();
            command.current_dir(&folder).arg(setup.language_server()).args(["--stdio", "--logLevel", "Warning", "--telemetryLevel", "off", "--extensionLogDirectory"]).arg(&logs).arg("--clientProcessId").arg(std::process::id().to_string()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
            let mut child = match command.spawn() { Ok(c) => c, Err(e) => { tell(Start::Error(format!("Could not start the C# checker: {e}"))); tell(Start::Closed); return; } };
            let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else { let _ = child.kill(); return };
            let last = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
            let errors = child.stderr.take().map(|pipe| { let last = last.clone(); std::thread::spawn(move || { for line in BufReader::new(pipe).lines().map_while(Result::ok) { if !line.trim().is_empty() && !line.trim_start().starts_with("at ") && let Ok(mut l) = last.lock() { *l = line.trim().chars().take(200).collect(); } } }) });
            let (send, sends) = mpsc::channel::<Value>();
            std::thread::spawn(move || { for message in sends { let body = message.to_string(); if write!(stdin, "Content-Length: {}\r\n\r\n{}", body.len(), body).and_then(|_| stdin.flush()).is_err() { break; } } });
            if !tell(Start::Running(child, send)) { return; }
            let mut reader = BufReader::new(stdout);
            while let Some(m) = read_message(&mut reader) { if !tell(Start::Message(m)) { return; } }
            if let Some(t) = errors { let _ = t.join(); }
            if let Some(why) = last.lock().ok().filter(|l| !l.is_empty()).map(|l| l.clone()) { tell(Start::Error(format!("C#: the checker stopped: {why}"))); }
            tell(Start::Closed);
        });
        Server { root, state: State::Restoring, error: None, child: None, out: None, inbox: rx, next: 0, wanted: HashMap::new(), docs: HashMap::new(), queued: vec![], replies: vec![], project, fresh_marks: vec![] }
    }

    fn send(&self, mut message: Value) { if let Some(out) = &self.out { message["jsonrpc"] = json!("2.0"); let _ = out.send(message); } }
    fn notify(&mut self, method: &str, params: Value) { let m = json!({"method": method, "params": params}); if matches!(self.state, State::Loading | State::Ready) { self.send(m); } else { self.queued.push(m); } }
    fn ask(&mut self, method: &str, params: Value, want: Want) { self.next += 1; let id = self.next; self.wanted.insert(id, want); self.send(json!({"id": id, "method": method, "params": params})); }

    pub fn ready(&self) -> bool { self.state == State::Ready }
    pub fn completing(&self) -> bool { self.wanted.values().any(|w| matches!(w, Want::Completion(..))) }
    pub fn status(&self) -> String {
        if let Some(e) = &self.error { return e.clone(); }
        match self.state { State::Restoring => "C#: getting packages…", State::Starting => "C#: starting the checker…", State::Loading => "C#: reading your game…", State::Ready => "C#: ready", State::Stopped => "C#: the checker stopped" }.to_string()
    }

    pub fn sync(&mut self, file: &Path, text: &str) {
        let target = uri(file);
        match self.docs.get_mut(file) {
            None => { self.docs.insert(file.to_path_buf(), Doc { version: 1, text: text.to_string(), marks: vec![], due: Some(Instant::now()) }); self.notify("textDocument/didOpen", json!({"textDocument": {"uri": target, "languageId": "csharp", "version": 1, "text": text}})); }
            Some(d) if d.text != text => { let end = end_of(&d.text); d.version += 1; d.text = text.to_string(); d.due = Some(Instant::now() + Duration::from_millis(300)); let version = d.version; self.notify("textDocument/didChange", json!({"textDocument": {"uri": target, "version": version}, "contentChanges": [{"range": {"start": {"line": 0, "character": 0}, "end": {"line": end.0, "character": end.1}}, "text": text}]})); }
            _ => {}
        }
    }
    pub fn saved(&mut self, file: &Path) { if self.docs.contains_key(file) { self.notify("textDocument/didSave", json!({"textDocument": {"uri": uri(file)}})); self.recheck(); } }
    pub fn close(&mut self, file: &Path) { if self.docs.remove(file).is_some() { self.notify("textDocument/didClose", json!({"textDocument": {"uri": uri(file)}})); } }
    pub fn recheck(&mut self) { for d in self.docs.values_mut() { d.due = Some(Instant::now()); } }
    pub fn marks(&self, file: &Path) -> &[Mark] { self.docs.get(file).map_or(&[], |d| d.marks.as_slice()) }

    fn at(&self, file: &Path, line: usize, col: usize) -> Value { let units = self.docs.get(file).map_or(col as u32, |d| to_utf16(&d.text, line, col)); json!({"textDocument": {"uri": uri(file)}, "position": {"line": line, "character": units}}) }
    pub fn complete(&mut self, file: &Path, line: usize, col: usize, cursor: usize, trigger: Option<char>) {
        if !self.ready() { return; }
        self.wanted.retain(|_, w| !matches!(w, Want::Completion(..)));
        let text = self.docs.get(file).map_or_else(String::new, |d| d.text.clone());
        let mut params = self.at(file, line, col); params["context"] = match trigger { Some(c) => json!({"triggerKind": 2, "triggerCharacter": c.to_string()}), None => json!({"triggerKind": 1}) };
        self.ask("textDocument/completion", params, Want::Completion(file.to_path_buf(), text, cursor));
    }
    pub fn resolve(&mut self, file: &Path, item: &Value) { if self.ready() { self.ask("completionItem/resolve", item.clone(), Want::Resolve(file.to_path_buf())); } }
    pub fn hover(&mut self, file: &Path, line: usize, col: usize, key: (u64, usize)) { if self.ready() { let p = self.at(file, line, col); self.ask("textDocument/hover", p, Want::Hover(file.to_path_buf(), key)); } }
    pub fn signature(&mut self, file: &Path, line: usize, col: usize) { if self.ready() { self.wanted.retain(|_, w| !matches!(w, Want::Signature(_))); let p = self.at(file, line, col); self.ask("textDocument/signatureHelp", p, Want::Signature(file.to_path_buf())); } }
    pub fn definition(&mut self, file: &Path, line: usize, col: usize, tell: bool) { if self.ready() { let p = self.at(file, line, col); self.ask("textDocument/definition", p, Want::Definition(tell)); } }
    pub fn references(&mut self, file: &Path, line: usize, col: usize, word: &str) { if self.ready() { let mut p = self.at(file, line, col); p["context"] = json!({"includeDeclaration": true}); self.ask("textDocument/references", p, Want::References(word.to_string())); } }
    pub fn rename(&mut self, file: &Path, line: usize, col: usize, to: &str) { if self.ready() { let mut p = self.at(file, line, col); p["newName"] = json!(to); self.ask("textDocument/rename", p, Want::Rename); } }
    pub fn format(&mut self, file: &Path, tab: u32) { if self.ready() { self.ask("textDocument/formatting", json!({"textDocument": {"uri": uri(file)}, "options": {"tabSize": tab, "insertSpaces": true}}), Want::Format(file.to_path_buf())); } }
    pub fn actions(&mut self, file: &Path, line: usize, col: usize) {
        if !self.ready() { return; }
        let units = self.docs.get(file).map_or(col as u32, |d| to_utf16(&d.text, line, col));
        let here: Vec<Value> = self.marks(file).iter().filter(|m| m.line as usize == line).map(|m| m.raw.clone()).collect();
        let range = here.first().map_or_else(|| json!({"start": {"line": line, "character": units}, "end": {"line": line, "character": units}}), |d| d["range"].clone());
        self.ask("textDocument/codeAction", json!({"textDocument": {"uri": uri(file)}, "range": range, "context": {"diagnostics": here, "triggerKind": 1}}), Want::Actions(file.to_path_buf()));
    }
    pub fn run_action(&mut self, action: &Value) {
        let title = action["title"].as_str().unwrap_or("change").to_string();
        if action.get("edit").is_some() { let edits = workspace_edits(&action["edit"]); self.replies.push(Reply::Applied { title, edits }); } else { self.ask("codeAction/resolve", action.clone(), Want::Action(title)); }
    }

    pub fn poll(&mut self) -> Vec<Reply> {
        while let Ok(event) = self.inbox.try_recv() {
            match event {
                Start::State(s) => self.state = s,
                Start::Error(e) => self.error = Some(e),
                Start::Closed => { self.state = State::Stopped; self.wanted.clear(); }
                Start::Running(child, out) => {
                    self.child = Some(child); self.out = Some(out);
                    let folder = uri(&self.root); let name = self.root.file_name().map_or_else(|| "game".into(), |n| n.to_string_lossy().into_owned());
                    self.ask("initialize", json!({"processId": std::process::id(), "rootUri": folder, "workspaceFolders": [{"uri": folder, "name": name}], "capabilities": capabilities()}), Want::Initialize);
                }
                Start::Message(m) => self.receive(m),
            }
        }
        if self.ready() {
            let now = Instant::now();
            let due: Vec<(PathBuf, i64)> = self.docs.iter_mut().filter(|(_, d)| d.due.is_some_and(|t| t <= now)).map(|(p, d)| { d.due = None; (p.clone(), d.version) }).collect();
            for (file, version) in due { self.ask("textDocument/diagnostic", json!({"textDocument": {"uri": uri(&file)}}), Want::Diagnostics(file, version)); }
        }
        std::mem::take(&mut self.replies)
    }

    pub fn busy(&self) -> bool { !matches!(self.state, State::Ready | State::Stopped) || !self.wanted.is_empty() || self.docs.values().any(|d| d.due.is_some()) }

    fn receive(&mut self, m: Value) {
        if let Some(method) = m["method"].as_str() {
            if let Some(id) = m.get("id") {
                let result = if method == "workspace/configuration" { Value::Array(m["params"]["items"].as_array().map(|a| a.iter().map(|i| setting(i["section"].as_str().unwrap_or_default())).collect()).unwrap_or_default()) } else { Value::Null };
                self.send(json!({"id": id, "result": result}));
                if method == "workspace/diagnostic/refresh" { self.recheck(); }
            } else if method == "workspace/projectInitializationComplete" { self.state = State::Ready; self.recheck(); }
            return;
        }
        let Some(want) = m["id"].as_i64().and_then(|id| self.wanted.remove(&id)) else { return };
        if let Some(error) = m.get("error") {
            let what = match want { Want::Rename => "rename", Want::Format(_) => "format", Want::Action(_) => "apply that fix", _ => return };
            self.replies.push(Reply::Failed { what, message: error["message"].as_str().unwrap_or("unknown error").to_string() }); return;
        }
        let r = &m["result"];
        match want {
            Want::Initialize => {
                self.send(json!({"method": "initialized", "params": {}}));
                self.send(json!({"method": "project/open", "params": {"projects": [uri(&self.project)]}}));
                self.state = State::Loading;
                for queued in std::mem::take(&mut self.queued) { self.send(queued); }
            }
            Want::Diagnostics(file, version) => {
                let Some(doc) = self.docs.get_mut(&file) else { return };
                if doc.version != version || r["kind"] == "unchanged" { return; }
                let text = doc.text.clone();
                doc.marks = r["items"].as_array().map(|a| a.iter().filter_map(|d| {
                    let severity = d["severity"].as_u64().unwrap_or(1) as u8; if severity > 3 || QUIET_CODES.iter().any(|q| d["code"].as_str() == Some(q)) { return None; }
                    let (line, a) = position(&d["range"]["start"]); let (end_line, b) = position(&d["range"]["end"]);
                    let code = d["code"].as_str().map(String::from).unwrap_or_else(|| d["code"].as_i64().map(|n| n.to_string()).unwrap_or_default());
                    Some(Mark { line, col: from_utf16(&text, line, a), end_line, end: from_utf16(&text, end_line, b), severity, code, message: d["message"].as_str().unwrap_or_default().to_string(), raw: d.clone() })
                }).collect()).unwrap_or_default();
                doc.marks.sort_by_key(|m| (m.severity, m.line, m.col));
                self.fresh_marks.push(file);
            }
            Want::Completion(file, text, cursor) => {
                let list = r["items"].as_array().or_else(|| r.as_array()).cloned().unwrap_or_default();
                let items = list.iter().map(|i| suggestion(i, &r["itemDefaults"])).collect();
                self.replies.push(Reply::Completion { file, text, cursor, items });
            }
            Want::Resolve(file) => { let edits = edits_of(&r["additionalTextEdits"]); if !edits.is_empty() { self.replies.push(Reply::Extra { file, edits }); } }
            Want::Hover(file, key) => { let text = r["contents"]["value"].as_str().or_else(|| r["contents"].as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()); self.replies.push(Reply::Hover { file, key, text }); }
            Want::Signature(file) => {
                let active = r["activeSignature"].as_u64().unwrap_or(0) as usize;
                let text = r["signatures"].as_array().and_then(|a| a.get(active).or_else(|| a.first()).map(|s| { let mut t = s["label"].as_str().unwrap_or_default().to_string(); let k = s["activeParameter"].as_u64().or_else(|| r["activeParameter"].as_u64()).unwrap_or(0) as usize; if let Some(p) = s["parameters"].as_array().and_then(|p| p.get(k)).and_then(|p| p["label"].as_str()) { t.push_str(&format!("\nnow: {p}")); } if a.len() > 1 { t.push_str(&format!("\n{} versions", a.len())); } t }));
                self.replies.push(Reply::Signature { file, text });
            }
            Want::Definition(tell) => self.replies.push(Reply::Definition { spots: spots_of(r), tell }),
            Want::References(word) => self.replies.push(Reply::References { word, spots: spots_of(r) }),
            Want::Rename => self.replies.push(Reply::Renamed { edits: workspace_edits(r) }),
            Want::Format(file) => self.replies.push(Reply::Formatted { file, edits: edits_of(r) }),
            Want::Actions(file) => { let actions = r.as_array().cloned().unwrap_or_default().into_iter().filter(|a| a.get("disabled").is_none() && (a.get("edit").is_some() || a.get("data").is_some())).collect(); self.replies.push(Reply::Actions { file, actions }); }
            Want::Action(title) => self.replies.push(Reply::Applied { title, edits: workspace_edits(&r["edit"]) }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn until(server: &mut Server, seconds: u64, mut found: impl FnMut(&mut Server, Vec<Reply>) -> bool) -> bool {
        let end = Instant::now() + Duration::from_secs(seconds);
        while Instant::now() < end { let replies = server.poll(); if found(server, replies) { return true; } std::thread::sleep(Duration::from_millis(40)); }
        false
    }

    #[test] #[ignore] fn the_real_checker_completes_lints_and_fixes() {
        let setup = super::super::setup().expect("setup"); assert!(setup.can_edit(), "set KILN_CSHARP_DATA to a folder with dotnet and the checker");
        let root = std::env::temp_dir().join(format!("kiln-cs-live-{}", std::process::id())); let _ = std::fs::remove_dir_all(&root); std::fs::create_dir_all(&root).unwrap();
        let project = root.join("Live.csproj"); std::fs::write(&project, "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup>\n</Project>\n").unwrap();
        let file = root.join("Player.cs");
        let text = "namespace Game;\n\npublic class Player\n{\n    private int _speed = 3;\n    public int Move(int step) => step * _speed;\n    public void Tick()\n    {\n        var sb = new StringBuilder();\n        Mo\n        Move(\n    }\n}\n";
        std::fs::write(&file, text).unwrap();
        let mut server = Server::start(setup, root.clone(), project, || {});
        server.sync(&file, text);
        assert!(until(&mut server, 90, |s, _| s.marks(&file).iter().any(|m| m.code == "CS0246")), "no errors arrived: {}", server.status());
        server.complete(&file, 9, 10, 0, None);
        let mut items = vec![]; assert!(until(&mut server, 30, |_, r| { for x in r { if let Reply::Completion { items: i, .. } = x { items = i; } } !items.is_empty() }));
        assert!(narrow(&items, "Mo", 10).iter().any(|s| s.label == "Move"));
        server.hover(&file, 5, 17, (1, 2)); let mut hover = None; assert!(until(&mut server, 30, |_, r| { for x in r { if let Reply::Hover { text, .. } = x { hover = text; } } hover.is_some() })); assert!(hover.unwrap().contains("Player.Move(int step)"));
        server.signature(&file, 10, 13); let mut sig = None; assert!(until(&mut server, 30, |_, r| { for x in r { if let Reply::Signature { text, .. } = x { sig = text; } } sig.is_some() })); assert!(sig.unwrap().contains("int step"));
        server.definition(&file, 10, 9, true); let mut spots = vec![]; assert!(until(&mut server, 30, |_, r| { for x in r { if let Reply::Definition { spots: s, .. } = x { spots = s; } } !spots.is_empty() })); assert_eq!(spots[0].line, 5);
        server.references(&file, 5, 17, "Move"); let mut refs = vec![]; assert!(until(&mut server, 30, |_, r| { for x in r { if let Reply::References { spots: s, .. } = x { refs = s; } } !refs.is_empty() })); assert!(refs.len() >= 2, "{refs:?}");
        server.rename(&file, 5, 17, "Walk"); let mut renamed: FileEdits = vec![]; assert!(until(&mut server, 30, |_, r| { for x in r { if let Reply::Renamed { edits } = x { renamed = edits; } } !renamed.is_empty() })); assert!(apply(text, &renamed[0].1).contains("int Walk(int step)"));
        server.actions(&file, 8, 21); let mut actions = vec![]; assert!(until(&mut server, 30, |_, r| { for x in r { if let Reply::Actions { actions: a, .. } = x { actions = a; } } !actions.is_empty() }));
        let using = actions.iter().find(|a| a["title"] == "using System.Text;").unwrap_or_else(|| panic!("{:?}", actions.iter().map(|a| a["title"].clone()).collect::<Vec<_>>())).clone();
        server.run_action(&using); let mut applied: FileEdits = vec![]; assert!(until(&mut server, 30, |_, r| { for x in r { if let Reply::Applied { edits, .. } = x { applied = edits; } } !applied.is_empty() }));
        let fixed = apply(text, &applied[0].1); assert!(fixed.contains("using System.Text;"), "{fixed}");
        server.sync(&file, &fixed); let cleared = until(&mut server, 30, |s, _| !s.marks(&file).is_empty() && !s.marks(&file).iter().any(|m| m.message.contains("StringBuilder"))); assert!(cleared, "the fix did not clear the error: {:?}\n{fixed}", server.marks(&file).iter().map(|m| (m.line, m.code.clone())).collect::<Vec<_>>());
        let new_type = fixed.replace("        Mo\n", "        var map = new Dictionar\n");
        server.sync(&file, &new_type); let line = new_type.split('\n').position(|l| l.contains("new Dictionar")).unwrap(); let col = new_type.split('\n').nth(line).unwrap().len();
        std::thread::sleep(Duration::from_millis(600)); server.complete(&file, line, col, 0, None);
        let mut types = vec![]; assert!(until(&mut server, 40, |_, r| { for x in r { if let Reply::Completion { items: i, .. } = x { types = i; } } !types.is_empty() }));
        let found = narrow(&types, "Dictionar", 20); assert!(found.iter().any(|s| s.label.starts_with("Dictionary")), "{:?}", found.iter().map(|s| &s.label).collect::<Vec<_>>());
        drop(server); let _ = std::fs::remove_dir_all(root);
    }

    #[test] fn addresses_survive_the_round_trip() {
        let p = Path::new("/home/a b/My Game #1/Player.cs"); let u = uri(p); assert_eq!(u, "file:///home/a%20b/My%20Game%20%231/Player.cs"); assert_eq!(path_of(&u).unwrap(), p); assert!(path_of("untitled:x").is_none());
    }
    #[test] fn columns_count_the_way_the_server_counts() {
        let t = "a\nvar s = \"🔥x\";\n";
        assert_eq!(to_utf16(t, 1, 10), 11); assert_eq!(from_utf16(t, 1, 11), 10); assert_eq!(&t[offset(t, 1, 11)..offset(t, 1, 12)], "x");
    }
    #[test] fn edits_apply_in_any_order() {
        let t = "class A\n{\n    int x;\n}\n";
        let edits = [Edit { from: (2, 8), to: (2, 9), text: "speed".into() }, Edit { from: (0, 0), to: (0, 0), text: "using Godot;\n\n".into() }, Edit { from: (0, 6), to: (0, 7), text: "B".into() }];
        assert_eq!(apply(t, &edits), "using Godot;\n\nclass B\n{\n    int speed;\n}\n");
        assert_eq!(apply("ab", &[Edit { from: (0, 1), to: (0, 1), text: "1".into() }, Edit { from: (0, 1), to: (0, 1), text: "2".into() }]), "a12b");
    }
    #[test] fn typing_narrows_the_list_like_an_ide() {
        let make = |l: &str| Suggestion { label: l.into(), insert: l.into(), detail: String::new(), kind: 'm', sort: l.into(), filter: l.into(), raw: Value::Null };
        let all: Vec<Suggestion> = ["MoveAndSlide", "MoveAndCollide", "Modulate", "GetNode", "IsOnFloor"].iter().map(|l| make(l)).collect();
        let names = |typed: &str| narrow(&all, typed, 10).into_iter().map(|s| s.label).collect::<Vec<_>>();
        assert_eq!(names("Mov"), ["MoveAndCollide", "MoveAndSlide"]); assert_eq!(names("mas"), ["MoveAndSlide"]); assert_eq!(names("iof"), ["IsOnFloor"]); assert_eq!(names("floor"), ["IsOnFloor"]); assert!(names("zzz").is_empty()); assert_eq!(names("").len(), 5);
    }
    #[test] fn both_shapes_of_workspace_edit_are_read() {
        let one = json!({"documentChanges": [{"textDocument": {"uri": "file:///a.cs"}, "edits": [{"range": {"start": {"line": 1, "character": 2}, "end": {"line": 1, "character": 3}}, "newText": "q"}]}]});
        let two = json!({"changes": {"file:///a.cs": [{"range": {"start": {"line": 1, "character": 2}, "end": {"line": 1, "character": 3}}, "newText": "q"}]}});
        assert_eq!(workspace_edits(&one), workspace_edits(&two)); assert_eq!(workspace_edits(&one)[0].1[0].from, (1, 2));
    }
}
