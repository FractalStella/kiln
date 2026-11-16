//! Native file dialogs off the UI thread. A blocking dialog freezes the window while it is open, and Wayland desktops then offer to kill the
//! "unresponsive" app. Saves run the dialog and the write on a worker and report through a notification; opens are started with a key and
//! the chosen path is collected on a later frame with `take` / `take_many`.
use super::{notify, Level};
use eframe::egui;
use std::{collections::HashMap, path::{Path, PathBuf}, sync::{mpsc, Mutex, OnceLock}};

static CTX: OnceLock<egui::Context> = OnceLock::new();
static PENDING: Mutex<Vec<(String, mpsc::Receiver<Vec<PathBuf>>)>> = Mutex::new(Vec::new());
static READY: Mutex<Option<HashMap<String, Vec<PathBuf>>>> = Mutex::new(None);

/// Called once by the shell so finished dialogs can wake the UI.
pub fn init(ctx: &egui::Context) { let _ = CTX.set(ctx.clone()); }
/// The UI context, for worker threads that need to wake the window.
pub fn ctx() -> Option<egui::Context> { CTX.get().cloned() }
fn repaint() { if let Some(c) = CTX.get() { c.request_repaint(); } }

/// Ask for a file name, then write it on the worker: `write` returns the message for the notification (Err = shown as an error).
pub fn save(dialog: impl FnOnce() -> rfd::FileDialog + Send + 'static, write: impl FnOnce(&Path) -> Result<String, String> + Send + 'static) {
    #[cfg(test)] { let _ = (dialog, write); return; }
    #[allow(unreachable_code)]
    std::thread::spawn(move || { if let Some(p) = dialog().save_file() { match write(&p) { Ok(m) => notify(Level::Success, m), Err(e) => notify(Level::Error, e) } } repaint(); });
}
/// Like `save`, for a folder.
pub fn save_into(dialog: impl FnOnce() -> rfd::FileDialog + Send + 'static, write: impl FnOnce(&Path) -> Result<String, String> + Send + 'static) {
    #[cfg(test)] { let _ = (dialog, write); return; }
    #[allow(unreachable_code)]
    std::thread::spawn(move || { if let Some(p) = dialog().pick_folder() { match write(&p) { Ok(m) => notify(Level::Success, m), Err(e) => notify(Level::Error, e) } } repaint(); });
}
/// Write `bytes` to a chosen file (the common case of `save`).
pub fn save_bytes(dialog: impl FnOnce() -> rfd::FileDialog + Send + 'static, bytes: Vec<u8>) {
    save(dialog, move |p| std::fs::write(p, &bytes).map(|_| format!("Saved {}", p.display())).map_err(|e| format!("Could not write {}: {e}", p.display())));
}
enum Pick { One, Many, Folder, Save }
fn start(key: &str, dialog: impl FnOnce() -> rfd::FileDialog + Send + 'static, how: Pick) {
    #[cfg(test)] { let _ = (key, dialog, how); return; }
    #[allow(unreachable_code)]
    if busy(key) { return; } let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || { let d = dialog(); let r = match how { Pick::One => d.pick_file().into_iter().collect(), Pick::Many => d.pick_files().unwrap_or_default(), Pick::Folder => d.pick_folder().into_iter().collect(), Pick::Save => d.save_file().into_iter().collect() }; let _ = tx.send(r); repaint(); });
    if let Ok(mut p) = PENDING.lock() { p.push((key.to_string(), rx)); }
}
/// Start picking one file / several files / a folder under `key`; collect the answer with `take(key)` / `take_many(key)` on later frames.
pub fn pick(key: &str, dialog: impl FnOnce() -> rfd::FileDialog + Send + 'static) { start(key, dialog, Pick::One) }
pub fn pick_many(key: &str, dialog: impl FnOnce() -> rfd::FileDialog + Send + 'static) { start(key, dialog, Pick::Many) }
/// Ask for a file name to save to under `key` (for saves that need the UI thread afterwards, e.g. GPU or progress-reporting work).
pub fn ask_save(key: &str, dialog: impl FnOnce() -> rfd::FileDialog + Send + 'static) { start(key, dialog, Pick::Save) }
pub fn pick_folder(key: &str, dialog: impl FnOnce() -> rfd::FileDialog + Send + 'static) { start(key, dialog, Pick::Folder) }
fn collect() {
    let Ok(mut p) = PENDING.lock() else { return }; let Ok(mut r) = READY.lock() else { return }; let ready = r.get_or_insert_with(HashMap::new);
    p.retain(|(k, rx)| match rx.try_recv() { Ok(v) => { if !v.is_empty() { ready.insert(k.clone(), v); } false } Err(mpsc::TryRecvError::Empty) => true, Err(_) => false });
}
/// The paths chosen for `key` (once), if the dialog has finished.
pub fn take_many(key: &str) -> Option<Vec<PathBuf>> { collect(); READY.lock().ok()?.as_mut()?.remove(key) }
pub fn take(key: &str) -> Option<PathBuf> { take_many(key).and_then(|v| v.into_iter().next()) }
/// An answer for `key` is waiting (without taking it).
pub fn take_peek(key: &str) -> bool { collect(); READY.lock().map(|r| r.as_ref().is_some_and(|m| m.contains_key(key))).unwrap_or(false) }
/// A dialog for `key` is still open.
pub fn busy(key: &str) -> bool { PENDING.lock().map(|p| p.iter().any(|(k, _)| k == key)).unwrap_or(false) }
