// "Save to assets library" in the window that saves into a project: an export is written here, and the Assets module takes it
// when it is complete. It moves with Assets; `SaveInto` in `crates/saving` then gets that button.
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant, SystemTime},
};

const SETTLE: Duration = Duration::from_secs(3);
const FORGET_DELIVERED: Duration = Duration::from_secs(600);
const FORGET_EMPTY: Duration = Duration::from_secs(3600);
const LOOK_EVERY: Duration = Duration::from_millis(500);
const WAIT_FOR_THE_END: Duration = Duration::from_secs(120);

pub fn looks_unfinished(ext: &str, bytes: &[u8]) -> bool {
    let tail = &bytes[bytes.len().saturating_sub(1024)..];
    let holds = |mark: &[u8]| tail.windows(mark.len()).any(|w| w == mark);
    match ext {
        "png" => !holds(b"IEND"),
        "jpg" | "jpeg" => !holds(&[0xff, 0xd9]),
        "gif" => bytes.last() != Some(&0x3b),
        "zip" => !bytes.windows(4).rev().take(70_000).any(|w| w == b"PK\x05\x06"),
        "wav" => {
            let said = bytes.get(4..8).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
            said.is_none_or(|n| n != u32::MAX && n as u64 + 8 > bytes.len() as u64)
        }
        _ => false,
    }
}

type Sig = (u64, Option<SystemTime>);

struct Sent {
    sig: Sig,
    id: Option<u32>,
}

struct Stage {
    dir: PathBuf,
    project: PathBuf,
    seen: Vec<(PathBuf, Sig)>,
    since: Instant,
    sent: HashMap<PathBuf, Sent>,
}

pub struct Item {
    pub stage: PathBuf,
    pub file: PathBuf,
    pub name: String,
    pub ext: String,
    pub bytes: Vec<u8>,
    pub replaces: Option<u32>,
}

static STAGES: Mutex<Vec<Stage>> = Mutex::new(Vec::new());
static LOOKED: Mutex<Option<Instant>> = Mutex::new(None);
static NEXT: AtomicU64 = AtomicU64::new(0);

fn root() -> PathBuf {
    crate::shell::data_dir(cfg!(test)).unwrap_or_else(std::env::temp_dir).join("library_inbox")
}

pub fn holds(path: &Path) -> bool {
    path.starts_with(root())
}

pub fn open(project: &Path) -> anyhow::Result<PathBuf> {
    let stamp = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let dir = root().join(format!("{stamp}_{}_{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&dir).map_err(|e| anyhow::anyhow!("Could not make {}: {e}", dir.display()))?;
    if let Ok(mut all) = STAGES.lock() {
        all.push(Stage { dir: dir.clone(), project: project.to_path_buf(), seen: vec![], since: Instant::now(), sent: HashMap::new() });
    }
    Ok(dir)
}

pub fn waiting() -> bool {
    STAGES.lock().is_ok_and(|s| !s.is_empty())
}

fn scan(dir: &Path, depth: u32, out: &mut Vec<(PathBuf, Sig)>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name.ends_with(".tmp") || name.ends_with(".part") || name.ends_with(".import") {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_dir() {
            if depth < 8 {
                scan(&path, depth + 1, out);
            }
        } else if meta.len() > 0 {
            out.push((path, (meta.len(), meta.modified().ok())));
        }
    }
}

pub fn ready(project: Option<&Path>) -> Vec<Item> {
    let Ok(mut looked) = LOOKED.lock() else { return vec![] };
    if looked.is_some_and(|t| t.elapsed() < LOOK_EVERY) {
        return vec![];
    }
    *looked = Some(Instant::now());
    drop(looked);
    collect(project, SETTLE)
}

pub fn collect(project: Option<&Path>, settle: Duration) -> Vec<Item> {
    let Ok(mut all) = STAGES.lock() else { return vec![] };
    let mut out = vec![];
    all.retain_mut(|stage| {
        let mut now = vec![];
        scan(&stage.dir, 0, &mut now);
        now.sort();
        if now != stage.seen {
            stage.seen = now;
            stage.since = Instant::now();
            return true;
        }
        let quiet = stage.since.elapsed();
        if quiet < settle || project != Some(stage.project.as_path()) {
            return true;
        }
        let mut delivered_now = false;
        for (file, sig) in &stage.seen {
            if stage.sent.get(file).is_some_and(|s| s.sig == *sig) {
                continue;
            }
            let Ok(bytes) = std::fs::read(file) else { continue };
            let relative = file.strip_prefix(&stage.dir).unwrap_or(file);
            let name = relative.with_extension("").to_string_lossy().replace('\\', "/");
            let ext = file.extension().map_or_else(|| "bin".to_string(), |e| e.to_string_lossy().to_lowercase());
            if quiet < WAIT_FOR_THE_END && !settle.is_zero() && looks_unfinished(&ext, &bytes) {
                continue;
            }
            let replaces = stage.sent.get(file).and_then(|s| s.id);
            out.push(Item { stage: stage.dir.clone(), file: file.clone(), name, ext, bytes, replaces });
            stage.sent.insert(file.clone(), Sent { sig: *sig, id: replaces });
            delivered_now = true;
        }
        let limit = if stage.sent.is_empty() { FORGET_EMPTY } else { FORGET_DELIVERED };
        if !delivered_now && quiet > limit {
            let _ = std::fs::remove_dir_all(&stage.dir);
            return false;
        }
        true
    });
    out
}

pub fn stored(stage: &Path, file: &Path, id: u32) {
    if let Ok(mut all) = STAGES.lock()
        && let Some(s) = all.iter_mut().find(|s| s.dir == stage)
        && let Some(sent) = s.sent.get_mut(file)
    {
        sent.id = Some(id);
    }
}

pub fn leave(stage: &Path) {
    if let Ok(mut all) = STAGES.lock() {
        all.retain(|s| s.dir != stage);
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/files/inbox/tests.rs"]
mod tests;
