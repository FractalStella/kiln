use crate::{tabs::fd::layout, workspace};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, BTreeSet}, path::{Path, PathBuf}};

pub struct ForgeFile { pub kind: &'static str, pub name: String, pub bytes: Vec<u8>, later: Option<Box<dyn FnOnce() -> Vec<u8> + Send>> }
impl ForgeFile {
    pub fn new(kind: &'static str, name: impl Into<String>, bytes: Vec<u8>) -> ForgeFile { ForgeFile { kind, name: name.into(), bytes, later: None } }
    pub fn later(kind: &'static str, name: impl Into<String>, make: impl FnOnce() -> Vec<u8> + Send + 'static) -> ForgeFile { ForgeFile { kind, name: name.into(), bytes: vec![], later: Some(Box::new(make)) } }
    pub fn make(&mut self) { if let Some(make) = self.later.take() { self.bytes = make(); } }
}

pub fn picture(shared: &crate::tabs::Shared, id: Option<u32>, stem: &str) -> Option<ForgeFile> {
    let texture = shared.texture(id?)?; let (w, h, pixels) = (texture.w, texture.h, texture.rgba.clone());
    let name: String = texture.name.chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') { c } else { '_' }).collect();
    Some(ForgeFile::later("textures", format!("{stem} {}.png", name.trim()), move || crate::project::png(w, h, &pixels, image::ExtendedColorType::Rgba8).unwrap_or_default()))
}

pub struct Job { pub project: PathBuf, pub game: PathBuf, pub source: PathBuf, pub files: Vec<ForgeFile>, pub commit_outputs: bool, pub tell: bool }
pub struct Done { pub tell: bool, pub name: String, pub result: Result<Report, String> }
static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
static QUEUE: std::sync::Mutex<Option<std::sync::mpsc::Sender<Job>>> = std::sync::Mutex::new(None);
static FINISHED: std::sync::Mutex<Vec<Done>> = std::sync::Mutex::new(Vec::new());
static WAITING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
fn locked() -> std::sync::MutexGuard<'static, ()> { LOCK.lock().unwrap_or_else(|e| e.into_inner()) }
pub fn waiting() -> usize { WAITING.load(std::sync::atomic::Ordering::SeqCst) }
pub fn finished() -> Vec<Done> { FINISHED.lock().map(|mut f| std::mem::take(&mut *f)).unwrap_or_default() }
fn run(mut job: Job) {
    let name = job.source.file_stem().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { for file in &mut job.files { file.make(); } job.files.retain(|f| !f.bytes.is_empty()); apply(&job.project, &job.game, &job.source, &job.files, job.commit_outputs) })).unwrap_or_else(|_| Err("making the files hit an internal error".into()));
    if let Ok(mut f) = FINISHED.lock() { f.push(Done { tell: job.tell, name, result }); }
}
pub fn queue(job: Job) {
    if cfg!(test) { run(job); return; }
    WAITING.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let Ok(mut slot) = QUEUE.lock() else { return };
    let sender = slot.get_or_insert_with(|| { let (tx, rx) = std::sync::mpsc::channel::<Job>(); std::thread::spawn(move || for job in rx { run(job); WAITING.fetch_sub(1, std::sync::atomic::Ordering::SeqCst); if let Some(c) = crate::tabs::fd::ctx() { c.request_repaint(); } }); tx });
    let _ = sender.send(job);
}
pub fn in_background(work: impl FnOnce() + Send + 'static) {
    struct Counted; impl Drop for Counted { fn drop(&mut self) { WAITING.fetch_sub(1, std::sync::atomic::Ordering::SeqCst); if let Some(c) = crate::tabs::fd::ctx() { c.request_repaint(); } } }
    WAITING.fetch_add(1, std::sync::atomic::Ordering::SeqCst); let counted = Counted;
    std::thread::spawn(move || { let _counted = counted; let _one_at_a_time = locked(); work(); });
}
pub type Pending<T> = std::sync::mpsc::Receiver<T>;
pub fn start<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Pending<T> { let (tx, rx) = std::sync::mpsc::channel(); in_background(move || { let _ = tx.send(work()); }); rx }
pub fn done<T>(slot: &mut Option<Pending<T>>) -> Option<Option<T>> {
    let got = match slot.as_ref()?.try_recv() { Ok(value) => Some(value), Err(std::sync::mpsc::TryRecvError::Disconnected) => None, Err(std::sync::mpsc::TryRecvError::Empty) => return None };
    *slot = None; Some(got)
}
pub fn wait() { for _ in 0..600 { if waiting() == 0 { return; } std::thread::sleep(std::time::Duration::from_millis(50)); } }

const LIST: &str = "kiln/exports.json";
const STATE: &str = ".kiln/export_state.json";
const IDS: &str = "kiln/godot_ids.json";
const SIDECARS: [&str; 2] = [".import", ".uid"];
const BEGIN: &str = "# Kiln generated files: begin (made again from the kiln folder)";
const END: &str = "# Kiln generated files: end";

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
pub struct List { pub sources: BTreeMap<String, BTreeSet<String>> }
#[derive(Serialize, Deserialize, Default, Clone, PartialEq)]
struct Ids { sidecars: BTreeMap<String, String>, scenes: BTreeMap<String, String> }
#[derive(Serialize, Deserialize, Default, Clone)]
struct Made { source: u64, outputs: BTreeMap<String, u64> }
#[derive(Serialize, Deserialize, Default, Clone)]
struct State { made: BTreeMap<String, Made> }

#[derive(Default, Debug, PartialEq)]
pub struct Report { pub written: Vec<String>, pub kept: Vec<String> }

pub fn hash(bytes: &[u8]) -> u64 { bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3)) }
fn read<T: Default + serde::de::DeserializeOwned>(file: &Path) -> T { std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
fn write<T: Serialize>(file: &Path, value: &T) -> Result<(), String> { if let Some(d) = file.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; } crate::project::write_bytes_atomic(file, &serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?).map_err(|e| e.to_string()) }
pub fn list(project: &Path) -> List { read(&project.join(LIST)) }
fn slashed(path: &Path) -> String { path.to_string_lossy().replace('\\', "/") }

pub fn target(project: &Path, game: &Path, file: &ForgeFile) -> Option<PathBuf> {
    if file.name.split(['/', '\\']).any(|part| part == "..") || Path::new(&file.name).is_absolute() { return None; }
    if file.kind.is_empty() { return Some(game.join(&file.name)); }
    let own = layout::overrides(project);
    let chosen = own.get(file.kind).map(|v| v.trim().trim_matches('/')).filter(|v| !v.is_empty()).and_then(|v| crate::tabs::fd::place::inside(project, v).ok());
    Some(chosen.unwrap_or_else(|| game.join(layout::kind(file.kind).map_or("assets", |k| k.folder))).join(&file.name))
}

pub fn res_dir(project: &Path, game: &Path, kind: &'static str) -> String {
    let folder = target(project, game, &ForgeFile::new(kind, "", vec![]));
    let inside = folder.and_then(|f| f.strip_prefix(game).ok().map(slashed)).unwrap_or_default();
    let inside = inside.trim_matches('/'); if inside.is_empty() { "res:".to_string() } else { format!("res://{inside}") }
}
pub fn game_folder() -> Option<(PathBuf, PathBuf)> { let project = workspace::current_folder()?; let game = workspace::games_in(&project).into_iter().next()?; Some((project, game)) }
fn godots_own(rel: &str) -> bool { rel.ends_with(".import") || rel.ends_with(".uid") }

fn uid_in(text: &str) -> Option<&str> { let from = text.find("uid://")?; let rest = &text[from..]; let end = rest.find(|c: char| c == '"' || c.is_whitespace()).unwrap_or(rest.len()); Some(&rest[..end]) }
fn has_header_uid(rel: &str) -> bool { rel.ends_with(".tscn") || rel.ends_with(".tres") }
fn header_uid(bytes: &[u8]) -> Option<String> { let text = std::str::from_utf8(bytes).ok()?; let first = text.lines().next()?; if !first.starts_with("[gd_") { return None; } uid_in(first).map(str::to_string) }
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
fn fingerprint(rel: &str, bytes: &[u8]) -> u64 { if has_header_uid(rel) { hash(&without_header_uid(bytes)) } else { hash(bytes) } }

pub fn keep_godot_ids(project: &Path) -> Result<Vec<String>, String> { let _one_at_a_time = locked(); keep_ids(project) }
fn keep_ids(project: &Path) -> Result<Vec<String>, String> {
    if settings(project).1 { return Ok(vec![]); }
    let listed = list(project); if listed.sources.is_empty() { return Ok(vec![]); }
    let mut ids: Ids = read(&project.join(IDS)); let before = ids.clone(); let mut restored = vec![];
    for rel in listed.sources.values().flatten() {
        let output = project.join(rel);
        for ending in SIDECARS {
            let name = format!("{rel}{ending}"); let file = project.join(&name);
            match (ids.sidecars.get(&name).cloned(), std::fs::read_to_string(&file).ok()) {
                (None, Some(now)) => { ids.sidecars.insert(name, now); }
                (Some(saved), Some(now)) if saved != now => {
                    if uid_in(&saved).is_some() && uid_in(&saved) != uid_in(&now) { crate::project::write_bytes_atomic(&file, saved.as_bytes()).map_err(|e| e.to_string())?; restored.push(name); }
                    else { ids.sidecars.insert(name, now); }
                }
                (Some(saved), None) if output.is_file() => { crate::project::write_bytes_atomic(&file, saved.as_bytes()).map_err(|e| e.to_string())?; restored.push(name); }
                _ => {}
            }
        }
        if has_header_uid(rel) && let Ok(bytes) = std::fs::read(&output) {
            match (ids.scenes.get(rel).cloned(), header_uid(&bytes)) {
                (None, Some(now)) => { ids.scenes.insert(rel.clone(), now); }
                (Some(saved), now) if now.as_deref() != Some(saved.as_str()) => { crate::project::write_bytes_atomic(&output, &with_header_uid(&bytes, &saved)).map_err(|e| e.to_string())?; restored.push(rel.clone()); }
                _ => {}
            }
        }
    }
    if ids != before { write(&project.join(IDS), &ids)?; }
    Ok(restored)
}

pub fn with_block(existing: &str, paths: &BTreeSet<String>) -> String {
    let mut kept: Vec<&str> = vec![]; let mut inside = false;
    for line in existing.lines() { if line == BEGIN { inside = true; } else if line == END { inside = false; } else if !inside { kept.push(line); } }
    while kept.last().is_some_and(|l| l.trim().is_empty()) { kept.pop(); }
    let mut out = kept.join("\n"); if !out.is_empty() { out.push('\n'); }
    if !out.lines().any(|l| l.trim() == ".kiln/") { out.push_str(".kiln/\n"); }
    if !paths.is_empty() { out.push('\n'); out.push_str(BEGIN); out.push('\n'); for p in paths { out.push('/'); out.push_str(p); out.push('\n'); } out.push_str(END); out.push('\n'); }
    out
}

pub fn ignore(project: &Path, commit_outputs: bool) -> Result<(), String> {
    if !project.join(".git").exists() { return Ok(()); }
    let paths: BTreeSet<String> = if commit_outputs { BTreeSet::new() } else { list(project).sources.iter().filter(|(source, _)| project.join(source).is_file()).flat_map(|(_, outputs)| outputs.iter().cloned()).collect() };
    let file = project.join(".gitignore"); let old = std::fs::read_to_string(&file).unwrap_or_default(); let new = with_block(&old, &paths);
    if new != old { std::fs::write(file, new).map_err(|e| e.to_string())?; }
    Ok(())
}

pub fn apply(project: &Path, game: &Path, source: &Path, files: &[ForgeFile], commit_outputs: bool) -> Result<Report, String> {
    let _one_at_a_time = locked();
    let mut report = Report::default();
    let Ok(source_rel) = source.strip_prefix(project).map(slashed) else { return Ok(report) };
    if files.is_empty() { return Ok(report); }
    keep_ids(project)?;
    let kept_ids: Ids = if commit_outputs { Ids::default() } else { read(&project.join(IDS)) };
    let mut listed = list(project); let before = listed.clone(); let mut state: State = read(&project.join(STATE));
    let ours: BTreeSet<String> = listed.sources.values().flatten().cloned().collect();
    let mut made = Made { source: std::fs::read(source).map(|b| hash(&b)).unwrap_or_default(), outputs: BTreeMap::new() };
    let mut outputs = BTreeSet::new();
    for file in files {
        let Some(path) = target(project, game, file) else { continue };
        let Ok(rel) = path.strip_prefix(project).map(slashed) else { continue };
        let known = state.made.values().find_map(|m| m.outputs.get(&rel).copied());
        let fresh = fingerprint(&rel, &file.bytes);
        if godots_own(&rel) { if !path.exists() { if let Some(d) = path.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; } crate::project::write_bytes_atomic(&path, &file.bytes).map_err(|e| e.to_string())?; } continue; }
        if let Ok(current) = std::fs::read(&path) {
            let now = fingerprint(&rel, &current);
            if now == fresh { made.outputs.insert(rel.clone(), fresh); outputs.insert(rel); continue; }
            let edited = match known { Some(wrote) => wrote != now, None => !ours.contains(&rel) };
            if edited { if let Some(wrote) = known { made.outputs.insert(rel.clone(), wrote); outputs.insert(rel.clone()); } report.kept.push(rel); continue; }
        }
        if let Some(d) = path.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
        let uid = if has_header_uid(&rel) { std::fs::read(&path).ok().and_then(|b| header_uid(&b)).or_else(|| kept_ids.scenes.get(&rel).cloned()) } else { None };
        let content = match &uid { Some(uid) if header_uid(&file.bytes).is_none() => with_header_uid(&file.bytes, uid), _ => file.bytes.clone() };
        crate::project::write_bytes_atomic(&path, &content).map_err(|e| e.to_string())?;
        made.outputs.insert(rel.clone(), fresh); outputs.insert(rel.clone()); report.written.push(rel);
    }
    for m in state.made.values_mut() { for rel in &outputs { m.outputs.remove(rel); } }
    state.made.insert(source_rel.clone(), made); write(&project.join(STATE), &state)?;
    if outputs.is_empty() { listed.sources.remove(&source_rel); } else { listed.sources.insert(source_rel, outputs); }
    if listed != before { write(&project.join(LIST), &listed)?; }
    ignore(project, commit_outputs)?;
    keep_ids(project)?;
    Ok(report)
}

pub fn forget_missing(project: &Path) -> Result<bool, String> {
    let _one_at_a_time = locked();
    let mut listed = list(project); let before = listed.sources.len();
    listed.sources.retain(|source, _| project.join(source).is_file());
    if listed.sources.len() == before { return Ok(false); }
    write(&project.join(LIST), &listed)?;
    ignore(project, settings(project).1)?;
    Ok(true)
}

pub fn rename_source(project: &Path, old: &Path, new: &Path) -> Result<Vec<String>, String> {
    let _one_at_a_time = locked();
    let (Ok(from), Ok(to)) = (old.strip_prefix(project).map(slashed), new.strip_prefix(project).map(slashed)) else { return Ok(vec![]) };
    let stem = |p: &Path| p.file_stem().map_or_else(String::new, |n| n.to_string_lossy().into_owned()); let (was, now) = (stem(old), stem(new));
    let mut listed = list(project); let Some(outputs) = listed.sources.remove(&from) else { return Ok(vec![]) };
    let mut state: State = read(&project.join(STATE)); let mut ids: Ids = read(&project.join(IDS)); let mut moved = vec![]; let mut next = BTreeSet::new();
    let mut made = state.made.remove(&from).unwrap_or_default();
    for rel in outputs {
        let (folder, file) = rel.rsplit_once('/').unwrap_or(("", rel.as_str()));
        let renamed = file.strip_prefix(was.as_str()).filter(|rest| rest.starts_with(['.', '_', ' '])).map(|rest| if folder.is_empty() { format!("{now}{rest}") } else { format!("{folder}/{now}{rest}") });
        let Some(target) = renamed.filter(|t| !project.join(t).exists() && project.join(&rel).is_file()) else { next.insert(rel); continue };
        std::fs::rename(project.join(&rel), project.join(&target)).map_err(|e| e.to_string())?;
        for ending in SIDECARS {
            let (a, b) = (format!("{rel}{ending}"), format!("{target}{ending}"));
            if project.join(&a).is_file() { std::fs::rename(project.join(&a), project.join(&b)).map_err(|e| e.to_string())?; }
            if let Some(v) = ids.sidecars.remove(&a) { ids.sidecars.insert(b, v.replace(&format!("/{file}"), &format!("/{}", target.rsplit('/').next().unwrap_or(&target)))); }
        }
        if let Some(v) = ids.scenes.remove(&rel) { ids.scenes.insert(target.clone(), v); }
        if let Some(h) = made.outputs.remove(&rel) { made.outputs.insert(target.clone(), h); }
        moved.push(target.clone()); next.insert(target);
    }
    listed.sources.insert(to.clone(), next); state.made.insert(to, made);
    write(&project.join(LIST), &listed)?; write(&project.join(STATE), &state)?; write(&project.join(IDS), &ids)?;
    ignore(project, settings(project).1)?;
    Ok(moved)
}

pub fn stale(project: &Path) -> Vec<PathBuf> {
    let state: State = read(&project.join(STATE));
    list(project).sources.iter().filter_map(|(source, outputs)| {
        let path = project.join(source); let bytes = std::fs::read(&path).ok()?;
        let missing = outputs.iter().any(|o| !project.join(o).is_file());
        let changed = state.made.get(source).is_none_or(|m| m.source != hash(&bytes));
        (missing || changed).then_some(path)
    }).collect()
}

pub fn settings(project: &Path) -> (bool, bool) { let about: workspace::About = read(&project.join(workspace::MARK)); (!about.no_auto_export, about.commit_exports) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn background_work_reports_back_and_quitting_waits_for_it() {
        let mut slot = Some(start(|| { std::thread::sleep(std::time::Duration::from_millis(40)); 7 })); assert!(waiting() > 0); assert!(done(&mut slot).is_none());
        wait(); assert_eq!(done(&mut slot), Some(Some(7))); assert!(slot.is_none() && done(&mut slot).is_none());
        let mut broken: Option<Pending<u8>> = Some(start(|| panic!("on purpose"))); wait(); assert_eq!(done(&mut broken), Some(None));
    }
    fn temp(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("kiln-autoexp-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(d.join("kiln/story")).unwrap(); std::fs::create_dir_all(d.join(".git")).unwrap(); std::fs::write(d.join("project.godot"), "config_version=5\n").unwrap(); d }
    #[test] fn saved_work_reaches_the_game_and_comes_back_after_a_clone() {
        let d = temp("flow"); let source = d.join("kiln/story/tale.kdlg"); std::fs::write(&source, "v1").unwrap();
        let files = |t: &str| vec![ForgeFile::new("sprites", "a.png", t.as_bytes().to_vec())];
        let r = apply(&d, &d, &source, &files("one"), false).unwrap(); assert_eq!(r.written, ["assets/sprites/a.png"]);
        assert!(std::fs::read_to_string(d.join(".gitignore")).unwrap().contains("/assets/sprites/a.png"));
        std::fs::write(d.join("assets/sprites/a.png.import"), "uid").unwrap();
        assert_eq!(apply(&d, &d, &source, &files("two"), false).unwrap().written.len(), 1);
        assert_eq!(std::fs::read_to_string(d.join("assets/sprites/a.png.import")).unwrap(), "uid", "Godot's settings file is never touched");
        assert!(stale(&d).is_empty());
        apply(&d, &d, &source, &[ForgeFile::new("sprites", "a.png.import", b"fresh".to_vec()), ForgeFile::new("sprites", "a.png", b"two".to_vec())], false).unwrap();
        assert_eq!(std::fs::read_to_string(d.join("assets/sprites/a.png.import")).unwrap(), "uid"); assert!(!std::fs::read_to_string(d.join(".gitignore")).unwrap().contains("a.png.import"));
        assert_eq!(res_dir(&d, &d, "sprites"), "res://assets/sprites"); assert_eq!(res_dir(&d, &d, ""), "res:");
        std::fs::remove_file(d.join("assets/sprites/a.png")).unwrap(); std::fs::remove_dir_all(d.join(".kiln")).unwrap(); assert_eq!(stale(&d), vec![source.clone()]);
        assert_eq!(apply(&d, &d, &source, &files("two"), false).unwrap().written.len(), 1);
        std::fs::write(d.join("assets/sprites/a.png"), "edited by hand").unwrap();
        let r = apply(&d, &d, &source, &files("three"), false).unwrap(); assert_eq!((r.written.len(), r.kept.len()), (0, 1)); assert_eq!(std::fs::read_to_string(d.join("assets/sprites/a.png")).unwrap(), "edited by hand");
        let _ = std::fs::remove_dir_all(d);
    }
    #[test] fn removing_a_source_gives_its_files_back_to_git() {
        let d = temp("gone"); let source = d.join("kiln/story/old.kdlg"); std::fs::write(&source, "s").unwrap();
        apply(&d, &d, &source, &[ForgeFile::new("sprites", "kept.png", b"x".to_vec())], false).unwrap();
        std::fs::remove_file(&source).unwrap(); assert!(forget_missing(&d).unwrap());
        assert!(d.join("assets/sprites/kept.png").is_file() && !std::fs::read_to_string(d.join(".gitignore")).unwrap().contains("kept.png") && list(&d).sources.is_empty());
        assert!(!forget_missing(&d).unwrap());
        let _ = std::fs::remove_dir_all(d);
    }
    #[test] fn godot_ids_and_import_settings_come_back_after_they_are_lost() {
        let d = temp("ids"); let source = d.join("kiln/story/s.kdlg"); std::fs::write(&source, "s").unwrap();
        let files = || vec![ForgeFile::new("sprites", "a.png", b"pic".to_vec()), ForgeFile::new("levels", "m.tscn", b"[gd_scene format=3]\n[node name=\"M\" type=\"Node\"]\n".to_vec())];
        apply(&d, &d, &source, &files(), false).unwrap();
        let side = d.join("assets/sprites/a.png.import"); let scene = d.join("assets/levels/m.tscn");
        std::fs::write(&side, "[remap]\nuid=\"uid://first\"\n[params]\nfilter=false\n").unwrap();
        std::fs::write(&scene, with_header_uid(&std::fs::read(&scene).unwrap(), "uid://level")).unwrap();
        assert!(keep_godot_ids(&d).unwrap().is_empty()); assert!(std::fs::read_to_string(d.join("kiln/godot_ids.json")).unwrap().contains("uid://first"));
        std::fs::remove_file(&side).unwrap(); assert_eq!(keep_godot_ids(&d).unwrap(), ["assets/sprites/a.png.import"]); assert!(std::fs::read_to_string(&side).unwrap().contains("filter=false"));
        std::fs::write(&side, "[remap]\nuid=\"uid://second\"\n").unwrap(); keep_godot_ids(&d).unwrap(); assert!(std::fs::read_to_string(&side).unwrap().contains("uid://first"), "a replaced ID is put back");
        std::fs::write(&side, "[remap]\nuid=\"uid://first\"\n[params]\nfilter=true\n").unwrap(); assert!(keep_godot_ids(&d).unwrap().is_empty()); assert!(std::fs::read_to_string(d.join("kiln/godot_ids.json")).unwrap().contains("filter=true"), "a changed setting is remembered");
        for gone in [&side, &scene, &d.join("assets/sprites/a.png")] { std::fs::remove_file(gone).unwrap(); } std::fs::remove_dir_all(d.join(".kiln")).unwrap();
        let report = apply(&d, &d, &source, &files(), false).unwrap(); assert!(report.kept.is_empty(), "{report:?}");
        assert!(std::fs::read_to_string(&scene).unwrap().starts_with("[gd_scene format=3 uid=\"uid://level\"]")); assert!(std::fs::read_to_string(&side).unwrap().contains("filter=true"));
        let again = apply(&d, &d, &source, &files(), false).unwrap(); assert!(again.written.is_empty() && again.kept.is_empty(), "{again:?}");
        let _ = std::fs::remove_dir_all(d);
    }
    #[test] fn renaming_a_source_takes_its_game_files_along() {
        let d = temp("ren"); let old = d.join("kiln/story/old name.kdlg"); std::fs::write(&old, "s").unwrap();
        apply(&d, &d, &old, &[ForgeFile::new("sprites", "old name.png", b"x".to_vec())], false).unwrap(); std::fs::write(d.join("assets/sprites/old name.png.import"), "uid=\"uid://keep\"").unwrap();
        let new = d.join("kiln/story/new.kdlg"); std::fs::rename(&old, &new).unwrap();
        assert_eq!(rename_source(&d, &old, &new).unwrap(), ["assets/sprites/new.png"]);
        assert!(d.join("assets/sprites/new.png").is_file() && d.join("assets/sprites/new.png.import").is_file() && !d.join("assets/sprites/old name.png").exists());
        assert!(std::fs::read_to_string(d.join(".gitignore")).unwrap().contains("/assets/sprites/new.png"));
        assert!(apply(&d, &d, &new, &[ForgeFile::new("sprites", "new.png", b"y".to_vec())], false).unwrap().kept.is_empty());
        let _ = std::fs::remove_dir_all(d);
    }
    #[test] fn a_file_kiln_did_not_make_is_left_alone() {
        let d = temp("own"); let source = d.join("kiln/story/x.kdlg"); std::fs::write(&source, "s").unwrap(); std::fs::create_dir_all(d.join("assets/sprites")).unwrap(); std::fs::write(d.join("assets/sprites/hero.png"), "mine").unwrap();
        let r = apply(&d, &d, &source, &[ForgeFile::new("sprites", "hero.png", b"theirs".to_vec())], false).unwrap();
        assert_eq!(r.kept.len(), 1); assert_eq!(std::fs::read_to_string(d.join("assets/sprites/hero.png")).unwrap(), "mine");
        assert!(!std::fs::read_to_string(d.join(".gitignore")).unwrap_or_default().contains("hero.png"));
        assert!(target(&d, &d, &ForgeFile::new("", "../out", vec![])).is_none());
        let _ = std::fs::remove_dir_all(d);
    }
    #[test] fn the_ignore_block_is_rewritten_in_place() {
        let first = with_block("builds/\n", &BTreeSet::from(["a.png".to_string()])); assert!(first.starts_with("builds/\n.kiln/\n") && first.contains("/a.png"));
        let again = with_block(&first, &BTreeSet::new()); assert_eq!(again, "builds/\n.kiln/\n");
    }
}
