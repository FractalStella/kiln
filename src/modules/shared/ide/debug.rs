use super::dap_client::{DapClient, Msg};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Breakpoint {
    pub line: u32,
    pub condition: String,
    pub hit: String,
    pub log: String,
}

impl Breakpoint {
    pub fn at(line: u32) -> Breakpoint {
        Breakpoint { line, ..Default::default() }
    }
    pub fn special(&self) -> bool {
        !self.condition.trim().is_empty() || !self.hit.trim().is_empty() || !self.log.trim().is_empty()
    }
    pub fn to_dap(&self) -> Value {
        let mut v = json!({ "line": self.line + 1 });
        if !self.condition.trim().is_empty() {
            v["condition"] = json!(self.condition.trim());
        }
        if !self.hit.trim().is_empty() {
            v["hitCondition"] = json!(self.hit.trim());
        }
        if !self.log.trim().is_empty() {
            v["logMessage"] = json!(self.log.trim());
        }
        v
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub id: i64,
    pub name: String,
    pub file: Option<PathBuf>,
    pub line: u32,
    pub col: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Var {
    pub name: String,
    pub value: String,
    pub kind: String,
    pub children: i64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Starting,
    Running,
    Paused,
    Ended,
}

pub type Breakpoints = BTreeMap<PathBuf, Vec<Breakpoint>>;

pub struct Session {
    client: DapClient,
    launch: Value,
    pub state: State,
    pub thread: i64,
    pub threads: Vec<(i64, String)>,
    pub frames: Vec<Frame>,
    pub frame_sel: usize,
    pub scopes: Vec<(String, i64)>,
    pub vars: HashMap<i64, Vec<Var>>,
    pub output: Vec<(String, String)>,
    pub reason: String,
    pub exit_code: Option<i64>,
    breakpoints: Breakpoints,
    exceptions: Vec<String>,
    pub evals: HashMap<String, String>,
    pub eval_refs: HashMap<String, i64>,
    asked_vars: HashMap<i64, i64>,
    asked_eval: HashMap<i64, String>,
    temp: Option<(PathBuf, u32)>,
}

pub fn frames_of(body: &Value) -> Vec<Frame> {
    body.get("stackFrames")
        .and_then(|f| f.as_array())
        .map(|list| {
            list.iter()
                .map(|f| Frame {
                    id: f.get("id").and_then(|x| x.as_i64()).unwrap_or(0),
                    name: f.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    file: f.get("source").and_then(|s| s.get("path")).and_then(|p| p.as_str()).map(PathBuf::from),
                    line: f.get("line").and_then(|x| x.as_u64()).unwrap_or(1).saturating_sub(1) as u32,
                    col: f.get("column").and_then(|x| x.as_u64()).unwrap_or(1).saturating_sub(1) as u32,
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn vars_of(body: &Value) -> Vec<Var> {
    body.get("variables")
        .and_then(|f| f.as_array())
        .map(|list| {
            list.iter()
                .map(|v| Var {
                    name: v.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    value: v.get("value").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    kind: v.get("type").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    children: v.get("variablesReference").and_then(|x| x.as_i64()).unwrap_or(0),
                })
                .collect()
        })
        .unwrap_or_default()
}

impl Session {
    pub fn start(client: DapClient, adapter_id: &str, launch: Value, breakpoints: Breakpoints, exceptions: Vec<String>) -> Session {
        let mut s = Session {
            client,
            launch,
            state: State::Starting,
            thread: 0,
            threads: Vec::new(),
            frames: Vec::new(),
            frame_sel: 0,
            scopes: Vec::new(),
            vars: HashMap::new(),
            output: Vec::new(),
            reason: String::new(),
            exit_code: None,
            breakpoints,
            exceptions,
            evals: HashMap::new(),
            eval_refs: HashMap::new(),
            asked_vars: HashMap::new(),
            asked_eval: HashMap::new(),
            temp: None,
        };
        s.client.request(
            "initialize",
            json!({ "clientID": "kiln", "clientName": "Kiln", "adapterID": adapter_id, "linesStartAt1": true, "columnsStartAt1": true, "pathFormat": "path", "supportsVariableType": true, "supportsRunInTerminalRequest": false }),
        );
        s
    }

    fn send_breakpoints(&mut self, file: &Path) {
        let mut list: Vec<Value> = self.breakpoints.get(file).map(|v| v.iter().map(|b| b.to_dap()).collect()).unwrap_or_default();
        if let Some((tf, tl)) = &self.temp {
            if tf == file && !list.iter().any(|b| b["line"] == json!(tl + 1)) {
                list.push(json!({ "line": tl + 1 }));
            }
        }
        self.client.request("setBreakpoints", json!({ "source": { "path": file }, "breakpoints": list }));
    }

    pub fn set_breakpoints(&mut self, file: &Path, list: Vec<Breakpoint>) {
        self.breakpoints.insert(file.to_path_buf(), list);
        if self.state != State::Starting && self.state != State::Ended {
            self.send_breakpoints(file);
        }
    }

    pub fn set_exceptions(&mut self, filters: Vec<String>) {
        self.exceptions = filters;
        if self.state != State::Starting && self.state != State::Ended {
            self.client.request("setExceptionBreakpoints", json!({ "filters": self.exceptions }));
        }
    }

    pub fn pump(&mut self) {
        for m in self.client.poll() {
            self.handle(m);
        }
    }

    fn handle(&mut self, m: Msg) {
        match m {
            Msg::Response { command, success, message, body, seq } => {
                if !success {
                    if command == "evaluate" {
                        if let Some(expr) = self.asked_eval.remove(&seq) {
                            self.evals.insert(expr, message.clone());
                        }
                    } else if !message.is_empty() {
                        self.output.push(("console".into(), format!("{command}: {message}")));
                    }
                    if command == "launch" || command == "attach" {
                        self.state = State::Ended;
                    }
                    return;
                }
                match command.as_str() {
                    "initialize" => {
                        let launch = self.launch.clone();
                        let command = if launch["request"] == "attach" { "attach" } else { "launch" };
                        self.client.request(command, launch);
                    }
                    "stackTrace" => {
                        self.frames = frames_of(&body);
                        self.frame_sel = 0;
                        self.ask_scopes();
                    }
                    "scopes" => {
                        self.scopes = body
                            .get("scopes")
                            .and_then(|s| s.as_array())
                            .map(|l| {
                                l.iter()
                                    .map(|s| {
                                        (
                                            s.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                            s.get("variablesReference").and_then(|x| x.as_i64()).unwrap_or(0),
                                        )
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        for (_, r) in self.scopes.clone() {
                            self.expand(r);
                        }
                    }
                    "variables" => {
                        if let Some(r) = self.asked_vars.remove(&seq) {
                            self.vars.insert(r, vars_of(&body));
                        }
                    }
                    "evaluate" => {
                        if let Some(expr) = self.asked_eval.remove(&seq) {
                            let result = body.get("result").and_then(|x| x.as_str()).unwrap_or("").to_string();
                            let reference = body.get("variablesReference").and_then(|x| x.as_i64()).unwrap_or(0);
                            self.eval_refs.insert(expr.clone(), reference);
                            self.evals.insert(expr, result);
                        }
                    }
                    "threads" => {
                        self.threads = body
                            .get("threads")
                            .and_then(|t| t.as_array())
                            .map(|l| {
                                l.iter()
                                    .map(|t| {
                                        (
                                            t.get("id").and_then(|x| x.as_i64()).unwrap_or(0),
                                            t.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                        )
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                    }
                    _ => {}
                }
            }
            Msg::Event { event, body } => match event.as_str() {
                "initialized" => {
                    let files: Vec<PathBuf> = self.breakpoints.keys().cloned().collect();
                    for f in files {
                        self.send_breakpoints(&f);
                    }
                    self.client.request("setExceptionBreakpoints", json!({ "filters": self.exceptions }));
                    self.client.request("configurationDone", json!({}));
                    self.state = State::Running;
                }
                "stopped" => {
                    self.state = State::Paused;
                    self.thread = body.get("threadId").and_then(|x| x.as_i64()).unwrap_or(self.thread);
                    self.reason = body.get("reason").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    if let Some(t) = body.get("text").and_then(|x| x.as_str()) {
                        self.reason = format!("{}: {t}", self.reason);
                    }
                    self.vars.clear();
                    self.evals.clear();
                    self.eval_refs.clear();
                    let thread = self.thread;
                    self.client.request("stackTrace", json!({ "threadId": thread, "startFrame": 0, "levels": 64 }));
                    self.client.request("threads", json!({}));
                    if let Some((file, _)) = self.temp.take() {
                        self.send_breakpoints(&file);
                    }
                }
                "continued" => self.state = State::Running,
                "output" => {
                    let category = body.get("category").and_then(|x| x.as_str()).unwrap_or("console").to_string();
                    let text = body.get("output").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    for line in text.trim_end_matches('\n').split('\n') {
                        self.output.push((category.clone(), line.trim_end_matches('\r').to_string()));
                    }
                }
                "exited" => self.exit_code = body.get("exitCode").and_then(|x| x.as_i64()),
                "terminated" => self.state = State::Ended,
                _ => {}
            },
            Msg::Request { command, seq, .. } => self.client.respond(seq, &command, json!({})),
            Msg::Closed => self.state = State::Ended,
        }
    }

    fn ask_scopes(&mut self) {
        self.scopes.clear();
        self.vars.clear();
        if let Some(f) = self.frames.get(self.frame_sel) {
            let id = f.id;
            self.client.request("scopes", json!({ "frameId": id }));
        }
    }

    /// Look at another thread of the paused program: its call stack and variables replace the current ones.
    pub fn select_thread(&mut self, id: i64) {
        if self.state != State::Paused || id == self.thread {
            return;
        }
        self.thread = id;
        self.vars.clear();
        self.evals.clear();
        self.eval_refs.clear();
        self.client.request("stackTrace", json!({ "threadId": id, "startFrame": 0, "levels": 64 }));
    }

    pub fn select_frame(&mut self, i: usize) {
        if i < self.frames.len() && i != self.frame_sel {
            self.frame_sel = i;
            self.evals.clear();
            self.eval_refs.clear();
            self.ask_scopes();
        }
    }

    pub fn expand(&mut self, reference: i64) {
        if reference > 0 && !self.vars.contains_key(&reference) && !self.asked_vars.values().any(|r| *r == reference) {
            let seq = self.client.request("variables", json!({ "variablesReference": reference }));
            self.asked_vars.insert(seq, reference);
        }
    }

    pub fn evaluate(&mut self, expression: &str, context: &str) {
        if self.state != State::Paused || expression.trim().is_empty() || self.asked_eval.values().any(|e| e == expression) {
            return;
        }
        let frame = self.frames.get(self.frame_sel).map(|f| f.id);
        let seq = self.client.request("evaluate", json!({ "expression": expression, "frameId": frame, "context": context }));
        self.asked_eval.insert(seq, expression.to_string());
    }

    fn resume(&mut self, command: &str) {
        if self.state != State::Paused {
            return;
        }
        let thread = self.thread;
        self.frames.clear();
        self.scopes.clear();
        self.vars.clear();
        self.state = State::Running;
        self.client.request(command, json!({ "threadId": thread }));
    }

    pub fn go(&mut self) {
        self.resume("continue");
    }
    pub fn step_over(&mut self) {
        self.resume("next");
    }
    pub fn step_in(&mut self) {
        self.resume("stepIn");
    }
    pub fn step_out(&mut self) {
        self.resume("stepOut");
    }
    pub fn pause(&mut self) {
        if self.state == State::Running {
            let thread = self.thread;
            self.client.request("pause", json!({ "threadId": thread }));
        }
    }

    pub fn run_to(&mut self, file: &Path, line: u32) {
        if self.state != State::Paused {
            return;
        }
        self.temp = Some((file.to_path_buf(), line));
        self.send_breakpoints(file);
        self.go();
    }

    pub fn stop(&mut self) {
        if self.state != State::Ended {
            self.client.request("disconnect", json!({ "terminateDebuggee": true }));
        }
        self.state = State::Ended;
        self.client.kill();
    }

    pub fn top(&self) -> Option<&Frame> {
        self.frames.get(self.frame_sel)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/shared/ide/debug/tests.rs"]
mod tests;
