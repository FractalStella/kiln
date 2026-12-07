use anyhow::Context as _;
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Stdio},
    sync::mpsc::{self, Receiver},
    time::Duration,
};

// A headless engine answering lint requests as JSON lines on stdin (replies prefixed \u0001LINT on stdout). Godot returns numbers as floats, so ids are compared as floats; an empty stdin read means end of input.
const SERVER_SCRIPT: &str = include_str!("../../engine/tools/kiln_lint_server.gd");
const MARKER: &str = "\u{1}LINT ";

pub struct LintWorker {
    child: Child,
    stdin: ChildStdin,
    replies: Receiver<Value>,
    next_id: u64,
    pub project: PathBuf,
}

pub fn engine_binary() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("KILN_GODOT").map(PathBuf::from).filter(|path| path.is_file()) {
        return Some(path);
    }
    let name: &str = if cfg!(windows) { "kiln-godot.exe" } else { "kiln-godot" };
    crate::shell::data_dir(false).map(|folder| folder.join("engine").join(name)).filter(|path| path.is_file())
}

pub fn project_root(file: &Path) -> Option<PathBuf> {
    file.ancestors().skip(1).find(|folder| folder.join("project.godot").is_file()).map(Path::to_path_buf)
}

pub fn resource_path(root: &Path, file: &Path) -> String {
    format!("res://{}", file.strip_prefix(root).unwrap_or(file).to_string_lossy().replace('\\', "/"))
}

impl LintWorker {
    pub fn start(engine: &Path, project: &Path) -> anyhow::Result<LintWorker> {
        let script: PathBuf = std::env::temp_dir().join(format!("kiln-lint-server-{}.gd", std::process::id()));
        std::fs::write(&script, SERVER_SCRIPT).map_err(|error| anyhow::anyhow!("Could not write the check script: {error}"))?;
        let mut child: Child = crate::quiet_command::quiet_command(engine)
            .args(["--headless", "--path"])
            .arg(project)
            .arg("-s")
            .arg(&script)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| anyhow::anyhow!("Could not start the engine: {error}"))?;
        let stdin: ChildStdin = child.stdin.take().context("The engine has no input")?;
        let stdout = child.stdout.take().context("The engine has no output")?;
        let (sender, replies) = mpsc::channel::<Value>();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                let Some(rest) = line.strip_prefix(MARKER) else { continue };
                let message: Value = match rest.trim() {
                    "READY" => json!({"ready": true}),
                    "MISSING" => json!({"missing": true}),
                    payload => serde_json::from_str(payload).unwrap_or(Value::Null),
                };
                if sender.send(message).is_err() {
                    break;
                }
            }
        });
        let worker: LintWorker = LintWorker { child, stdin, replies, next_id: 1, project: project.to_path_buf() };
        match worker.replies.recv_timeout(Duration::from_secs(60)) {
            Ok(message) if message["ready"] == Value::Bool(true) => Ok(worker),
            Ok(message) if message["missing"] == Value::Bool(true) => {
                Err(anyhow::anyhow!("This engine build cannot check scripts. Run the installer again."))
            }
            _ => Err(anyhow::anyhow!("The engine did not start in time")),
        }
    }

    pub fn call(&mut self, method: &str, args: Value, timeout: Duration) -> anyhow::Result<Value> {
        let id: u64 = self.next_id;
        self.next_id += 1;
        let request: String = json!({"id": id, "method": method, "args": args}).to_string();
        writeln!(self.stdin, "{request}")
            .and_then(|_| self.stdin.flush())
            .map_err(|error| anyhow::anyhow!("The engine stopped: {error}"))?;
        let deadline: std::time::Instant = std::time::Instant::now() + timeout;
        loop {
            let remaining: Duration = deadline.saturating_duration_since(std::time::Instant::now());
            let message: Value = self
                .replies
                .recv_timeout(remaining)
                .map_err(|_| "The engine did not answer in time".to_string())
                .map_err(anyhow::Error::msg)?;
            if message["id"].as_f64() == Some(id as f64) {
                return Ok(message["result"].clone());
            }
        }
    }

    pub fn is_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for LintWorker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
#[path = "../../tests/unit/lang/lint_worker/tests.rs"]
mod tests;
