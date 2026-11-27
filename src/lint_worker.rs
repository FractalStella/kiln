use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver},
    time::Duration,
};

const SERVER_SCRIPT: &str = include_str!("../assets/engine/kiln_lint_server.gd");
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
    pub fn start(engine: &Path, project: &Path) -> Result<LintWorker, String> {
        let script: PathBuf = std::env::temp_dir().join(format!("kiln-lint-server-{}.gd", std::process::id()));
        std::fs::write(&script, SERVER_SCRIPT).map_err(|error| format!("Could not write the check script: {error}"))?;
        let mut child: Child = crate::engine_command::engine_command(engine).args(["--headless", "--path"]).arg(project).arg("-s").arg(&script).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|error| format!("Could not start the engine: {error}"))?;
        let stdin: ChildStdin = child.stdin.take().ok_or("The engine has no input")?;
        let stdout = child.stdout.take().ok_or("The engine has no output")?;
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
        let mut worker: LintWorker = LintWorker { child, stdin, replies, next_id: 1, project: project.to_path_buf() };
        match worker.replies.recv_timeout(Duration::from_secs(60)) {
            Ok(message) if message["ready"] == Value::Bool(true) => Ok(worker),
            Ok(message) if message["missing"] == Value::Bool(true) => Err("This engine build cannot check scripts. Run the installer again.".to_string()),
            _ => Err("The engine did not start in time".to_string()),
        }
    }

    pub fn call(&mut self, method: &str, args: Value, timeout: Duration) -> Result<Value, String> {
        let id: u64 = self.next_id;
        self.next_id += 1;
        let request: String = json!({"id": id, "method": method, "args": args}).to_string();
        writeln!(self.stdin, "{request}").and_then(|_| self.stdin.flush()).map_err(|error| format!("The engine stopped: {error}"))?;
        let deadline: std::time::Instant = std::time::Instant::now() + timeout;
        loop {
            let remaining: Duration = deadline.saturating_duration_since(std::time::Instant::now());
            let message: Value = self.replies.recv_timeout(remaining).map_err(|_| "The engine did not answer in time".to_string())?;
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
mod tests {
    use super::*;

    #[test]
    fn a_project_root_is_the_nearest_folder_with_project_godot() {
        let root: PathBuf = std::env::temp_dir().join(format!("kiln-worker-root-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("scripts/deep")).unwrap();
        std::fs::write(root.join("project.godot"), "config_version=5\n").unwrap();
        assert_eq!(project_root(&root.join("scripts/deep/a.gd")), Some(root.clone()));
        assert_eq!(project_root(Path::new("/definitely/not/a/project/a.gd")), None);
        assert_eq!(resource_path(&root, &root.join("scripts/deep/a.gd")), "res://scripts/deep/a.gd");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    #[ignore]
    fn the_worker_answers_validate_complete_hint_and_lookup_with_a_real_engine() {
        let Some(engine) = engine_binary() else { return };
        let root: PathBuf = std::env::temp_dir().join(format!("kiln-worker-real-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("project.godot"), "config_version=5\n\n[application]\n\nconfig/name=\"worker\"\n").unwrap();
        let mut worker: LintWorker = LintWorker::start(&engine, &root).expect("the worker starts");
        let source: &str = "extends Node\nfunc f():\n\tvar unused = 1\n\tvar wrong: int = \"x\"\n";
        let found: Value = worker.call("validate", json!([source, "res://a.gd"]), Duration::from_secs(20)).unwrap();
        let messages: Vec<String> = found.as_array().unwrap().iter().map(|entry| entry["message"].as_str().unwrap_or("").to_string()).collect();
        assert!(messages.iter().any(|message| message.contains("never used")), "{messages:?}");
        assert!(messages.iter().any(|message| message.contains("Cannot assign a value of type String")), "{messages:?}");
        let completion: Value = worker.call("complete", json!(["extends Node\nfunc f():\n\tvar speed := 1\n\tsp\n", "res://a.gd", 3, 3]), Duration::from_secs(20)).unwrap();
        assert!(completion["items"].as_array().unwrap().iter().any(|item| item["display"] == "speed"), "{completion}");
        let hint: Value = worker.call("hint", json!(["extends Node\nfunc f():\n\tprint(1, \n", "res://a.gd", 2, 11]), Duration::from_secs(20)).unwrap();
        assert!(hint.as_str().unwrap_or("").contains("print"), "{hint}");
        let lookup: Value = worker.call("lookup", json!(["extends Node\nfunc f():\n\tadd_child(null)\n", "res://a.gd", 2, 3, "add_child"]), Duration::from_secs(20)).unwrap();
        assert_eq!(lookup["class_member"], "add_child", "{lookup}");
        assert!(worker.is_alive());
        drop(worker);
        let _ = std::fs::remove_dir_all(&root);
    }
}
