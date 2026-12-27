use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub dir: PathBuf,
    pub dotnet: bool,
    pub label: String,
}

pub fn dotnet_program() -> (PathBuf, bool) {
    match crate::csharp::setup() {
        Some(s) if s.dotnet_binary().is_file() => (s.dotnet_binary(), true),
        _ => (PathBuf::from("dotnet"), false),
    }
}

fn shallow(dir: &Path, depth: usize, exts: &[&str], out: &mut Vec<PathBuf>) {
    let Ok(read) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = read.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in &entries {
        if p.is_file() && p.extension().and_then(|e| e.to_str()).is_some_and(|e| exts.contains(&e.to_ascii_lowercase().as_str())) {
            out.push(p.clone());
        }
    }
    if depth > 0 {
        for p in entries.iter().filter(|p| p.is_dir()) {
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if !super::tree::SKIP.contains(&name.as_str()) && !crate::util::files::not_source(&name) {
                shallow(p, depth - 1, exts, out);
            }
        }
    }
}

pub fn find_project(root: &Path) -> Option<PathBuf> {
    let mut found = Vec::new();
    shallow(root, 3, &["sln", "slnx"], &mut found);
    if let Some(s) = found.into_iter().min_by_key(|p| p.components().count()) {
        return Some(s);
    }
    let mut found = Vec::new();
    shallow(root, 3, &["csproj"], &mut found);
    found.into_iter().min_by_key(|p| p.components().count())
}

pub fn find_csproj_for(root: &Path, file: Option<&Path>) -> Option<PathBuf> {
    if let Some(f) = file {
        let mut dir = f.parent();
        while let Some(d) = dir {
            if !d.starts_with(root) {
                break;
            }
            let mut here = Vec::new();
            shallow(d, 0, &["csproj"], &mut here);
            if let Some(p) = here.into_iter().next() {
                return Some(p);
            }
            dir = d.parent();
        }
    }
    let mut all = Vec::new();
    shallow(root, 3, &["csproj"], &mut all);
    let runnable = all.iter().find(|p| {
        std::fs::read_to_string(p)
            .is_ok_and(|t| t.contains("<OutputType>Exe") || t.contains("Microsoft.NET.Sdk.Web") || t.contains("WinExe"))
    });
    runnable.cloned().or_else(|| all.into_iter().next())
}

pub fn plan_for(root: &Path, file: Option<&Path>) -> Option<Plan> {
    let dotnet = || dotnet_program().0;
    let ext = file.and_then(|f| f.extension()).and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if let Some(project) = find_csproj_for(root, file) {
        let name = project.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        return Some(Plan {
            program: dotnet(),
            args: vec!["run".into(), "--project".into(), project.display().to_string()],
            dir: root.to_path_buf(),
            dotnet: true,
            label: format!("dotnet run {name}"),
        });
    }
    if root.join("Cargo.toml").is_file() {
        return Some(Plan {
            program: "cargo".into(),
            args: vec!["run".into()],
            dir: root.to_path_buf(),
            dotnet: false,
            label: "cargo run".into(),
        });
    }
    let file = file?;
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let (program, args, dotnet_run): (PathBuf, Vec<String>, bool) = match ext.as_str() {
        "cs" => (dotnet(), vec!["run".into(), file.display().to_string()], true),
        "py" => (PathBuf::from(if cfg!(windows) { "python" } else { "python3" }), vec![file.display().to_string()], false),
        "js" | "mjs" => (PathBuf::from("node"), vec![file.display().to_string()], false),
        "sh" => (PathBuf::from("sh"), vec![file.display().to_string()], false),
        _ => return None,
    };
    let label = format!("{} {name}", program.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default());
    Some(Plan { program, args, dir: file.parent().unwrap_or(root).to_path_buf(), dotnet: dotnet_run, label })
}

/// What Run says when nothing in the folder is a program.
pub const NOTHING_TO_RUN: &str = "Nothing to run here: open a folder with a .csproj or Cargo.toml, or a .cs, .py or .js file";

/// The language `plan` needs, when the program that runs it is not on this computer.
pub fn missing_language(plan: &Plan) -> Option<&'static str> {
    if plan.program.is_file() || crate::lang::servers::on_path(&plan.program.to_string_lossy()).is_some() {
        return None;
    }
    Some(match plan.program.file_stem().and_then(|s| s.to_str()).unwrap_or_default() {
        "dotnet" => super::bar::CSHARP,
        "cargo" => "Rust",
        "python" | "python3" => "Python",
        "node" => "Node.js",
        _ => "The program that runs this",
    })
}

pub struct Runner {
    child: Child,
    input: Option<std::process::ChildStdin>,
    partials: Vec<Arc<Mutex<String>>>,
    readers: Vec<std::thread::JoinHandle<()>>,
    pub lines: Arc<Mutex<Vec<String>>>,
    pub started: Instant,
    pub label: String,
    /// When the program was first seen to have ended, while its last lines were still coming.
    ended: Option<Instant>,
}

/// How long the last lines of an ended program are waited for: something it started may hold the pipes open.
const LAST_LINES: std::time::Duration = std::time::Duration::from_millis(1500);

impl Runner {
    pub fn start(plan: &Plan, stdin: Option<String>, wake: impl Fn() + Send + Sync + 'static) -> anyhow::Result<Runner> {
        Runner::spawn(plan, stdin, false, wake)
    }

    /// Like a console window: the program can ask for input and the person types it.
    pub fn start_interactive(plan: &Plan, wake: impl Fn() + Send + Sync + 'static) -> anyhow::Result<Runner> {
        Runner::spawn(plan, None, true, wake)
    }

    fn command_for(plan: &Plan) -> std::process::Command {
        match crate::csharp::setup() {
            Some(s) if plan.dotnet && s.dotnet_binary() == plan.program => s.command(),
            _ => crate::quiet_command::quiet_command(&plan.program),
        }
    }

    fn spawn(plan: &Plan, stdin: Option<String>, interactive: bool, wake: impl Fn() + Send + Sync + 'static) -> anyhow::Result<Runner> {
        let mut command = Runner::command_for(plan);
        command.args(&plan.args).current_dir(&plan.dir);
        Runner::spawn_command(command, &plan.label, stdin, interactive, wake)
    }

    /// A command line of the user's own, run by the system's shell in `dir`.
    pub fn start_shell(line: &str, dir: &Path, wake: impl Fn() + Send + Sync + 'static) -> anyhow::Result<Runner> {
        #[cfg(windows)]
        let mut command = {
            use std::os::windows::process::CommandExt;
            let mut c = crate::quiet_command::quiet_command("cmd");
            // As typed: the usual quoting of arguments would mangle the quotes in it.
            c.raw_arg(format!("/S /C \"{line}\""));
            c
        };
        #[cfg(not(windows))]
        let mut command = {
            let mut c = crate::quiet_command::quiet_command("sh");
            c.args(["-c", line]);
            c
        };
        command.current_dir(dir);
        Runner::spawn_command(command, line, None, false, wake)
    }

    fn spawn_command(
        mut command: std::process::Command,
        label: &str,
        stdin: Option<String>,
        interactive: bool,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> anyhow::Result<Runner> {
        // A group of its own, so that Stop also ends what the program starts (`cargo run`, `dotnet watch`).
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        command
            .stdin(if stdin.is_some() || interactive { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().map_err(|e| anyhow::anyhow!("{label}: {e}"))?;
        let mut input: Option<std::process::ChildStdin> = None;
        let pipe = child.stdin.take();
        match (stdin, pipe) {
            (Some(text), Some(mut pipe)) => {
                std::thread::spawn(move || {
                    use std::io::Write;
                    let _ = pipe.write_all(text.as_bytes());
                });
            }
            (None, Some(pipe)) if interactive => input = Some(pipe),
            _ => {}
        }
        let lines: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(wake);
        let pipes: Vec<Box<dyn std::io::Read + Send>> = [
            child.stdout.take().map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
            child.stderr.take().map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
        ]
        .into_iter()
        .flatten()
        .collect();
        let mut readers = Vec::new();
        let mut partials: Vec<Arc<Mutex<String>>> = Vec::new();
        for mut pipe in pipes {
            let (sink, wake) = (lines.clone(), wake.clone());
            let partial: Arc<Mutex<String>> = Arc::new(Mutex::new(String::new()));
            partials.push(partial.clone());
            readers.push(std::thread::spawn(move || {
                use std::io::Read;
                let mut buffer = [0u8; 4096];
                let mut pending: Vec<u8> = Vec::new();
                loop {
                    let n = match pipe.read(&mut buffer) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => n,
                    };
                    pending.extend_from_slice(&buffer[..n]);
                    while let Some(at) = pending.iter().position(|b| *b == b'\n') {
                        let raw: Vec<u8> = pending.drain(..=at).collect();
                        let line = String::from_utf8_lossy(&raw[..raw.len() - 1]).trim_end_matches('\r').to_string();
                        if let Ok(mut v) = sink.lock() {
                            v.push(line);
                        }
                    }
                    if let Ok(mut p) = partial.lock() {
                        *p = String::from_utf8_lossy(&pending).into_owned();
                    }
                    wake();
                }
                if !pending.is_empty() {
                    if let Ok(mut v) = sink.lock() {
                        v.push(String::from_utf8_lossy(&pending).trim_end_matches('\r').to_string());
                    }
                }
                if let Ok(mut p) = partial.lock() {
                    p.clear();
                }
                wake();
            }));
        }
        Ok(Runner { child, input, partials, readers, lines, started: Instant::now(), label: label.to_string(), ended: None })
    }

    pub fn finished(&mut self) -> Option<Option<i32>> {
        match self.child.try_wait() {
            Ok(Some(status)) => {
                // The program is over but its last lines may still be in the pipes: "Done" must not come before them.
                // Looked at again each frame, never waited for.
                let since = *self.ended.get_or_insert_with(Instant::now);
                (since.elapsed() >= LAST_LINES || self.readers.iter().all(|h| h.is_finished())).then(|| status.code())
            }
            Ok(None) => None,
            Err(_) => Some(None),
        }
    }

    /// A line the person typed for the program to read.
    pub fn send_line(&mut self, text: &str) {
        use std::io::Write;
        if let Some(pipe) = self.input.as_mut() {
            let _ = pipe.write_all(text.as_bytes());
            let _ = pipe.write_all(b"\n");
            let _ = pipe.flush();
        }
    }

    pub fn accepts_input(&self) -> bool {
        self.input.is_some()
    }

    /// Text the program has written without ending the line yet, such as the prompt of Console.Write("Name: ").
    pub fn partial(&self) -> String {
        self.partials.iter().filter_map(|p| p.lock().ok().map(|g| g.clone())).find(|t| !t.is_empty()).unwrap_or_default()
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    pub fn stop(&mut self) {
        end_tree(self.child.id());
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    pub fn take_lines(&self) -> Vec<String> {
        self.lines.lock().map(|mut v| std::mem::take(&mut *v)).unwrap_or_default()
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            self.stop();
        }
    }
}

/// Ends the process and everything it started.
fn end_tree(id: u32) {
    let mut command = if cfg!(windows) {
        let mut c = crate::quiet_command::quiet_command("taskkill");
        c.args(["/T", "/F", "/PID", &id.to_string()]);
        c
    } else {
        let mut c = crate::quiet_command::quiet_command("sh");
        c.args(["-c", &format!("kill -s KILL -- -{id} 2>/dev/null")]);
        c
    };
    let _ = command.status();
}

pub fn short_problem(line: &str, root: &Path) -> Option<super::Row> {
    let (head, rest) = line.split_once(": ")?;
    let (warn, text) = if let Some(t) = rest.strip_prefix("error") {
        (false, t)
    } else if let Some(t) = rest.strip_prefix("warning") {
        (true, t)
    } else {
        return None;
    };
    let text = text.trim_start_matches(|c: char| c != ':').trim_start_matches(':').trim();
    let mut parts = head.rsplitn(3, ':');
    let col: usize = parts.next()?.trim().parse().ok()?;
    let line_no: usize = parts.next()?.trim().parse().ok()?;
    let file = PathBuf::from(parts.next()?.trim());
    let file = if file.is_absolute() { file } else { root.join(file) };
    Some(super::Row { file, line: line_no.saturating_sub(1), col: col.saturating_sub(1), text: text.to_string(), warn })
}

pub fn spot_in(line: &str, root: &Path) -> Option<(PathBuf, usize, usize)> {
    if let Some(p) = crate::csharp::parse_build_line(line) {
        let file = if p.file.is_absolute() { p.file } else { root.join(p.file) };
        return Some((file, p.line as usize, p.col as usize));
    }
    let trimmed = line.trim().trim_start_matches("--> ").trim_start_matches("at ");
    let mut parts = trimmed.rsplitn(3, ':');
    let col = parts.next()?.trim().parse::<usize>().ok();
    let line_no = parts.next()?.trim().parse::<usize>().ok();
    let file = parts.next()?;
    let (line_no, col) = match (line_no, col) {
        (Some(l), Some(c)) => (l, c),
        _ => return None,
    };
    let path = PathBuf::from(file.trim());
    let path = if path.is_absolute() { path } else { root.join(path) };
    path.is_file().then(|| (path, line_no.saturating_sub(1), col.saturating_sub(1)))
}

fn shell_quote(text: &str) -> String {
    if cfg!(windows) { format!("\"{}\"", text.replace('"', "\"\"")) } else { format!("'{}'", text.replace('\'', "'\\''")) }
}

/// The plan as a console window would run it: the program, then its exit line, then a wait so the output stays readable.
pub fn terminal_command(plan: &Plan) -> portable_pty::CommandBuilder {
    let command = Runner::command_for(plan);
    let mut line = shell_quote(&command.get_program().to_string_lossy());
    for arg in command.get_args().map(|a| a.to_os_string()).chain(plan.args.iter().map(std::ffi::OsString::from)) {
        line.push(' ');
        line.push_str(&shell_quote(&arg.to_string_lossy()));
    }
    let mut out = if cfg!(windows) {
        let mut c = portable_pty::CommandBuilder::new("cmd");
        c.arg("/c");
        // `call` reads the exit code after the program has ended. The label is left out: it holds a file name,
        // which cmd could take for a command.
        c.arg(format!("{line} & echo. & call echo The program exited with code %^errorlevel%. & pause"));
        c
    } else {
        let mut c = portable_pty::CommandBuilder::new("sh");
        c.arg("-c");
        c.arg(format!(
            "{line}; code=$?; printf '\\n%s exited with code %s.\\n' {} \"$code\"; printf 'Press Enter to close this window . . . '; read _",
            shell_quote(&plan.label)
        ));
        c
    };
    if cfg!(windows) {
        // cmd would run a python.exe or node.exe lying in the opened folder instead of the installed one.
        out.env("NoDefaultCurrentDirectoryInExePath", "1");
    }
    for (key, value) in command.get_envs() {
        match value {
            Some(v) => out.env(key, v),
            None => out.env_remove(key),
        }
    }
    out
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/code/tabs/code/run/tests.rs"]
mod tests;
