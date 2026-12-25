use anyhow::Context as _;
// Everything Kiln does with Blender: finding and downloading it, running its scripts, the settings screen.
// The Python scripts themselves are GPL and live apart in tools/blender/ (see LICENCE.md); keep Kiln code out of them.
pub mod get;
pub mod scripts;
pub mod ui;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};

pub const DOWNLOAD_PAGE: &str = "https://www.blender.org/download/";
pub const MISSING: &str = "Blender is not set up. It is a free, separate program";

type Seen = Option<(std::time::Instant, bool)>;
static SEEN: std::sync::Mutex<Seen> = std::sync::Mutex::new(None);
type Named = Option<(PathBuf, Option<String>)>;
static NAMED: std::sync::Mutex<Named> = std::sync::Mutex::new(None);

pub fn ready() -> bool {
    let Ok(mut seen) = SEEN.lock() else { return find().is_some() };
    match *seen {
        Some((at, found)) if at.elapsed() < std::time::Duration::from_secs(2) => found,
        _ => {
            let found = find().is_some();
            *seen = Some((std::time::Instant::now(), found));
            found
        }
    }
}

pub fn ready_version() -> Option<String> {
    if !ready() {
        return None;
    }
    let program = find()?;
    let mut named = NAMED.lock().ok()?;
    if named.as_ref().is_none_or(|(p, _)| *p != program) {
        let said = version(&program);
        *named = Some((program, said));
    }
    named.as_ref().and_then(|(_, v)| v.clone())
}

pub fn refresh() {
    if let Ok(mut seen) = SEEN.lock() {
        *seen = None;
    }
    if let Ok(mut named) = NAMED.lock() {
        *named = None;
    }
}

fn forget_choice() {
    if let Some(file) = saved_file() {
        let _ = std::fs::remove_file(file);
    }
}

fn saved_file() -> Option<PathBuf> {
    crate::shell::data_dir(cfg!(test)).map(|d| d.join("blender_path.txt"))
}
fn saved() -> Option<PathBuf> {
    std::fs::read_to_string(saved_file()?).ok().map(|s| PathBuf::from(s.trim())).filter(|p| p.is_file())
}

pub fn choose(path: &Path) -> anyhow::Result<String> {
    let program = if path.is_dir() {
        path.join(if cfg!(windows) {
            "blender.exe"
        } else if path.extension().is_some_and(|e| e == "app") {
            "Contents/MacOS/Blender"
        } else {
            "blender"
        })
    } else {
        path.to_path_buf()
    };
    let version = version(&program).context("That is not a Blender program")?;
    let file = saved_file().context("There is no data folder to remember it in")?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    crate::util::files::save_file(file, program.to_string_lossy().as_bytes())?;
    refresh();
    Ok(version)
}

pub fn find() -> Option<PathBuf> {
    if let Some(p) = saved().or_else(get::installed) {
        return Some(p);
    }
    let name = if cfg!(windows) { "blender.exe" } else { "blender" };
    if let Some(p) = std::env::var_os("PATH").and_then(|v| std::env::split_paths(&v).map(|d| d.join(name)).find(|p| p.is_file())) {
        return Some(p);
    }
    if cfg!(windows) {
        let root = PathBuf::from(std::env::var_os("ProgramFiles")?).join("Blender Foundation");
        let mut found: Vec<PathBuf> =
            std::fs::read_dir(root).ok()?.flatten().map(|e| e.path().join(name)).filter(|p| p.is_file()).collect();
        found.sort();
        return found.pop();
    }
    Some(PathBuf::from("/Applications/Blender.app/Contents/MacOS/Blender")).filter(|p| p.is_file())
}

pub fn program() -> PathBuf {
    find().unwrap_or_else(|| PathBuf::from("blender"))
}

pub fn version(program: &Path) -> Option<String> {
    let ran = crate::quiet_command::quiet_command(program).arg("--version").output().ok()?;
    String::from_utf8_lossy(&ran.stdout).lines().find(|l| l.starts_with("Blender ")).map(|l| l.trim().to_string())
}

pub const OLDEST_FOR_BAKE: (u32, u32) = (4, 2);

pub fn too_old(said: &str) -> Option<String> {
    let mut parts = said.strip_prefix("Blender ")?.split(|c: char| !c.is_ascii_digit()).map(|n| n.parse::<u32>().ok());
    let found = (parts.next()??, parts.next()??);
    (found < OLDEST_FOR_BAKE).then(|| {
        let (major, minor) = OLDEST_FOR_BAKE;
        format!("Baking needs Blender {major}.{minor} or newer. This one is {}.{}", found.0, found.1)
    })
}

pub fn installed_dir() -> Option<PathBuf> {
    crate::shell::data_dir(cfg!(test)).map(|d| d.join("blender"))
}

pub fn script(name: &str) -> Option<PathBuf> {
    let beside = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("blender")));
    let installed = installed_dir();
    let source = cfg!(debug_assertions).then(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/blender"));
    [installed, beside, source].into_iter().flatten().map(|d| d.join(name)).find(|p| p.is_file())
}

pub fn progress_line(line: &str) -> Option<(f32, String)> {
    let (share, text) = line.strip_prefix("KILN_PROGRESS ")?.split_once(' ')?;
    Some((share.parse::<f32>().ok()?.clamp(0.0, 1.0), text.to_string()))
}

pub fn why(ran: &std::process::Output) -> String {
    let said = String::from_utf8_lossy(&ran.stdout);
    if let Some(told) = said.lines().find_map(|l| l.strip_prefix("KILN_ERROR ")) {
        return told.to_string();
    }
    let errors = String::from_utf8_lossy(&ran.stderr);
    errors.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("no message").to_string()
}

pub enum Event {
    Progress(f32, String),
    Done(anyhow::Result<()>),
}

pub fn run(program: PathBuf, script: PathBuf, folder: PathBuf, args: Vec<String>, cancel: Arc<AtomicBool>) -> mpsc::Receiver<Event> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let done = run_here(&program, &script, &folder, &args, &cancel, &tx);
        let _ = tx.send(Event::Done(done));
    });
    rx
}

fn run_here(
    program: &Path,
    script: &Path,
    folder: &Path,
    args: &[String],
    cancel: &AtomicBool,
    tx: &mpsc::Sender<Event>,
) -> anyhow::Result<()> {
    use std::io::BufRead;
    let log = folder.join("blender_errors.txt");
    let errors = std::fs::File::create(&log)?;
    let mut command = crate::quiet_command::quiet_command(program);
    command.args(["-b", "--factory-startup", "--python-exit-code", "1", "--python"]).arg(script).arg("--").arg(folder).args(args);
    command.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(errors);
    let mut child = command.spawn().map_err(|e| anyhow::anyhow!("Blender did not start: {e}"))?;
    let out = child.stdout.take().context("Blender gave no output")?;
    let lines = tx.clone();
    let reader = std::thread::spawn(move || {
        let mut said = String::new();
        for line in std::io::BufReader::new(out).split(b'\n').map_while(Result::ok) {
            let line = String::from_utf8_lossy(&line);
            if let Some((share, text)) = progress_line(&line) {
                let _ = lines.send(Event::Progress(share, text));
            }
            if let Some(e) = line.strip_prefix("KILN_ERROR ") {
                said = e.to_string();
            }
        }
        said
    });
    let status = loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(anyhow::anyhow!("Cancelled"));
        }
        match child.try_wait()? {
            Some(s) => break s,
            None => std::thread::sleep(std::time::Duration::from_millis(100)),
        }
    };
    let said = reader.join().unwrap_or_default();
    if status.success() && said.is_empty() {
        return Ok(());
    }
    let errors = std::fs::read_to_string(&log).unwrap_or_default();
    let last = errors.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("no message");
    let text = if said.is_empty() { last.strip_prefix("KILN_ERROR ").unwrap_or(last).to_string() } else { said };
    Err(anyhow::anyhow!("Blender could not do it: {text}"))
}

#[cfg(test)]
#[path = "../../../tests/unit/platform/blender/tests.rs"]
mod tests;
