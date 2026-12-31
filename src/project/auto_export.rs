use crate::{ui::files::layout, workspace};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

pub struct ForgeFile {
    pub kind: &'static str,
    pub name: String,
    pub bytes: Vec<u8>,
    later: Option<Box<dyn FnOnce() -> Vec<u8> + Send>>,
    many: Option<Many>,
    /// None: the file goes into the game project, in the folder for its `kind`.
    /// Some: a folder the user chose (a Godot folder, an export target), written as is.
    pub to: Option<PathBuf>,
}
type Many = Box<dyn FnOnce() -> anyhow::Result<Vec<(String, Vec<u8>)>> + Send>;
impl ForgeFile {
    pub fn new(kind: &'static str, name: impl Into<String>, bytes: Vec<u8>) -> ForgeFile {
        ForgeFile { kind, name: name.into(), bytes, later: None, many: None, to: None }
    }
    pub fn later(kind: &'static str, name: impl Into<String>, make: impl FnOnce() -> Vec<u8> + Send + 'static) -> ForgeFile {
        ForgeFile { kind, name: name.into(), bytes: vec![], later: Some(Box::new(make)), many: None, to: None }
    }
    pub fn set(kind: &'static str, make: impl FnOnce() -> anyhow::Result<Vec<(String, Vec<u8>)>> + Send + 'static) -> ForgeFile {
        ForgeFile { kind, name: String::new(), bytes: vec![], later: None, many: Some(Box::new(make)), to: None }
    }
    pub fn expand(files: Vec<ForgeFile>) -> anyhow::Result<Vec<ForgeFile>> {
        let mut out = Vec::with_capacity(files.len());
        for mut file in files {
            match file.many.take() {
                Some(make) => out
                    .extend(make()?.into_iter().map(|(name, bytes)| ForgeFile::new(file.kind, name, bytes).to_folder_opt(file.to.clone()))),
                None => out.push(file),
            }
        }
        Ok(out)
    }
    /// Sends the file to a folder the user chose instead of the game project.
    pub fn to_folder(self, dir: impl Into<PathBuf>) -> ForgeFile {
        self.to_folder_opt(Some(dir.into()))
    }
    fn to_folder_opt(mut self, to: Option<PathBuf>) -> ForgeFile {
        self.to = to;
        self
    }
    pub fn make(&mut self) {
        if let Some(make) = self.later.take() {
            self.bytes = make();
        }
    }
}

pub fn picture(shared: &crate::modules::Shared, id: Option<u32>, stem: &str) -> Option<ForgeFile> {
    let texture = shared.texture(id?)?;
    let (w, h, pixels, tags) = (texture.w, texture.h, texture.rgba.clone(), texture.tags);
    let name = crate::util::text::file_name(&texture.name, "");
    Some(ForgeFile::later("textures", format!("{stem} {name}.png"), move || {
        crate::imgfmt::png_tagged(w, h, &pixels, tags).unwrap_or_default()
    }))
}

pub struct Job {
    pub project: PathBuf,
    pub game: PathBuf,
    pub source: PathBuf,
    pub files: Vec<ForgeFile>,
    pub commit_outputs: bool,
    pub tell: bool,
    /// Add-ons the exporting modules rely on (`suite::Module::kit`), passed on to `Done`.
    pub kit: Vec<&'static str>,
}
pub struct Done {
    pub game: PathBuf,
    pub tell: bool,
    pub kit: Vec<&'static str>,
    pub name: String,
    pub result: anyhow::Result<Report>,
}
static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
static QUEUE: std::sync::Mutex<Option<std::sync::mpsc::Sender<Job>>> = std::sync::Mutex::new(None);
static FINISHED: std::sync::Mutex<Vec<Done>> = std::sync::Mutex::new(Vec::new());
static WAITING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
fn locked() -> std::sync::MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}
pub fn waiting() -> usize {
    WAITING.load(std::sync::atomic::Ordering::SeqCst)
}
pub fn finished() -> Vec<Done> {
    FINISHED.lock().map(|mut f| std::mem::take(&mut *f)).unwrap_or_default()
}
fn run(mut job: Job) {
    let name = job.source.file_stem().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let files = std::mem::take(&mut job.files);
        job.files = crate::ui::background::aside(|| {
            let mut files = ForgeFile::expand(files)?;
            files.iter_mut().for_each(ForgeFile::make);
            anyhow::Ok(files)
        })?;
        job.files.retain(|f| !f.bytes.is_empty());
        apply(&job.project, &job.game, &job.source, &job.files, job.commit_outputs)
    }))
    .unwrap_or_else(|_| Err(anyhow::anyhow!("making the files hit an internal error")));
    if let Ok(mut f) = FINISHED.lock() {
        f.push(Done { game: job.game.clone(), tell: job.tell, kit: std::mem::take(&mut job.kit), name, result });
    }
}
pub fn queue(job: Job) {
    if cfg!(test) {
        run(job);
        return;
    }
    WAITING.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let Ok(mut slot) = QUEUE.lock() else { return };
    let sender = slot.get_or_insert_with(|| {
        let (tx, rx) = std::sync::mpsc::channel::<Job>();
        std::thread::spawn(move || {
            for job in rx {
                run(job);
                WAITING.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                if let Some(c) = crate::ui::files::ctx() {
                    c.request_repaint();
                }
            }
        });
        tx
    });
    let _ = sender.send(job);
}
/// Writes files headed to folders the user chose (`ForgeFile::to`), in the
/// background, each with a safe save. A missing folder or a failed file is reported;
/// `tell` also reports success.
pub fn write_to_folders(files: Vec<ForgeFile>, tell: bool) {
    if files.is_empty() {
        return;
    }
    in_background(move || {
        use crate::modules::{Level, notify};
        let files = match ForgeFile::expand(files) {
            Ok(f) => f,
            Err(e) => {
                return notify(Level::Error, format!("The export after saving failed: {e:#}. Your work is saved; save again to retry"));
            }
        };
        let mut done: Vec<PathBuf> = vec![];
        for mut f in files {
            let Some(dir) = f.to.clone() else { continue };
            if !dir.is_dir() {
                notify(
                    Level::Warn,
                    format!("Export skipped: {} no longer exists. Choose the folder again in the module's export settings", dir.display()),
                );
                continue;
            }
            crate::ui::background::aside(|| f.make());
            match crate::util::files::save_file(dir.join(&f.name), &f.bytes) {
                Ok(()) => {
                    if !done.contains(&dir) {
                        done.push(dir);
                    }
                }
                Err(e) => notify(
                    Level::Error,
                    format!("Could not export {} to {}: {e:#}. Check the folder can be written to, then save again", f.name, dir.display()),
                ),
            }
        }
        if tell {
            for d in done {
                notify(Level::Info, format!("Exported to {}", d.display()));
            }
        }
    });
}

pub fn in_background(work: impl FnOnce() + Send + 'static) {
    struct Counted;
    impl Drop for Counted {
        fn drop(&mut self) {
            WAITING.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
            if let Some(c) = crate::ui::files::ctx() {
                c.request_repaint();
            }
        }
    }
    WAITING.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let counted = Counted;
    std::thread::spawn(move || {
        let _counted = counted;
        let _one_at_a_time = locked();
        work();
    });
}
pub use crate::ui::background::{Pending, done};
/// `background::start`, one at a time with the exports.
pub fn start<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Pending<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    in_background(move || {
        let _ = tx.send(work());
    });
    rx
}
pub fn wait() {
    for _ in 0..600 {
        if waiting() == 0 {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

const LIST: &str = "kiln/exports.json";
const STATE: &str = ".kiln/export_state.json";
const IDS: &str = "kiln/godot_ids.json";
const SIDECARS: [&str; 2] = [".import", ".uid"];
const BEGIN: &str = "# Kiln generated files: begin (made again from the kiln folder)";
const END: &str = "# Kiln generated files: end";

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
pub struct List {
    pub sources: BTreeMap<String, BTreeSet<String>>,
}
#[derive(Serialize, Deserialize, Default, Clone, PartialEq)]
struct Ids {
    sidecars: BTreeMap<String, String>,
    scenes: BTreeMap<String, String>,
}
#[derive(Serialize, Deserialize, Default, Clone)]
struct Made {
    source: u64,
    outputs: BTreeMap<String, u64>,
}
#[derive(Serialize, Deserialize, Default, Clone)]
struct State {
    made: BTreeMap<String, Made>,
}

#[derive(Default, Debug, PartialEq)]
pub struct Report {
    pub written: Vec<String>,
    pub kept: Vec<String>,
}

pub fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3))
}
fn read<T: Default + serde::de::DeserializeOwned>(file: &Path) -> T {
    std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
pub fn list(project: &Path) -> List {
    read(&project.join(LIST))
}
fn slashed(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

pub fn target(project: &Path, game: &Path, file: &ForgeFile) -> Option<PathBuf> {
    if file.name.split(['/', '\\']).any(|part| part == "..") || Path::new(&file.name).is_absolute() {
        return None;
    }
    if file.kind.is_empty() {
        return Some(game.join(&file.name));
    }
    let own = layout::overrides(project);
    let chosen = own
        .get(file.kind)
        .map(|v| v.trim().trim_matches('/'))
        .filter(|v| !v.is_empty())
        .and_then(|v| crate::ui::files::place::inside(project, v).ok());
    Some(chosen.unwrap_or_else(|| game.join(layout::kind(file.kind).map_or("assets", |k| k.folder))).join(&file.name))
}

pub fn res_dir(project: &Path, game: &Path, kind: &'static str) -> String {
    let folder = target(project, game, &ForgeFile::new(kind, "", vec![]));
    let inside = folder.and_then(|f| f.strip_prefix(game).ok().map(slashed)).unwrap_or_default();
    let inside = inside.trim_matches('/');
    if inside.is_empty() { "res:".to_string() } else { format!("res://{inside}") }
}
pub fn game_folder() -> Option<(PathBuf, PathBuf)> {
    let project = workspace::current_folder()?;
    let game = workspace::games_in(&project).into_iter().next()?;
    Some((project, game))
}
fn godots_own(rel: &str) -> bool {
    rel.ends_with(".import") || rel.ends_with(".uid")
}

fn uid_in(text: &str) -> Option<&str> {
    let from = text.find("uid://")?;
    let rest = &text[from..];
    let end = rest.find(|c: char| c == '"' || c.is_whitespace()).unwrap_or(rest.len());
    Some(&rest[..end])
}
fn has_header_uid(rel: &str) -> bool {
    rel.ends_with(".tscn") || rel.ends_with(".tres")
}
fn header_uid(bytes: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(bytes).ok()?;
    let first = text.lines().next()?;
    if !first.starts_with("[gd_") {
        return None;
    }
    uid_in(first).map(str::to_string)
}
/// The uid in the first line of a scene or resource file; only that line is read.
pub(super) fn file_uid(file: &Path) -> Option<String> {
    let mut first = String::new();
    std::io::BufRead::read_line(&mut std::io::BufReader::new(std::fs::File::open(file).ok()?), &mut first).ok()?;
    header_uid(first.as_bytes())
}
pub fn without_header_uid(bytes: &[u8]) -> Vec<u8> {
    let (Some(uid), Ok(text)) = (header_uid(bytes), std::str::from_utf8(bytes)) else { return bytes.to_vec() };
    text.replacen(&format!(" uid=\"{uid}\""), "", 1).into_bytes()
}
pub fn with_header_uid(bytes: &[u8], uid: &str) -> Vec<u8> {
    let Ok(text) = std::str::from_utf8(bytes) else { return bytes.to_vec() };
    let plain = String::from_utf8(without_header_uid(text.as_bytes())).unwrap_or_default();
    let Some(end) = plain.lines().next().filter(|l| l.starts_with("[gd_")).and_then(|l| l.rfind(']')) else { return bytes.to_vec() };
    format!("{} uid=\"{uid}\"{}", &plain[..end], &plain[end..]).into_bytes()
}
fn fingerprint(rel: &str, bytes: &[u8]) -> u64 {
    if has_header_uid(rel) { hash(&without_header_uid(bytes)) } else { hash(bytes) }
}

pub fn keep_godot_ids(project: &Path) -> anyhow::Result<Vec<String>> {
    let _one_at_a_time = locked();
    keep_ids(project)
}
fn keep_ids(project: &Path) -> anyhow::Result<Vec<String>> {
    if settings(project).1 {
        return Ok(vec![]);
    }
    let listed = list(project);
    if listed.sources.is_empty() {
        return Ok(vec![]);
    }
    let mut ids: Ids = read(&project.join(IDS));
    let before = ids.clone();
    let mut restored = vec![];
    for rel in listed.sources.values().flatten() {
        let output = project.join(rel);
        for ending in SIDECARS {
            let name = format!("{rel}{ending}");
            let file = project.join(&name);
            match (ids.sidecars.get(&name).cloned(), std::fs::read_to_string(&file).ok()) {
                (None, Some(now)) => {
                    ids.sidecars.insert(name, now);
                }
                (Some(saved), Some(now)) if saved != now => {
                    if uid_in(&saved).is_some() && uid_in(&saved) != uid_in(&now) {
                        crate::util::files::save_file(&file, saved.as_bytes())?;
                        restored.push(name);
                    } else {
                        ids.sidecars.insert(name, now);
                    }
                }
                (Some(saved), None) if output.is_file() => {
                    crate::util::files::save_file(&file, saved.as_bytes())?;
                    restored.push(name);
                }
                _ => {}
            }
        }
        if has_header_uid(rel)
            && let Ok(bytes) = std::fs::read(&output)
        {
            match (ids.scenes.get(rel).cloned(), header_uid(&bytes)) {
                (None, Some(now)) => {
                    ids.scenes.insert(rel.clone(), now);
                }
                (Some(saved), now) if now.as_deref() != Some(saved.as_str()) => {
                    crate::util::files::save_file(&output, &with_header_uid(&bytes, &saved))?;
                    restored.push(rel.clone());
                }
                _ => {}
            }
        }
    }
    if ids != before {
        crate::util::files::save_json(&project.join(IDS), &ids)?;
    }
    Ok(restored)
}

pub fn with_block(existing: &str, paths: &BTreeSet<String>) -> String {
    let mut kept: Vec<&str> = vec![];
    let mut inside = false;
    for line in existing.lines() {
        if line == BEGIN {
            inside = true;
        } else if line == END {
            inside = false;
        } else if !inside {
            kept.push(line);
        }
    }
    while kept.last().is_some_and(|l| l.trim().is_empty()) {
        kept.pop();
    }
    let mut out = kept.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    if !out.lines().any(|l| l.trim() == ".kiln/") {
        out.push_str(".kiln/\n");
    }
    if !paths.is_empty() {
        out.push('\n');
        out.push_str(BEGIN);
        out.push('\n');
        for p in paths {
            out.push('/');
            out.push_str(p);
            out.push('\n');
        }
        out.push_str(END);
        out.push('\n');
    }
    out
}

pub fn ignore(project: &Path, commit_outputs: bool) -> anyhow::Result<()> {
    if !crate::platform::git::tracked(project) {
        return Ok(());
    }
    let paths: BTreeSet<String> = if commit_outputs {
        BTreeSet::new()
    } else {
        list(project)
            .sources
            .iter()
            .filter(|(source, _)| project.join(source).is_file())
            .flat_map(|(_, outputs)| outputs.iter().cloned())
            .collect()
    };
    let file = project.join(".gitignore");
    crate::util::files::edit_text(file, |old| with_block(old, &paths))?;
    Ok(())
}

pub fn apply(project: &Path, game: &Path, source: &Path, files: &[ForgeFile], commit_outputs: bool) -> anyhow::Result<Report> {
    let _one_at_a_time = locked();
    let mut report = Report::default();
    let Ok(source_rel) = source.strip_prefix(project).map(slashed) else { return Ok(report) };
    if files.is_empty() {
        return Ok(report);
    }
    keep_ids(project)?;
    let kept_ids: Ids = if commit_outputs { Ids::default() } else { read(&project.join(IDS)) };
    let mut listed = list(project);
    let before = listed.clone();
    let mut state: State = read(&project.join(STATE));
    let ours: BTreeSet<String> = listed.sources.values().flatten().cloned().collect();
    let mut made = Made { source: std::fs::read(source).map(|b| hash(&b)).unwrap_or_default(), outputs: BTreeMap::new() };
    let mut outputs = BTreeSet::new();
    for file in files {
        let Some(path) = target(project, game, file) else { continue };
        let Ok(rel) = path.strip_prefix(project).map(slashed) else { continue };
        let known = state.made.values().find_map(|m| m.outputs.get(&rel).copied());
        let fresh = fingerprint(&rel, &file.bytes);
        if godots_own(&rel) {
            if !path.exists() {
                if let Some(d) = path.parent() {
                    std::fs::create_dir_all(d)?;
                }
                crate::util::files::save_file(&path, &file.bytes)?;
            }
            continue;
        }
        if let Ok(current) = std::fs::read(&path) {
            let now = fingerprint(&rel, &current);
            if now == fresh {
                made.outputs.insert(rel.clone(), fresh);
                outputs.insert(rel);
                continue;
            }
            let edited = match known {
                Some(wrote) => wrote != now,
                None => !ours.contains(&rel),
            };
            if edited {
                if let Some(wrote) = known {
                    made.outputs.insert(rel.clone(), wrote);
                    outputs.insert(rel.clone());
                }
                report.kept.push(rel);
                continue;
            }
        }
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let uid = if has_header_uid(&rel) {
            std::fs::read(&path).ok().and_then(|b| header_uid(&b)).or_else(|| kept_ids.scenes.get(&rel).cloned())
        } else {
            None
        };
        let content = match &uid {
            Some(uid) if header_uid(&file.bytes).is_none() => with_header_uid(&file.bytes, uid),
            _ => file.bytes.clone(),
        };
        crate::util::files::save_file(&path, &content)?;
        made.outputs.insert(rel.clone(), fresh);
        outputs.insert(rel.clone());
        report.written.push(rel);
    }
    // What an earlier save made and this one left out, such as the picture of a canvas that is closed now, is still
    // recognised as Kiln's own when it is made again. It is not listed: a rebuild could not make it, so Git has to keep it.
    for (rel, wrote) in state.made.get(&source_rel).map(|m| m.outputs.clone()).unwrap_or_default() {
        if !made.outputs.contains_key(&rel) && project.join(&rel).is_file() {
            made.outputs.insert(rel, wrote);
        }
    }
    for m in state.made.values_mut() {
        for rel in &outputs {
            m.outputs.remove(rel);
        }
    }
    state.made.insert(source_rel.clone(), made);
    crate::util::files::save_json(&project.join(STATE), &state)?;
    if outputs.is_empty() {
        listed.sources.remove(&source_rel);
    } else {
        listed.sources.insert(source_rel, outputs);
    }
    if listed != before {
        crate::util::files::save_json(&project.join(LIST), &listed)?;
    }
    ignore(project, commit_outputs)?;
    keep_ids(project)?;
    Ok(report)
}

pub fn forget_missing(project: &Path) -> anyhow::Result<bool> {
    let _one_at_a_time = locked();
    let mut listed = list(project);
    let before = listed.sources.len();
    listed.sources.retain(|source, _| project.join(source).is_file());
    if listed.sources.len() == before {
        return Ok(false);
    }
    crate::util::files::save_json(&project.join(LIST), &listed)?;
    ignore(project, settings(project).1)?;
    Ok(true)
}

pub fn rename_source(project: &Path, old: &Path, new: &Path) -> anyhow::Result<Vec<String>> {
    let _one_at_a_time = locked();
    let (Ok(from), Ok(to)) = (old.strip_prefix(project).map(slashed), new.strip_prefix(project).map(slashed)) else { return Ok(vec![]) };
    let stem = |p: &Path| p.file_stem().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let (was, now) = (stem(old), stem(new));
    let mut listed = list(project);
    let Some(outputs) = listed.sources.remove(&from) else { return Ok(vec![]) };
    let mut state: State = read(&project.join(STATE));
    let mut ids: Ids = read(&project.join(IDS));
    let mut moved = vec![];
    let mut next = BTreeSet::new();
    let mut made = state.made.remove(&from).unwrap_or_default();
    for rel in outputs {
        let (folder, file) = rel.rsplit_once('/').unwrap_or(("", rel.as_str()));
        let renamed = file
            .strip_prefix(was.as_str())
            .filter(|rest| rest.starts_with(['.', '_', ' ']))
            .map(|rest| if folder.is_empty() { format!("{now}{rest}") } else { format!("{folder}/{now}{rest}") });
        let Some(target) = renamed.filter(|t| !project.join(t).exists() && project.join(&rel).is_file()) else {
            next.insert(rel);
            continue;
        };
        std::fs::rename(project.join(&rel), project.join(&target))?;
        for ending in SIDECARS {
            let (a, b) = (format!("{rel}{ending}"), format!("{target}{ending}"));
            if project.join(&a).is_file() {
                std::fs::rename(project.join(&a), project.join(&b))?;
            }
            if let Some(v) = ids.sidecars.remove(&a) {
                ids.sidecars.insert(b, v.replace(&format!("/{file}"), &format!("/{}", target.rsplit('/').next().unwrap_or(&target))));
            }
        }
        if let Some(v) = ids.scenes.remove(&rel) {
            ids.scenes.insert(target.clone(), v);
        }
        if let Some(h) = made.outputs.remove(&rel) {
            made.outputs.insert(target.clone(), h);
        }
        moved.push(target.clone());
        next.insert(target);
    }
    listed.sources.insert(to.clone(), next);
    state.made.insert(to, made);
    crate::util::files::save_json(&project.join(LIST), &listed)?;
    crate::util::files::save_json(&project.join(STATE), &state)?;
    crate::util::files::save_json(&project.join(IDS), &ids)?;
    ignore(project, settings(project).1)?;
    Ok(moved)
}

pub fn stale(project: &Path) -> Vec<PathBuf> {
    let state: State = read(&project.join(STATE));
    list(project)
        .sources
        .iter()
        .filter_map(|(source, outputs)| {
            let path = project.join(source);
            let bytes = std::fs::read(&path).ok()?;
            let missing = outputs.iter().any(|o| !project.join(o).is_file());
            let changed = state.made.get(source).is_none_or(|m| m.source != hash(&bytes));
            (missing || changed).then_some(path)
        })
        .collect()
}

pub fn settings(project: &Path) -> (bool, bool) {
    let about: workspace::About = read(&project.join(workspace::MARK));
    (!about.no_auto_export, about.commit_exports)
}

#[cfg(test)]
#[path = "../../tests/unit/project/auto_export/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/unit/project/auto_export/set_tests.rs"]
mod set_tests;
