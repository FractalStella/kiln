use crate::{
    lint_worker::{project_root, resource_path},
    modules::forge::tabs::forge::dbg::{Dbg, Msg, Var},
};
use anyhow::Context as _;
use serde_json::{Value, json};
use std::{
    collections::{HashMap, VecDeque},
    io::{BufRead, Write},
    path::{Path, PathBuf},
    process::{Child, ExitStatus},
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};

fn read_msg<R: BufRead>(r: &mut R) -> Option<Value> {
    let mut len = 0usize;
    loop {
        let mut line = String::new();
        if r.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let text = line.trim();
        if text.is_empty() {
            break;
        }
        if let Some(v) = text.to_ascii_lowercase().strip_prefix("content-length:") {
            len = v.trim().parse().ok()?;
        }
    }
    let mut buf = vec![0u8; len];
    std::io::Read::read_exact(r, &mut buf).ok()?;
    serde_json::from_slice(&buf).ok()
}

fn write_msg<W: Write>(w: &mut W, v: &Value) {
    let s = v.to_string();
    let _ = write!(w, "Content-Length: {}\r\n\r\n{}", s.len(), s);
    let _ = w.flush();
}

const LOCALS: i64 = 0;
const MEMBERS: i64 = 1;
const GLOBALS: i64 = 2;
const SCOPE_BASE: i64 = 100;
const OBJECT_BASE: i64 = 1_000_000;
/// How long a game that closed its connection gets to stop, so that its exit code can be told.
const STOPPING: Duration = Duration::from_secs(2);

struct Frame {
    res: String,
    line: i64,
    name: String,
}

struct Session<W: Write> {
    out: W,
    seq: i64,
    dbg: Option<Dbg>,
    child: Option<Child>,
    project: PathBuf,
    breakpoints: HashMap<String, Vec<i64>>,
    synced: bool,
    /// Since when the connection that was there is gone.
    lost: Option<Instant>,
    ready: bool,
    thread: i64,
    frames: Vec<Frame>,
    objects: Vec<u64>,
    pending: VecDeque<Msg>,
    quit: bool,
}

pub fn serve<R: BufRead + Send + 'static, W: Write>(input: R, out: W) {
    let (tx, rx) = mpsc::channel::<Value>();
    std::thread::spawn(move || {
        let mut input = input;
        while let Some(message) = read_msg(&mut input) {
            if tx.send(message).is_err() {
                break;
            }
        }
    });
    let mut session = Session::new(out);
    session.run(&rx);
}

impl<W: Write> Session<W> {
    fn new(out: W) -> Session<W> {
        Session {
            out,
            seq: 1,
            dbg: None,
            child: None,
            project: PathBuf::new(),
            breakpoints: HashMap::new(),
            synced: false,
            lost: None,
            ready: false,
            thread: 1,
            frames: vec![],
            objects: vec![],
            pending: VecDeque::new(),
            quit: false,
        }
    }

    fn run(&mut self, requests: &Receiver<Value>) {
        while !self.quit {
            match requests.recv_timeout(Duration::from_millis(20)) {
                Ok(request) => self.handle(&request),
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            self.poll();
        }
        self.stop_game();
    }

    fn stop_game(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    fn event(&mut self, name: &str, body: Value) {
        let seq = self.seq;
        self.seq += 1;
        write_msg(&mut self.out, &json!({"seq": seq, "type": "event", "event": name, "body": body}));
    }

    fn reply(&mut self, request: &Value, result: anyhow::Result<Value>) {
        let seq = self.seq;
        self.seq += 1;
        let command = request["command"].clone();
        let id = request["seq"].clone();
        let message = match result {
            Ok(body) => json!({"seq": seq, "type": "response", "request_seq": id, "success": true, "command": command, "body": body}),
            Err(error) => {
                json!({"seq": seq, "type": "response", "request_seq": id, "success": false, "command": command, "message": format!("{error:#}")})
            }
        };
        write_msg(&mut self.out, &message);
    }

    fn send(&self, command: &str, data: Vec<Var>) {
        if let Some(dbg) = &self.dbg {
            dbg.send(command, data);
        }
    }

    fn connected(&self) -> bool {
        self.dbg.as_ref().is_some_and(Dbg::is_connected)
    }

    fn next_message(&mut self) -> Option<Msg> {
        self.pending.pop_front().or_else(|| self.dbg.as_ref().and_then(|d| d.rx.try_recv().ok()))
    }

    fn poll(&mut self) {
        if self.dbg.is_none() {
            return;
        }
        if self.connected() && !self.synced {
            self.synced = true;
            self.sync_breakpoints();
        }
        // Looked at before the messages are read: what the game sent last is still shown before its end.
        let connected = self.connected();
        let status = self.child.as_mut().and_then(|child| child.try_wait().ok().flatten());
        while let Some(message) = self.next_message() {
            self.take(message);
        }
        if self.child.is_none() || connected {
            self.lost = None;
            return;
        }
        let waited = self.synced && self.lost.get_or_insert_with(Instant::now).elapsed() >= STOPPING;
        if status.is_some() || waited {
            self.game_ended(status);
        }
    }

    /// The game closed its connection, or stopped before it made one.
    fn game_ended(&mut self, status: Option<ExitStatus>) {
        if !self.synced {
            self.print("stderr", "The game stopped before it was ready to debug.");
        }
        self.synced = false;
        self.lost = None;
        if let Some(mut child) = self.child.take().filter(|_| status.is_none()) {
            // Still busy, perhaps with saving: it may finish, and leaves no dead process behind.
            std::thread::spawn(move || child.wait());
        }
        if let Some(code) = status.and_then(|s| s.code()) {
            self.event("exited", json!({"exitCode": code}));
        }
        self.event("terminated", json!({}));
    }

    fn print(&mut self, category: &str, text: &str) {
        self.event("output", json!({"category": category, "output": format!("{text}\n")}));
    }

    fn sync_breakpoints(&mut self) {
        self.send("set_skip_breakpoints", vec![Var::Bool(false)]);
        let all: Vec<(String, Vec<i64>)> = self.breakpoints.iter().map(|(file, lines)| (file.clone(), lines.clone())).collect();
        for (res, lines) in all {
            for line in lines {
                self.send("breakpoint", vec![Var::Str(res.clone()), Var::Int(line), Var::Bool(true)]);
            }
        }
    }

    fn take(&mut self, message: Msg) {
        match message.name.as_str() {
            "debug_enter" => {
                let reason = message.data.get(1).map(Var::text).unwrap_or_default();
                self.thread = message.data.get(3).map(Var::int).unwrap_or(1);
                if let Some(dbg) = &self.dbg {
                    dbg.set_thread(self.thread);
                }
                self.send("get_stack_dump", vec![]);
                let kind = if reason.is_empty() || reason.eq_ignore_ascii_case("breakpoint") { "breakpoint" } else { "exception" };
                if let Some(next) = self.wait_for("stack_dump", 3000) {
                    self.frames = frames_of(&next.data);
                    self.objects.clear();
                    if self.frames.first().is_some_and(|f| !f.res.starts_with("res://")) || self.frames.is_empty() {
                        self.send("continue", vec![]);
                        return;
                    }
                    let mut body = json!({"reason": kind, "threadId": self.thread, "allThreadsStopped": true});
                    if kind == "exception" {
                        body["text"] = json!(reason);
                    }
                    self.event("stopped", body);
                }
            }
            "debug_exit" => {
                self.frames.clear();
                self.event("continued", json!({"threadId": self.thread, "allThreadsContinued": true}));
            }
            "error" => {
                let text = |i: usize| message.data.get(i).map(Var::text).unwrap_or_default();
                let warning = message.data.get(9).is_some_and(|x| x.int() != 0);
                let shown = if text(8).is_empty() { text(7) } else { text(8) };
                self.event(
                    "output",
                    json!({"category": if warning { "console" } else { "stderr" }, "output": format!("{shown}\n"),
                        "source": {"path": self.local(&text(4))}, "line": message.data.get(6).map(Var::int).unwrap_or(0)}),
                );
            }
            // What the game prints: a list of texts and a list with the kind of each (1 is an error).
            "output" => {
                let (Some(Var::Arr(texts)), Some(Var::Arr(kinds))) = (message.data.first(), message.data.get(1)) else { return };
                for (text, kind) in texts.iter().zip(kinds) {
                    self.print(if kind.int() == 1 { "stderr" } else { "stdout" }, &text.text());
                }
            }
            _ => {}
        }
    }

    /// Reads engine messages until one with this name arrives; other messages are kept for later.
    fn wait_for(&mut self, name: &str, millis: u64) -> Option<Msg> {
        let end = Instant::now() + Duration::from_millis(millis);
        let mut skipped: Vec<Msg> = vec![];
        let mut found: Option<Msg> = None;
        while Instant::now() < end {
            let Some(dbg) = &self.dbg else { break };
            let Ok(message) = dbg.rx.recv_timeout(Duration::from_millis(20)) else { continue };
            if message.name == name {
                found = Some(message);
                break;
            }
            skipped.push(message);
        }
        for message in skipped.into_iter().rev() {
            self.pending.push_front(message);
        }
        found
    }

    fn local(&self, res: &str) -> String {
        match res.strip_prefix("res://") {
            Some(rest) => self.project.join(rest).to_string_lossy().into_owned(),
            None => res.to_string(),
        }
    }

    fn handle(&mut self, request: &Value) {
        let args = &request["arguments"];
        let result: anyhow::Result<Value> = match request["command"].as_str().unwrap_or("") {
            "initialize" => {
                self.reply(
                    request,
                    Ok(json!({"supportsConfigurationDoneRequest": true, "supportsEvaluateForHovers": true,
                        "supportsTerminateRequest": true, "supportsConditionalBreakpoints": false})),
                );
                self.event("initialized", json!({}));
                return;
            }
            "launch" => self.launch(args),
            "attach" => Err(anyhow::anyhow!("Attach is not supported; use launch")),
            "setBreakpoints" => self.set_breakpoints(args),
            "setExceptionBreakpoints" => Ok(json!({})),
            "configurationDone" => {
                self.ready = true;
                Ok(json!({}))
            }
            "threads" => Ok(json!({"threads": [{"id": self.thread, "name": "main"}]})),
            "stackTrace" => Ok(self.stack_trace()),
            "scopes" => Ok(self.scopes(args)),
            "variables" => self.variables(args),
            "continue" => {
                self.step("continue");
                Ok(json!({"allThreadsContinued": true}))
            }
            "next" => {
                self.step("next");
                Ok(json!({}))
            }
            "stepIn" => {
                self.step("step");
                Ok(json!({}))
            }
            "stepOut" => {
                self.step("out");
                Ok(json!({}))
            }
            "pause" => {
                self.send("break", vec![]);
                Ok(json!({}))
            }
            "evaluate" => self.evaluate(args),
            "disconnect" | "terminate" => {
                self.stop_game();
                self.quit = true;
                Ok(json!({}))
            }
            other => Err(anyhow::anyhow!("Unsupported request: {other}")),
        };
        self.reply(request, result);
    }

    fn launch(&mut self, args: &Value) -> anyhow::Result<Value> {
        let program: Option<PathBuf> = args["project"].as_str().or(args["cwd"].as_str()).map(PathBuf::from);
        let project: PathBuf = program.unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        let project = if project.join(crate::project::godot::GAME_FILE).is_file() {
            project
        } else {
            project_root(&project.join("x")).context("No game.kgame in the project folder")?
        };
        let engine = crate::platform::engine::binary().context("The Kiln engine is not installed")?;
        let dbg = Dbg::listen(None).context("Could not open the debugger port")?;
        let mut command = crate::quiet_command::quiet_command(&engine);
        command
            .arg("--path")
            .arg(&project)
            .args(["--remote-debug", &format!("tcp://127.0.0.1:{}", dbg.port)])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        if let Some(scene) = args["scene"].as_str().filter(|s| !s.is_empty()) {
            command.arg(scene);
        }
        let child = command.spawn().map_err(|error| anyhow::anyhow!("Could not start the engine: {error}"))?;
        self.project = project;
        self.dbg = Some(dbg);
        self.child = Some(child);
        self.synced = false;
        Ok(json!({}))
    }

    fn set_breakpoints(&mut self, args: &Value) -> anyhow::Result<Value> {
        let path = args["source"]["path"].as_str().context("The breakpoint has no file")?;
        let file = Path::new(path);
        if self.project.as_os_str().is_empty() {
            self.project = project_root(file).unwrap_or_default();
        }
        let res = resource_path(&self.project, file);
        let lines: Vec<i64> = args["breakpoints"]
            .as_array()
            .map(|list| list.iter().filter_map(|b| b["line"].as_i64()).collect())
            .or_else(|| args["lines"].as_array().map(|list| list.iter().filter_map(Value::as_i64).collect()))
            .unwrap_or_default();
        let old: Vec<i64> = self.breakpoints.insert(res.clone(), lines.clone()).unwrap_or_default();
        if self.connected() {
            for line in old.iter().filter(|l| !lines.contains(l)) {
                self.send("breakpoint", vec![Var::Str(res.clone()), Var::Int(*line), Var::Bool(false)]);
            }
            for line in &lines {
                self.send("breakpoint", vec![Var::Str(res.clone()), Var::Int(*line), Var::Bool(true)]);
            }
        }
        Ok(json!({"breakpoints": lines.iter().map(|l| json!({"verified": true, "line": l})).collect::<Vec<_>>()}))
    }

    fn step(&mut self, command: &str) {
        self.frames.clear();
        self.send(command, vec![]);
    }

    fn stack_trace(&self) -> Value {
        let frames: Vec<Value> = self
            .frames
            .iter()
            .enumerate()
            .map(|(i, f)| {
                json!({"id": i, "name": f.name, "line": f.line, "column": 1,
                    "source": {"name": f.res.rsplit('/').next().unwrap_or(""), "path": self.local(&f.res)}})
            })
            .collect();
        json!({"stackFrames": frames, "totalFrames": frames.len()})
    }

    fn scopes(&self, args: &Value) -> Value {
        let frame = args["frameId"].as_i64().unwrap_or(0);
        let scope = |name: &str, kind: i64| json!({"name": name, "variablesReference": SCOPE_BASE + frame * 3 + kind, "expensive": false});
        json!({"scopes": [scope("Locals", LOCALS), scope("Members", MEMBERS), scope("Globals", GLOBALS)]})
    }

    fn variables(&mut self, args: &Value) -> anyhow::Result<Value> {
        let reference = args["variablesReference"].as_i64().unwrap_or(0);
        if reference >= OBJECT_BASE {
            let id = *self.objects.get((reference - OBJECT_BASE) as usize).context("That value is gone")?;
            self.send("scene:inspect_objects", vec![Var::Arr(vec![Var::Int(id as i64)]), Var::Bool(false)]);
            let message = self.wait_for("scene:inspect_objects", 3000).or_else(|| self.wait_for("scene:inspect_object", 500));
            let fields = message.map(|m| crate::modules::forge::tabs::forge::dbg::object_fields(&m.data)).unwrap_or_default();
            let list: Vec<(String, Var)> = fields.into_iter().find(|(object, _)| *object == id).map(|(_, f)| f).unwrap_or_default();
            return Ok(json!({"variables": list.iter().map(|(name, value)| self.variable(name, value, "")).collect::<Vec<_>>()}));
        }
        let frame = (reference - SCOPE_BASE) / 3;
        let kind = (reference - SCOPE_BASE) % 3;
        self.send("get_stack_frame_vars", vec![Var::Int(frame)]);
        let Some(head) = self.wait_for("stack_frame_vars", 3000) else { return Err(anyhow::anyhow!("The game did not answer")) };
        let count = head.data.first().map(Var::int).unwrap_or(0);
        let mut found: Vec<Msg> = vec![];
        for _ in 0..count {
            match self.wait_for("stack_frame_var", 3000) {
                Some(message) => found.push(message),
                None => break,
            }
        }
        let variables: Vec<Value> = found
            .iter()
            .filter(|m| m.data.len() >= 4 && m.data[1].int() == kind)
            .map(|m| self.variable(&m.data[0].text(), &m.data[3], ""))
            .collect();
        Ok(json!({"variables": variables}))
    }

    fn variable(&mut self, name: &str, value: &Var, extra: &str) -> Value {
        let mut reference = 0;
        if let Var::Obj(id) = value {
            if *id != 0 {
                self.objects.push(*id);
                reference = OBJECT_BASE + self.objects.len() as i64 - 1;
            }
        }
        json!({"name": name, "value": format!("{}{extra}", value.show()), "variablesReference": reference})
    }

    fn evaluate(&mut self, args: &Value) -> anyhow::Result<Value> {
        let expression = args["expression"].as_str().context("Nothing to evaluate")?;
        if !self.connected() || self.frames.is_empty() {
            return Err(anyhow::anyhow!("The game is not stopped"));
        }
        let frame = args["frameId"].as_i64().unwrap_or(0);
        self.send("evaluate", vec![Var::Str(expression.into()), Var::Int(frame)]);
        let message = self.wait_for("evaluation_return", 3000).context("The game did not answer")?;
        let value = message.data.get(3).or(message.data.last()).map(Var::show).unwrap_or_default();
        Ok(json!({"result": value, "variablesReference": 0}))
    }
}

fn frames_of(data: &[Var]) -> Vec<Frame> {
    let count = data.first().map(Var::int).unwrap_or(0) as usize;
    (0..count / 3)
        .filter(|i| data.len() > 3 + i * 3)
        .map(|i| Frame { res: data[1 + i * 3].text(), line: data[2 + i * 3].int(), name: data[3 + i * 3].text() })
        .collect()
}

#[cfg(test)]
#[path = "../../tests/unit/lang/dap/tests.rs"]
mod tests;
