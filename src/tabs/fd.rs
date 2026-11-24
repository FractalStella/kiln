use super::{notify, Level};
use eframe::egui;
use std::{collections::HashMap, path::{Path, PathBuf}, sync::{mpsc, Mutex, OnceLock}};

static CTX: OnceLock<egui::Context> = OnceLock::new();
static PENDING: Mutex<Vec<(String, mpsc::Receiver<Vec<PathBuf>>)>> = Mutex::new(Vec::new());
static READY: Mutex<Option<HashMap<String, Vec<PathBuf>>>> = Mutex::new(None);

pub fn init(ctx: &egui::Context) { let _ = CTX.set(ctx.clone()); }
pub fn ctx() -> Option<egui::Context> { CTX.get().cloned() }
static GAME: Mutex<Option<PathBuf>> = Mutex::new(None);
/// The project open in the Engine tab: every save and folder dialog starts inside it, so assets made in any module land in the game.
pub fn game_project() -> Option<PathBuf> { GAME.lock().ok().and_then(|g| g.clone()).filter(|p| p.is_dir()) }
pub fn set_game_project(p: Option<PathBuf>) { if let Ok(mut g) = GAME.lock() { *g = p; } }
fn in_game(d: rfd::FileDialog) -> rfd::FileDialog { match GAME.lock().ok().and_then(|g| g.clone()) { Some(p) if p.is_dir() => d.set_directory(p), _ => d } }

pub fn res_prefix(dir: &Path) -> String {
    let game: Option<PathBuf> = GAME.lock().ok().and_then(|g| g.clone());
    match game.and_then(|g| dir.strip_prefix(&g).ok().map(|r| r.to_string_lossy().replace('\\', "/"))) { Some(rel) if rel.is_empty() => "res://".to_string(), Some(rel) => format!("res://{}/", rel.trim_matches('/')), None => "res://".to_string() }
}
fn repaint() { if let Some(c) = CTX.get() { c.request_repaint(); } }

pub fn save(dialog: impl FnOnce() -> rfd::FileDialog + Send + 'static, write: impl FnOnce(&Path) -> Result<String, String> + Send + 'static) {
    #[cfg(test)] { let _ = (dialog, write); return; }
    #[allow(unreachable_code)]
    std::thread::spawn(move || { if let Some(p) = in_game(dialog()).save_file() { match write(&p) { Ok(m) => notify(Level::Success, m), Err(e) => notify(Level::Error, e) } } repaint(); });
}
#[cfg(test)] pub static TEST_OUT: Mutex<Option<PathBuf>> = Mutex::new(None);
pub fn save_into(dialog: impl FnOnce() -> rfd::FileDialog + Send + 'static, write: impl FnOnce(&Path) -> Result<String, String> + Send + 'static) {
    #[cfg(test)] { let _ = dialog; if let Some(d) = TEST_OUT.lock().ok().and_then(|g| g.clone()) { match write(&d) { Ok(m) => notify(Level::Success, m), Err(e) => notify(Level::Error, e) } } return; }
    #[allow(unreachable_code)]
    std::thread::spawn(move || { if let Some(p) = in_game(dialog()).pick_folder() { match write(&p) { Ok(m) => notify(Level::Success, m), Err(e) => notify(Level::Error, e) } } repaint(); });
}
pub fn save_bytes(dialog: impl FnOnce() -> rfd::FileDialog + Send + 'static, bytes: Vec<u8>) {
    save(dialog, move |p| std::fs::write(p, &bytes).map(|_| format!("Saved {}", p.display())).map_err(|e| format!("Could not write {}: {e}", p.display())));
}
enum Pick { One, Many, Folder, Save }
fn start(key: &str, dialog: impl FnOnce() -> rfd::FileDialog + Send + 'static, how: Pick) {
    #[cfg(test)] { let _ = (key, dialog, how); return; }
    #[allow(unreachable_code)]
    if busy(key) { return; } let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || { let d = match how { Pick::Folder | Pick::Save => in_game(dialog()), _ => dialog() }; let r = match how { Pick::One => d.pick_file().into_iter().collect(), Pick::Many => d.pick_files().unwrap_or_default(), Pick::Folder => d.pick_folder().into_iter().collect(), Pick::Save => d.save_file().into_iter().collect() }; let _ = tx.send(r); repaint(); });
    if let Ok(mut p) = PENDING.lock() { p.push((key.to_string(), rx)); }
}
pub fn pick(key: &str, dialog: impl FnOnce() -> rfd::FileDialog + Send + 'static) { start(key, dialog, Pick::One) }
pub fn pick_many(key: &str, dialog: impl FnOnce() -> rfd::FileDialog + Send + 'static) { start(key, dialog, Pick::Many) }
pub fn ask_save(key: &str, dialog: impl FnOnce() -> rfd::FileDialog + Send + 'static) { start(key, dialog, Pick::Save) }
pub fn pick_folder(key: &str, dialog: impl FnOnce() -> rfd::FileDialog + Send + 'static) { start(key, dialog, Pick::Folder) }
fn collect() {
    let Ok(mut p) = PENDING.lock() else { return }; let Ok(mut r) = READY.lock() else { return }; let ready = r.get_or_insert_with(HashMap::new);
    p.retain(|(k, rx)| match rx.try_recv() { Ok(v) => { if !v.is_empty() { ready.insert(k.clone(), v); } false } Err(mpsc::TryRecvError::Empty) => true, Err(_) => false });
}
pub fn take_many(key: &str) -> Option<Vec<PathBuf>> { collect(); READY.lock().ok()?.as_mut()?.remove(key) }
pub fn take(key: &str) -> Option<PathBuf> { take_many(key).and_then(|v| v.into_iter().next()) }
pub fn take_peek(key: &str) -> bool { collect(); READY.lock().map(|r| r.as_ref().is_some_and(|m| m.contains_key(key))).unwrap_or(false) }
pub fn busy(key: &str) -> bool { PENDING.lock().map(|p| p.iter().any(|(k, _)| k == key)).unwrap_or(false) }
