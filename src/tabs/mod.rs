//! Workspace tabs. Every tab implements `Tab`; the shell owns the window, the rail, undo-free project IO and the shared texture library.
use crate::gpu::Gpu;
use eframe::{egui, egui_wgpu};
use std::{any::Any, collections::HashMap, path::Path, sync::{Arc, Mutex}};

pub mod animate; pub mod fd; pub mod build; pub mod dialogue; pub mod generate; pub mod library; pub mod music; pub mod nodes; pub mod paint; pub mod patterns; mod patterns_hd; pub mod rig2d; pub mod shaders; pub mod studio; pub mod world;

/// A named RGBA8 image (straight alpha) visible to every tab: Paint / Generate / Patterns publish textures, Build / Shaders / Library consume them.
#[derive(Clone)]
pub struct SharedTex { pub id: u32, pub name: String, pub w: u32, pub h: u32, pub rgba: Arc<Vec<u8>>, pub rev: u32 }
/// A change to the shared texture library, delivered through [`Shared::poll`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SharedEvent { Added(u32), Removed(u32), Renamed(u32), Updated(u32), /// the whole library was replaced (project opened)
    Reset }

/// The shared texture library; changes to it are logged process-wide (see below).
///
/// Change notifications: ANY mutation of `textures` (via the helper methods or directly) is detected by the shell, which diffs the
/// library against a shadow copy before and after every tab `ui()` call and appends [`SharedEvent`]s to `log`. A tab that keeps
/// texture ids (selection, caches, open documents ...) stores a `cursor: u64` (start at 0) and each frame does
/// `for ev in cx.shared.poll(&mut self.cursor) { match ev { SharedEvent::Removed(id) => .., SharedEvent::Renamed(id) => .., .. } }`.
/// Events a tab caused itself come back to it too; compare `SharedTex::rev` to ignore your own `Updated`.
#[derive(Default)]
pub struct Shared { pub textures: Vec<SharedTex>, pub next_id: u32 }
#[derive(Default)]
struct EvLog { log: Vec<(u64, SharedEvent)>, seq: u64, shadow: Vec<(u32, String, u32)>, focus: Option<u32> }
impl EvLog { fn push(&mut self, e: SharedEvent) { self.seq += 1; let n = self.seq; self.log.push((n, e)); if self.log.len() > 1024 { self.log.drain(..256); } } }
// The change log lives outside `Shared` so that `Shared { textures, next_id }` literals elsewhere keep compiling; there is one live library per process.
static EVENTS: Mutex<EvLog> = Mutex::new(EvLog { log: Vec::new(), seq: 0, shadow: Vec::new(), focus: None });
fn evlog() -> std::sync::MutexGuard<'static, EvLog> { EVENTS.lock().unwrap_or_else(|e| e.into_inner()) }
impl Shared {
    pub fn add_texture(&mut self, name: &str, w: u32, h: u32, rgba: Vec<u8>) -> u32 {
        self.next_id += 1; let id = self.next_id; let mut n = name.to_string(); let mut i = 2;
        while self.textures.iter().any(|t| t.name == n) { n = format!("{name}_{i}"); i += 1; }
        self.textures.push(SharedTex { id, name: n, w, h, rgba: Arc::new(rgba), rev: 1 }); id
    }
    /// Replace the pixels of an existing texture (bumps `rev` so consumers re-upload).
    pub fn update_texture(&mut self, id: u32, w: u32, h: u32, rgba: Vec<u8>) { if let Some(t) = self.textures.iter_mut().find(|t| t.id == id) { t.w = w; t.h = h; t.rgba = Arc::new(rgba); t.rev += 1; } }
    pub fn remove_texture(&mut self, id: u32) { self.textures.retain(|t| t.id != id); }
    pub fn rename_texture(&mut self, id: u32, name: &str) { if let Some(t) = self.textures.iter_mut().find(|t| t.id == id) { t.name = name.to_string(); } }
    /// Replace the whole library (project open): clears textures, keeps the change log monotonic and emits `Reset`.
    pub fn reset(&mut self) { self.textures.clear(); self.next_id = 0; let mut l = evlog(); l.shadow.clear(); l.push(SharedEvent::Reset); }
    /// Newest event sequence number; initialise a `cursor` with this to ignore history.
    pub fn cursor(&self) -> u64 { evlog().seq }
    /// Events newer than `*cursor` (advances it).
    pub fn poll(&self, cursor: &mut u64) -> Vec<SharedEvent> { let l = evlog(); let v = l.log.iter().filter(|(n, _)| n > cursor).map(|(_, e)| e.clone()).collect(); *cursor = l.seq; v }
    /// Diff `textures` against the shadow copy and log what changed. Called by the shell around every tab `ui()`; cheap (no pixel access).
    pub fn sync_events(&mut self) {
        let mut l = evlog(); let mut ev = vec![];
        for (id, name, rev) in &l.shadow { match self.textures.iter().find(|t| t.id == *id) { None => ev.push(SharedEvent::Removed(*id)), Some(t) => { if &t.name != name { ev.push(SharedEvent::Renamed(*id)); } if t.rev != *rev { ev.push(SharedEvent::Updated(*id)); } } } }
        for t in &self.textures { if !l.shadow.iter().any(|(id, _, _)| *id == t.id) { ev.push(SharedEvent::Added(t.id)); let cur = CUR_TAB.lock().map(|c| c.clone()).unwrap_or_default(); if !cur.is_empty() { if let Ok(mut o) = TEX_ORIGIN.lock() { o.get_or_insert_with(HashMap::new).entry(t.id).or_insert(cur); } } } }
        if ev.is_empty() { return; }
        l.shadow = self.textures.iter().map(|t| (t.id, t.name.clone(), t.rev)).collect(); for e in ev { l.push(e); }
    }
    /// Ask the next consumer (Paint) to select this texture.
    pub fn request_focus(&mut self, id: u32) { evlog().focus = Some(id); }
    pub fn take_focus(&mut self) -> Option<u32> { evlog().focus.take() }
    pub fn texture(&self, id: u32) -> Option<&SharedTex> { self.textures.iter().find(|t| t.id == id) }
}

static CUR_TAB: Mutex<String> = Mutex::new(String::new());
static TEX_ORIGIN: Mutex<Option<HashMap<u32, String>>> = Mutex::new(None);
/// Shell side: the tab whose `ui()` is running (textures added meanwhile are recorded as created there); "" outside tab code.
pub fn set_current_tab(id: &str) { if let Ok(mut c) = CUR_TAB.lock() { c.clear(); c.push_str(id); } }
/// Which workspace created a shared texture (this session), e.g. "paint".
pub fn texture_origin(id: u32) -> Option<String> { TEX_ORIGIN.lock().ok()?.as_ref()?.get(&id).cloned() }
static TAB_REQ: Mutex<Option<String>> = Mutex::new(None);
/// Ask the shell to switch to the tab with this id (e.g. `request_tab("paint")`). Honoured at the end of the current frame.
pub fn request_tab(id: &str) { if let Ok(mut n) = TAB_REQ.lock() { *n = Some(id.to_string()); } }
/// Shell side: the pending tab switch, from `request_tab` or the Library's `take_nav_request`.
pub fn take_tab_request() -> Option<String> { TAB_REQ.lock().ok().and_then(|mut n| n.take()).or_else(library::take_nav_request) }

/// Cross-tab mailbox: `post("nodes", "graph", json)` from one tab, `take("nodes")` in the receiving tab's `ui()` (drain it every frame).
/// `kind` is a short verb the receiver understands, `payload` a string (usually JSON). Used by Paint ("graph" -> nodes, "texture" -> generate) and Dialogue.
pub mod mailbox {
    use std::sync::Mutex;
    static BOX: Mutex<Vec<(String, String, String)>> = Mutex::new(Vec::new());
    pub fn post(to_tab: &str, kind: &str, payload: String) { if let Ok(mut b) = BOX.lock() { b.push((to_tab.into(), kind.into(), payload)); } }
    /// Remove and return every `(kind, payload)` addressed to `tab`.
    pub fn take(tab: &str) -> Vec<(String, String)> {
        let Ok(mut b) = BOX.lock() else { return vec![] }; let mut out = vec![]; b.retain(|(t, k, p)| if t == tab { out.push((k.clone(), p.clone())); false } else { true }); out
    }
}

/// Lets `dyn Tab` be downcast: implemented for every `'static` type, used by the default `Tab::as_any_mut`.
pub trait AsAnyMut { fn as_any_mut_(&mut self) -> &mut dyn Any; }
impl<T: Any> AsAnyMut for T { fn as_any_mut_(&mut self) -> &mut dyn Any { self } }
/// Reach a tab by concrete type: `tabs::tab_mut::<paint::Paint>(&mut tabs)`.
#[cfg(test)] pub fn tab_mut<T: Tab + 'static>(tabs: &mut [Box<dyn Tab>]) -> Option<&mut T> { tabs.iter_mut().find_map(|t| t.as_any_mut().downcast_mut::<T>()) }

pub struct TabCtx<'a> { pub gpu: &'a Gpu, pub rs: &'a egui_wgpu::RenderState, pub shared: &'a mut Shared, pub dt: f32 }
impl TabCtx<'_> {
    /// Show a timed toast in the shell (see [`notify`]).
    #[cfg(test)] pub fn notify(&self, level: Level, msg: impl Into<String>) { notify(level, msg); }
}

/// Severity of a shell notification (toast colour + how long it stays).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level { Info, Success, Warn, Error }
impl Level {
    /// Best guess from a status sentence, for tabs that still build plain status strings.
    pub fn guess(msg: &str) -> Level {
        let m = msg.to_lowercase();
        if ["fail", "could not", "error", "cannot", "can't", "not a ", "invalid", "unsupported", "corrupt"].iter().any(|k| m.contains(k)) { Level::Error }
        else if ["already running", " first", "keep at least", "nothing to", "no audio", "not found", "is full", "skipped"].iter().any(|k| m.contains(k)) { Level::Warn }
        else if ["saved", "wrote", "exported", "imported", "zipped", "loaded", "added", "deleted"].iter().any(|k| m.contains(k)) { Level::Success }
        else { Level::Info }
    }
}
static NOTES: Mutex<Vec<(Level, String)>> = Mutex::new(Vec::new());
/// Queue a notification; the shell shows it as a toast (errors stay longer). Callable from any thread.
pub fn notify(level: Level, msg: impl Into<String>) { let m = msg.into(); if m.trim().is_empty() { return; } if let Ok(mut n) = NOTES.lock() { if n.len() < 64 { n.push((level, m)); } } }
/// Shell side: drain queued notifications.
pub fn take_notes() -> Vec<(Level, String)> { NOTES.lock().map(|mut n| std::mem::take(&mut *n)).unwrap_or_default() }
/// Turn a tab's one-shot status string into a toast (level guessed from the wording) and clear it.
pub fn flush_status(s: &mut String) { if !s.is_empty() { let m = std::mem::take(s); notify(Level::guess(&m), m); } }

static KEY_OWNERS: Mutex<Vec<egui::Id>> = Mutex::new(Vec::new());
/// Register a custom widget id that edits with the keyboard while focused (tracker grid, piano roll ...). The shell normally drops focus that a
/// click left on a non-text widget (so a focused button does not swallow Space / tab hotkeys); registered ids keep it.
/// Run a blocking native file dialog on its own thread and get the result through a channel. Dialogs opened on the UI thread block the event loop, and on Wayland
/// the compositor then offers to terminate the "unresponsive" app; the window repaints when the result arrives.
pub fn dialog_thread<T: Send + 'static>(ctx: &egui::Context, f: impl FnOnce() -> T + Send + 'static) -> std::sync::mpsc::Receiver<T> {
    let (tx, rx) = std::sync::mpsc::channel(); let ctx = ctx.clone(); std::thread::spawn(move || { let _ = tx.send(f()); ctx.request_repaint(); }); rx
}
pub fn keyboard_owner(id: egui::Id) { if let Ok(mut v) = KEY_OWNERS.lock() { if !v.contains(&id) { v.push(id); } } }
pub fn is_keyboard_owner(id: egui::Id) -> bool { KEY_OWNERS.lock().is_ok_and(|v| v.contains(&id)) }

pub trait Tab: AsAnyMut {
    fn id(&self) -> &'static str;
    fn title(&self) -> &'static str;
    /// Draw the whole workspace into `ui` (the area right of the rail). Use egui::Panel / CentralPanel inside it.
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx);
    /// Downcast hook (default works for every tab): `tab.as_any_mut().downcast_mut::<Paint>()`.
    #[cfg(test)] fn as_any_mut(&mut self) -> &mut dyn Any { self.as_any_mut_() }
    /// Opt into the shell's generic undo (Ctrl+Z / Ctrl+Shift+Z): it snapshots `save_entries` after each interaction and restores with
    /// `load_entries`. For tabs with small state and no undo of their own.
    fn shell_undo(&self) -> bool { false }
    /// Keyboard / mouse shortcuts shown in the Help overlay (F1), one per line: `Key - what it does`.
    fn help(&self) -> &'static str { "" }
    /// Like `open_path`, but only offered to the tab that is currently showing (lets a tab claim e.g. dropped images only while active). Defaults to `open_path`.
    fn open_path_active(&mut self, p: &Path, cx: &mut TabCtx) -> bool { self.open_path(p, cx) }
    /// A file was opened / dropped. Return true if this tab took it.
    fn open_path(&mut self, _p: &Path, _cx: &mut TabCtx) -> bool { false }
    /// Project IO: named binary entries stored (namespaced by tab id) inside the `.kiln` zip.
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> { vec![] }
    fn load_entries(&mut self, _entries: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {}
    /// The project was just written by an explicit save (never autosave).
    fn after_save(&mut self, _cx: &mut TabCtx) {}
    /// Forget the current project (New project, and before every project open so tabs the file has no entries for do not keep old data).
    /// Return true when the tab cleared itself. The default returns false, and the shell then REBUILDS the tab from its constructor, which is
    /// always correct but loses view state and GPU caches; implement this to do better. Called with the shared library already reset.
    fn reset(&mut self, _cx: &mut TabCtx) -> bool { false }
    /// Cheap project-content revision for the unsaved-changes / autosave check: any value that changes whenever `save_entries` would change
    /// (a counter, a hash of an existing snapshot ...). `None` (default) makes the shell call `save_entries` and hash the bytes instead.
    fn revision(&self) -> Option<u64> { None }
    /// Assets this tab can export, published to the Library (polled by the shell once a second; only re-published when the list changes).
    fn assets(&self) -> Vec<library::Provided> { vec![] }
    /// True once the tab has something to show (gates the headless screenshot).
    fn ready(&self) -> bool { true }
    /// Scripted editing session used by headless tests (`KILN_SCENARIO=1`).
    fn test_scenario(&mut self, _cx: &mut TabCtx) {}
}

/// Minimal tab used by the tab-registry tests.
#[cfg(test)] pub struct Placeholder { pub id: &'static str, pub title: &'static str }
#[cfg(test)] impl Tab for Placeholder {
    fn id(&self) -> &'static str { self.id }
    fn title(&self) -> &'static str { self.title }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) { ui.centered_and_justified(|ui| { ui.label(format!("{} — not ported to the native app yet", self.title)); }); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn shared_events_track_direct_mutation() {
        let mut sh = Shared::default(); let mut cur = sh.cursor(); sh.sync_events(); sh.poll(&mut cur);
        let id = sh.add_texture("a", 1, 1, vec![0; 4]); sh.sync_events(); assert!(sh.poll(&mut cur).contains(&SharedEvent::Added(id)));
        sh.rename_texture(id, "b"); sh.update_texture(id, 1, 1, vec![1; 4]); sh.sync_events(); let ev = sh.poll(&mut cur); assert!(ev.contains(&SharedEvent::Renamed(id)) && ev.contains(&SharedEvent::Updated(id)));
        sh.textures.retain(|t| t.id != id); sh.sync_events(); assert!(sh.poll(&mut cur).contains(&SharedEvent::Removed(id))); assert!(sh.poll(&mut cur).is_empty());
    }
    #[test] fn downcast_and_requests() {
        let mut tabs: Vec<Box<dyn Tab>> = vec![Box::new(Placeholder { id: "x", title: "X" })]; assert!(tab_mut::<Placeholder>(&mut tabs).is_some()); assert!(tab_mut::<paint::Paint>(&mut tabs).is_none());
        request_tab("zzz"); assert_eq!(take_tab_request().as_deref(), Some("zzz")); mailbox::post("t", "k", "p".into()); assert_eq!(mailbox::take("t"), vec![("k".to_string(), "p".to_string())]); assert!(mailbox::take("t").is_empty());
    }
}
