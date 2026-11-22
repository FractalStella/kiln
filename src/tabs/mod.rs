//! Workspace tabs. Every tab implements `Tab`; the shell owns the window, the rail, undo-free project IO and the shared texture library.
use crate::gpu::Gpu;
use eframe::{egui, egui_wgpu};
use std::{any::Any, collections::HashMap, path::Path, sync::{Arc, Mutex}};

// Office and desk keep their shared helpers (Markdown, CSV, dates) here; their workspaces, Pixel, Cut and Fonts are separate module
// files when the engine is built with the `plugins` feature (see `plugins.rs`). Fonts is loaded by path so that its sub-files resolve
// the same way here and in its module crate.
pub mod office; pub mod desk; pub mod particles; pub mod brushes; pub mod refboard; pub mod tiles; pub mod rooms; pub mod pose; pub mod foley; pub mod playtest; pub mod jams; pub mod uidesign; pub mod scenes;
#[cfg(not(feature = "plugins"))] pub mod pixel;
#[cfg(not(feature = "plugins"))] pub mod cut;
#[cfg(not(feature = "plugins"))] #[path = "font.rs"] pub mod font;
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
static PROJECT: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);
/// The file the current project was opened from / saved to (set by the shell), for tabs that remember things per file.
pub fn project_path() -> Option<std::path::PathBuf> { PROJECT.lock().ok().and_then(|p| p.clone()) }
pub fn set_project_path(p: Option<std::path::PathBuf>) { if let Ok(mut x) = PROJECT.lock() { *x = p; } }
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
    let (tx, rx) = std::sync::mpsc::channel(); let ctx = ctx.clone();
    // tests never open native dialogs
    #[cfg(test)] { let _ = (&ctx, f, tx); return rx; }
    #[allow(unreachable_code)]
    { std::thread::spawn(move || { let _ = tx.send(f()); ctx.request_repaint(); }); rx }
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
    /// Things this workspace can do, for Ctrl+K: (label, id).
    fn commands(&self) -> Vec<(String, String)> { vec![] }
    fn run_command(&mut self, _id: &str) {}
    /// Assets this tab can export, published to the Library (polled by the shell once a second; only re-published when the list changes).
    fn assets(&self) -> Vec<library::Provided> { vec![] }
    /// True once the tab has something to show (gates the headless screenshot).
    fn ready(&self) -> bool { true }
    /// Scripted editing session used by headless tests (`KILN_SCENARIO=1`).
    fn test_scenario(&mut self, _cx: &mut TabCtx) {}
    /// True only for the stand-in the shell keeps until a module is first opened.
    fn placeholder(&self) -> bool { false }
}

/// Minimal tab used by the tab-registry tests.
#[cfg(test)] pub struct Placeholder { pub id: &'static str, pub title: &'static str }
#[cfg(test)] impl Tab for Placeholder {
    fn id(&self) -> &'static str { self.id }
    fn title(&self) -> &'static str { self.title }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) { ui.centered_and_justified(|ui| { ui.label(format!("{} - not ported to the native app yet", self.title)); }); }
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

#[cfg(test)]
mod panel_check {
    /// `cargo test --release panel_overflow -- --ignored --nocapture`: draws every workspace with no window, empty and with its scripted sample content,
    /// and reports each side panel whose contents are too wide (they get clipped).
    #[test] #[ignore] fn panel_overflow() {
        use eframe::{egui, egui_wgpu, wgpu};
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = crate::screenfx::tests::pollster_block(instance.request_adapter(&Default::default())).expect("adapter");
        let (device, queue) = crate::screenfx::tests::pollster_block(adapter.request_device(&wgpu::DeviceDescriptor { required_features: adapter.features() & wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES, required_limits: adapter.limits(), ..Default::default() })).expect("device");
        let gpu = crate::gpu::Gpu { device: device.clone(), queue: queue.clone() };
        let format = wgpu::TextureFormat::Bgra8Unorm;
        let rs = egui_wgpu::RenderState { instance: instance.clone(), adapter: adapter.clone(), available_adapters: vec![adapter].into(), device: device.clone(), queue, target_format: format, renderer: std::sync::Arc::new(egui::mutex::RwLock::new(egui_wgpu::Renderer::new(&device, format, Default::default()))) };
        for (engine, (sw, sh)) in [(0u8, (1600.0f32, 900.0f32)), (1, (1600.0, 900.0)), (0, (1280.0, 720.0))] { crate::unity::set_engine(engine);
            for i in 0..crate::shell::n_tabs() { let mut tab = crate::shell::make_tab(i, &gpu, &rs); let mut shared = super::Shared::default(); let title = tab.title();
                for stage in ["empty", "sample"] { if stage == "sample" && (engine != 0 || sw < 1600.0) { continue; }   // the scripted samples only run once per process
                    if stage == "sample" { let mut cx = super::TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 }; if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.test_scenario(&mut cx))).is_err() { println!("{title}: sample content panicked, skipped"); continue; } }
                    let ctx = egui::Context::default(); crate::theme::PANEL_OVERFLOW.lock().unwrap_or_else(|e| e.into_inner()).clear();
                    for f in 0..6 { let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(sw, sh))), time: Some(f as f64 * 0.016), ..Default::default() };
                        let out = ctx.run_ui(input, |ui| { let mut cx = super::TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 }; tab.ui(ui, &mut cx); }); if f == 5 { for c in &out.shapes { if let egui::Shape::Text(t) = &c.shape { let over = t.visual_bounding_rect().max.x - c.clip_rect.max.x; if over > 1.0 { println!("CUT {sw} {title} [{stage}] x{:.0} y{:.0} {over:.0}px: {:?}", c.clip_rect.min.x, t.pos.y, t.galley.text().chars().take(40).collect::<String>()); } } } } }
                    let mut seen: Vec<(i32, i32)> = crate::theme::PANEL_OVERFLOW.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|(x, o)| (*x as i32, *o as i32)).collect(); seen.sort(); seen.dedup();
                    for (x, o) in seen { println!("OVERFLOW {sw} engine {engine} {title} [{stage}] {} panel: {o}px too wide", if (x as f32) < sw / 2.0 { "left" } else { "right" }); }
                } }
        }
        println!("panel check done");
    }
}

#[cfg(test)]
mod godot_export_check {
    /// `KILN_GODOT_DUMP=dir cargo test --release dump_godot_exports -- --ignored`, then `tests/godot_export/run.sh dir`: real exports with every feature, loaded by a real Godot.
    #[test] #[ignore] fn dump_godot_exports() {
        use crate::tabs::build::{emesh::make_box, glb, model::*}; use glam::Vec3; use crate::tabs::shaders::{generate_godot_shader, publish_shaders, ShaderDef}; use crate::texgen::anim;
        let Ok(dir) = crate::dev_env("KILN_GODOT_DUMP") else { return }; let root = std::path::PathBuf::from(dir); crate::unity::set_engine(0);
        let put = |rel: &str, b: &[u8]| { let p = root.join(rel); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, b).unwrap(); };
        let mut shared = super::Shared::default(); let px: Vec<u8> = [200u8, 120, 60, 255].repeat(16);
        let (t_plain, t_anim, t_book) = (shared.add_texture("Bricks", 4, 4, px.clone()), shared.add_texture("Water Flow", 4, 4, px.clone()), shared.add_texture("Book", 4, 4, px.clone()));
        anim::store_set(t_anim, anim::build_quick(&anim::QuickOpts { kind: "scroll".into(), ..Default::default() })); let mut q = anim::QuickOpts { kind: "flipbook".into(), ..Default::default() }; q.cols = 2; q.rows = 2; anim::store_set(t_book, anim::build_quick(&q));
        let defs: Vec<ShaderDef> = crate::tabs::shaders::PRESETS.iter().map(|(k, _)| { let mut d = ShaderDef::new(k, k); d.id = format!("id_{k}"); d }).collect(); publish_shaders(&defs);
        let mut s = BuildScene::default(); s.name = "lobby".into();
        let (mp, ma, mb, ms) = (s.new_material("Bricks", Some(t_plain)), s.new_material("Water", Some(t_anim)), s.new_material("Book", Some(t_book)), s.new_material("Lava", Some(t_plain))); s.mat_mut(ms).unwrap().shader_id = Some("id_lava".into());
        let add = |s: &mut BuildScene, name: &str, m: MatId, c: Collision| { let mut me = make_box(1.0, 1.0, 1.0); for f in me.faces.iter_mut() { f.m = Some(m); } let id = s.add_mesh_object(name, me); s.obj_mut(id).unwrap().collision = c; id };
        add(&mut s, "Wall", mp, Collision::Trimesh); add(&mut s, "Anim Cube", ma, Collision::None); add(&mut s, "Book Cube", mb, Collision::Convex); add(&mut s, "Hidden Block", mp, Collision::ColOnly); add(&mut s, "Hidden Hull", mp, Collision::ConvColOnly);
        let par = add(&mut s, "Parent", mp, Collision::None); let kid = add(&mut s, "Kid", ms, Collision::None); s.obj_mut(kid).unwrap().parent = Some(par);
        let mix = add(&mut s, "Mixed", mp, Collision::None); { let o = s.obj_mut(mix).unwrap(); let m = o.mesh_mut(); m.faces[0].m = Some(ma); m.faces[1].m = Some(ms); }
        for (n, e, b) in [("Fog Box", false, false), ("Fog Ball", true, false), ("Fog Wall", false, true)] { let id = add(&mut s, n, mp, Collision::None); s.obj_mut(id).unwrap().fog = Some(FogVol { ellipsoid: e, blocks: b, emission: [0.1, 0.0, 0.0], height_falloff: 0.5, ..Default::default() }); }
        { let id = add(&mut s, "Fog Cone", mp, Collision::None); s.obj_mut(id).unwrap().fog = Some(FogVol { shape: 3, ..Default::default() }); let id = add(&mut s, "Fog Cylinder", mp, Collision::None); s.obj_mut(id).unwrap().fog = Some(FogVol { shape: 2, ..Default::default() }); }
        { let f = &mut s.env.fog; f.on = true; f.strength = 0.8; f.curve = 2.0; f.light_energy = 1.5; f.sun_scatter = 0.3; f.aerial = 0.2; f.sky_affect = 0.7; f.height = 1.0; f.height_density = 0.1; let v = &mut s.env.vol; v.on = true; v.density = 0.07; v.anisotropy = 0.4; v.length = 80.0; v.emission = [0.1, 0.1, 0.0]; v.temporal = false; }
        let cut = add(&mut s, "Uncut Hole", mp, Collision::None); s.obj_mut(cut).unwrap().cutter = true;
        let snd = crate::sfx::bank().add_pcm("door", &crate::sfx::Pcm { data: vec![0.1; 44100], rate: 44100.0 }); let wall = s.objects[0].id; let mut a = crate::tabs::animate::clip::Anim::new(1, "Open"); let mut tr = crate::tabs::animate::clip::Track::default(); tr.pos = vec![crate::tabs::animate::clip::Key { t: 0.0, v: [0.0; 3], e: Default::default() }, crate::tabs::animate::clip::Key { t: 2.0, v: [1.0, 0.0, 0.0], e: Default::default() }]; a.tracks.insert(wall, tr); a.sfx.push(crate::sfx::SfxEvent { id: 1, t: 0.5, sound: snd, vol: 1.0, pitch: 0.0, rand: 0.0 }); s.anims.push(a);
        // every setting moved off its default: the check loads them back in Godot, so a wrong name or value type shows up
        use crate::unity::{godot_table::GODOT, key, T}; let mut seen_names = serde_json::Map::new();
        let bump = |p: &crate::unity::P| -> Option<[f32; 4]> { let mut v = p.def; match p.ty { T::Float => v[0] += if v[0] >= 0.5 { -0.125 } else { 0.125 }, T::Int => v[0] += 1.0, T::Bool => v[0] = if v[0] > 0.5 { 0.0 } else { 1.0 }, T::Enum => { let o = p.labels.iter().find(|l| l.1 as f32 != p.def[0])?; v[0] = o.1 as f32; } T::Color => v[0] = if v[0] > 0.5 { v[0] - 0.25 } else { v[0] + 0.25 }, T::Vec3 => v[0] += 0.125 } Some(v) };
        let fill = |classes: &[&str], o: &mut crate::unity::Opts, seen: &mut serde_json::Map<String, serde_json::Value>, tag: &str| { let mut l = vec![]; for p in GODOT.iter().filter(|p| classes.contains(&p.class)) { if let Some(v) = bump(p) { o.insert(key(p), v); l.push(serde_json::json!(p.name)); } } seen.insert(tag.to_string(), serde_json::json!(l)); };
        let mut ex = crate::unity::Opts::new(); fill(&["Environment"], &mut ex, &mut seen_names, "env"); fill(&["ProceduralSkyMaterial"], &mut ex, &mut seen_names, "sky"); fill(&["CameraAttributesPractical"], &mut ex, &mut seen_names, "cam_attr"); fill(&["Light3D", "DirectionalLight3D"], &mut ex, &mut seen_names, "sun");
        let mut lobby_all = s.clone(); lobby_all.name = "allset".into(); lobby_all.env.extra = ex;
        { let mut pl = crate::unity::Opts::new(); fill(&["BaseMaterial3D"], &mut pl, &mut seen_names, "mat"); pl.insert("BaseMaterial3D.stencil_mode".into(), [3.0, 0.0, 0.0, 0.0]); pl.remove("BaseMaterial3D.proximity_fade_enabled"); pl.remove("BaseMaterial3D.emission_intensity"); pl.remove("BaseMaterial3D.proximity_fade_distance"); lobby_all.mat_mut(mp).unwrap().engine = pl; let mut go = crate::unity::Opts::new(); fill(&["GeometryInstance3D"], &mut go, &mut seen_names, "mesh"); lobby_all.objects[0].engine = go; }
        { let mut sel = crate::tabs::build::sel::Sel::default(); let pl = crate::tabs::build::ops::Place { x: 0.0, y: 2.0, z: 0.0, rot_y: 0.0, snap: false }; let l = crate::tabs::build::ops::add_entity(&mut lobby_all, &mut sel, "omni", &pl); let mut lo = crate::unity::Opts::new(); fill(&["Light3D", "OmniLight3D"], &mut lo, &mut seen_names, "omni"); lobby_all.obj_mut(l).unwrap().engine = lo; lobby_all.obj_mut(l).unwrap().name = "TheLamp".into();
          let c = crate::tabs::build::ops::add_camera(&mut lobby_all, &mut sel, Vec3::new(1.0, 1.0, 1.0), Vec3::ZERO); let mut co = crate::unity::Opts::new(); fill(&["Camera3D"], &mut co, &mut seen_names, "camera"); lobby_all.obj_mut(c).unwrap().engine = co; lobby_all.obj_mut(c).unwrap().name = "TheCam".into(); lobby_all.reindex(); }
        { let id = lobby_all.objects.iter().find(|o| o.name == "Fog Box").unwrap().id; lobby_all.obj_mut(id).unwrap().fog.as_mut().unwrap().noise = 0.05; }
        for (n, f) in glb::godot_bundle(&lobby_all, &shared, "res://levels/allset").unwrap() { put(&format!("levels/allset/{n}"), &f); }
        let mut phys = crate::unity::Opts::new(); fill(&["PhysicalSkyMaterial"], &mut phys, &mut seen_names, "phys"); put("levels/phys_env.tres", glb::env_tres(&Env { sky_physical: true, extra: phys, ..Env::default() }).as_bytes());
        { use crate::unity::{link_key, LINKS, LK}; let (tx, mut names) = (t_plain.to_string(), serde_json::Map::new()); put("levels/comp.tres", b"[gd_resource type=\"Compositor\" format=3]\n\n[resource]\n"); put("levels/next.tres", b"[gd_resource type=\"StandardMaterial3D\" format=3]\n\n[resource]\n"); put("levels/env_only.tres", b"[gd_resource type=\"Environment\" format=3]\n\n[resource]\n"); put("levels/attr.tres", b"[gd_resource type=\"CameraAttributesPractical\" format=3]\n\n[resource]\n");
          let val = |l: &crate::unity::L| -> String { match l.kind { LK::Tex => tx.clone(), LK::Path("Compositor") => "res://levels/comp.tres".into(), LK::Path("Material") => "res://levels/next.tres".into(), LK::Path("Environment") => "res://levels/env_only.tres".into(), LK::Path("CameraAttributes") => "res://levels/attr.tres".into(), LK::Path(_) => String::new(), LK::Literal(v) => v.replace("0, 0, 0, 1, 1, 1", "1, 2, 3, 4, 5, 6").replace("Vector2(0, 0)", "Vector2(0.5, 0.25)") } };
          let mut fl = |classes: &[&str], tag: &str, o: &mut crate::unity::Links| { let mut l = vec![]; for x in LINKS.iter().filter(|x| x.godot && classes.contains(&x.class)) { let v = val(x); if !v.is_empty() { o.insert(link_key(x), v); l.push(serde_json::json!(x.name)); } } names.insert(tag.to_string(), serde_json::json!(l)); };
          let mut e = crate::unity::Links::new(); fl(&["Environment"], "env", &mut e); fl(&["ProceduralSkyMaterial"], "sky", &mut e); fl(&["Light3D"], "sun", &mut e); fl(&["WorldEnvironment"], "we", &mut e); lobby_all.env.links = e;
          let mut pm = crate::unity::Links::new(); fl(&["BaseMaterial3D"], "mat", &mut pm); lobby_all.mat_mut(mp).unwrap().links = pm; let mut g = crate::unity::Links::new(); fl(&["GeometryInstance3D"], "mesh", &mut g); lobby_all.objects[0].links = g;
          for (tag, nm, cl) in [("omni", "TheLamp", "Light3D"), ("camera", "TheCam", "Camera3D")] { let mut o = crate::unity::Links::new(); fl(&[cl], tag, &mut o); lobby_all.objects.iter_mut().find(|x| x.name == nm).unwrap().links = o; }
          for (n, f) in glb::godot_bundle(&lobby_all, &shared, "res://levels/allset").unwrap() { put(&format!("levels/allset/{n}"), &f); }
          for (kind, c) in [("phys", "PhysicalSkyMaterial"), ("pano", "PanoramaSkyMaterial")] { let mut lk = crate::unity::Links::new(); fl(&[c], &format!("sky_{kind}"), &mut lk); let mut en = Env { sky_physical: kind == "phys", sky_panorama: kind == "pano", links: lk, ..Env::default() }; if kind == "pano" { en.extra.insert("PanoramaSkyMaterial.energy_multiplier".into(), [2.0, 0.0, 0.0, 0.0]); } let mut fx = vec![]; let t = glb::env_tres_files(&en, &shared, "res://levels/skies", &mut fx); for (n, f) in fx { put(&format!("levels/skies/{n}"), &f); } put(&format!("levels/skies/{kind}.tres"), t.as_bytes()); }
          put("links.json", serde_json::to_string(&names).unwrap().as_bytes()); }
        put("expected.json", serde_json::to_string(&seen_names).unwrap().as_bytes());
        for (n, f) in glb::godot_bundle(&s, &shared, "res://levels/lobby").unwrap() { put(&format!("levels/lobby/{n}"), &f); }
        { // 3D regressions (check_3d_extras in check.gd): duplicate material names, vertex colours, emission strength, animated-texture cutout,
          // material overrides on skinned meshes / bone children / children of collision-only meshes, shape keys through a Mirror modifier
          use crate::tabs::build::modifiers::{Modifier, ModKind}; use crate::tabs::animate::clip::{set_key, Anim};
          let mut r = BuildScene::default(); r.name = "extras".into(); let eng = |m: &mut Material| { m.engine.insert("BaseMaterial3D.rim_enabled".into(), [1.0, 0.0, 0.0, 0.0]); };
          let d1 = r.new_material("Dup", None); { let m = r.mat_mut(d1).unwrap(); m.color = [0.0, 0.0, 1.0]; m.alpha = AlphaMode::Blend; eng(m); } let d2 = r.new_material("Dup", None); { let m = r.mat_mut(d2).unwrap(); m.color = [1.0, 0.0, 0.0]; eng(m); }
          let pl = r.new_material("Plain", None); let gl = r.new_material("Glow", None); { let m = r.mat_mut(gl).unwrap(); m.emissive = [1.0, 0.5, 0.0]; m.emissive_strength = 4.0; }
          let ex = r.new_material("Eng", None); eng(r.mat_mut(ex).unwrap()); let al = r.new_material("AnimCut", Some(t_anim)); { let m = r.mat_mut(al).unwrap(); m.alpha = AlphaMode::Cutout; m.double_sided = true; }
          let add = |r: &mut BuildScene, n: &str, m: MatId, c: Collision| { let mut me = make_box(1.0, 1.0, 1.0); for f in me.faces.iter_mut() { f.m = Some(m); } let id = r.add_mesh_object(n, me); r.obj_mut(id).unwrap().collision = c; id };
          add(&mut r, "Blue", d1, Collision::None); add(&mut r, "Red", d2, Collision::None); add(&mut r, "Glow", gl, Collision::None); add(&mut r, "AnimCut", al, Collision::None);
          let pc = add(&mut r, "Painted", pl, Collision::None); for f in r.obj_mut(pc).unwrap().mesh_mut().faces.iter_mut() { f.c = Some(vec![[1.0, 0.0, 0.0]; f.v.len()]); }
          let rb = r.add_object("RootBone", ObjKind::Bone); let arm = r.add_object("Arm", ObjKind::Bone); r.obj_mut(arm).unwrap().parent = Some(rb); r.obj_mut(arm).unwrap().pos = [0.0, 1.0, 0.0];
          let body = add(&mut r, "Body", ex, Collision::None); { let o = r.obj_mut(body).unwrap(); let n = o.mesh.verts.len(); o.skin = Some(Skin { joints: vec![rb, arm], ibm: vec![glam::Mat4::IDENTITY.to_cols_array(); 2], j: vec![[0, 1, 0, 0]; n], w: vec![[0.5, 0.5, 0.0, 0.0]; n] }); }
          for n in ["Sword", "Shield"] { let k = add(&mut r, n, ex, Collision::None); r.obj_mut(k).unwrap().parent = Some(arm); }
          let wall = add(&mut r, "WallCol", pl, Collision::ColOnly); let lamp = add(&mut r, "Lamp", ex, Collision::None); r.obj_mut(lamp).unwrap().parent = Some(wall);
          let door = add(&mut r, "Door", pl, Collision::Trimesh); let knob = add(&mut r, "Knob", ex, Collision::None); r.obj_mut(knob).unwrap().parent = Some(door);
          let mi = add(&mut r, "Mirrored", pl, Collision::None); { let o = r.obj_mut(mi).unwrap(); let v: Vec<[f32; 3]> = o.mesh.verts.iter().map(|p| [p[0], p[1] * 2.0, p[2]]).collect(); o.morphs.push(Morph { name: "Blink Left".into(), weight: 0.0, verts: v }); o.mods.push(Modifier::new(ModKind::new("mirror").unwrap())); }
          let mut an = Anim::new(7, "Move"); for id in [lamp, knob, door, arm] { let tr = an.tracks.entry(id).or_default(); set_key(&mut tr.pos, 0.0, [0.0; 3], None); set_key(&mut tr.pos, 1.0, [0.0, 1.0, 0.0], None); }
          { let mut k = vec![]; set_key(&mut k, 0.0, [0.0; 3], None); set_key(&mut k, 1.0, [1.0, 0.0, 0.0], None); an.tracks.entry(mi).or_default().morph.insert("Blink Left".into(), k); } r.anims.push(an);
          for (n, f) in glb::godot_bundle(&r, &shared, "res://levels/extras").unwrap() { put(&format!("levels/extras/{n}"), &f); } }
        let mut off = s.clone(); off.export_env = false; off.name = "noenv".into(); for (n, f) in glb::godot_bundle(&off, &shared, "res://levels/noenv").unwrap() { put(&format!("levels/noenv/{n}"), &f); }
        for d in &defs { put(&format!("shaders/preset_{}.gdshader", d.name), generate_godot_shader(d).as_bytes()); }
        let mut all = ShaderDef::new("everything", "psx_lit"); for e in ["wave", "wind", "triplanar", "psx_snap", "affine", "uv_anim", "quantize", "emission", "rim", "toon"] { all.params.entry(e.to_string()).or_default().insert("on".to_string(), serde_json::json!(true)); } put("shaders/preset_everything.gdshader", generate_godot_shader(&all).as_bytes());
        for (k, _, _) in anim::EFFECTS { if let Some(t) = anim::build_quick(&anim::QuickOpts { kind: k.to_string(), ..Default::default() }).and_then(|g| g.godot_shader("check")) { put(&format!("shaders/anim_{k}.gdshader"), t.as_bytes()); } }
        use crate::screenfx::{lang, lib::TEMPLATES, stack::{FxItem, FxStack}};
        for t in TEMPLATES { let it = FxItem::new(1, t.id); put(&format!("fx/{}.gdshader", t.id), lang::godot_shader(t, &it, "check").as_bytes()); put(&format!("fx/pass_{}.gdshader", t.id), lang::godot_pass(t, &it, "check").as_bytes()); }
        put("fx/group_normal.gdshader", lang::godot_group_pass(0.6, 0, false, None, "check").as_bytes()); put("fx/group_masked.gdshader", lang::godot_group_pass(1.0, 3, true, Some(1), "check").as_bytes());
        let mut st = FxStack::new("Stack"); for (i, t) in TEMPLATES.iter().take(3).enumerate() { st.items.push(FxItem::new(i as u32 + 1, t.id)); } for (n, f) in crate::screenfx::godot_files(&st, "fxstack") { put(&format!("fxstack/{n}"), &f); }
        let lobby = glb::godot_bundle(&s, &shared, "res://rig").unwrap().into_iter().find(|f| f.0.ends_with(".glb")).unwrap().1; put("rig/m.glb", &lobby); put("rig/kiln_fx.gd", crate::export::KILN_FX_SCRIPT.as_bytes()); for (n, f) in glb::godot_bundle(&s, &shared, "res://rig").unwrap() { if n.contains("_sfx/") { put(&format!("rig/{n}"), &f); } } put("rig/m.tscn", crate::export::godot_scene("m.glb", "res://rig", true).as_bytes());
        put("sheet/walk.png", &crate::tabs::library::export::png_bytes(4, 4, &px)); put("sheet/walk.tres", crate::export::sprite_frames_tres("walk", 2, 2, 2, 2, 12.0, true).as_bytes());
        put("sheet/walk_film.tres", crate::export::sprite_frames_tres("walk", 2, 2, 2, 2, 23.976, false).as_bytes());
        // Rig 2D: blend / tint / colour effects / masks / clipping / cutout / visibility / camera zoom / clip names (check.gd `check_rig2d`); the import script is hooked up from the start
        if let Some(g) = crate::gpu::blend_test::test_gpu() { let doc = crate::export::deform_godot::rig_fixture(&g); let (_, b, note) = crate::export::glb(&g, &doc, 100.0, true).unwrap(); eprintln!("rig2d: {note}");
            put("rig2d/r.glb", &b); put("rig2d/kiln_rig_import.gd", crate::export::RIG_IMPORT_SCRIPT.as_bytes()); put("rig2d/r.glb.import", crate::export::rig_import_file(None, "res://rig2d/kiln_rig_import.gd").unwrap().as_bytes()); }
        let md = s.mat(mp).unwrap().clone(); put("library/textures/b.png", &crate::tabs::library::export::png_bytes(4, 4, &px)); put("library/shaders/b.gdshader", anim::build_quick(&anim::QuickOpts { kind: "scroll".into(), ..Default::default() }).unwrap().godot_shader("b").unwrap().as_bytes());
        put("library/materials/plain.tres", crate::tabs::library::export::material_tres(&md, "res://library", Some("textures/b.png"), None).as_bytes()); put("library/materials/anim.tres", crate::tabs::library::export::material_tres(&md, "res://library", Some("textures/b.png"), Some(("shaders/b.gdshader", 2, 2))).as_bytes());
        let mut d = crate::tabs::dialogue::model::Dialogue::default(); let mut nid = 0; crate::tabs::dialogue::model::make_sample(&mut d, &mut |_, _| { nid += 1; nid }); for (n, f) in crate::tabs::dialogue::addon::build_files(&d, "story", &|_| None) { put(&n, &f); }
        // dialogue whose Set node adds a number to a text variable: the runner must warn and skip, not stop with a script error
        { use crate::tabs::dialogue::model::*; let mut g = Graph { id: "g1".into(), name: "Mix".into(), start: "s".into(), nodes: vec![] };
          let mut st = Node::new(Ty::Start, 0.0, 0.0); st.id = "s".into(); st.next = "a".into(); let mut a = Node::new(Ty::Set, 0.0, 0.0); a.id = "a".into(); a.variable = "who".into(); a.op = "+=".into(); a.value = "gold".into(); a.next = "l".into();
          let mut l = Node::new(Ty::Line, 0.0, 0.0); l.id = "l".into(); l.text = "Hi {who}".into(); g.nodes = vec![st, a, l];
          let mix = Dialogue { graphs: vec![g], variables: vec![Var { name: "gold".into(), ty: "int".into(), default: "3".into() }, Var { name: "who".into(), ty: "string".into(), default: "Bob".into() }], ..Default::default() };
          for (n, f) in crate::tabs::dialogue::addon::build_files(&mix, "mix", &|_| None) { if n.starts_with("dialogue/") { put(&n, &f); } } }
        // expressions Kiln accepts must run in Godot's Expression, and the ones Kiln flags must fail there too
        { use crate::tabs::dialogue::expr::{check_typed, Vars, V}; let vars = Vars(vec![("gold".into(), V::Int(10)), ("flag".into(), V::Bool(true)), ("name".into(), V::Str("Bob".into())), ("x".into(), V::Float(1.5))]);
          let cases: Vec<serde_json::Value> = ["'x' + gold", "name + 1", "flag == 1", "flag > 0", "1 + flag", "name == 1", "-flag", "gold % 2.0", "len(name)", "abs(flag)", "true or name + 1",
              "flag == true", "true < false", "gold == 10.0", "name + '!'", "str(x) + name", "int(flag) + 1", "not name", "gold >= 5 and not flag", "max(gold, 20)", "clamp(gold, 0, 5)", "7 / 2", "7 % 4"]
            .iter().map(|e| serde_json::json!({"expr": e, "ok": check_typed(e, &vars).is_empty()})).collect();
          put("dialogue/expr_cases.json", serde_json::json!({"vars": {"gold": 10, "flag": true, "name": "Bob", "x": 1.5}, "cases": cases}).to_string().as_bytes()); }
        // particles with two emitters (one additive), a tile map (a second tileset of another tile size, two layers named alike, one half transparent), a looping WAV
        let fx = crate::tabs::particles::sample_effect(); put("kfire.tscn", crate::tabs::particles::godot_scene(&fx, "kfire").as_bytes()); for i in 0..2 { put(&format!("kfire_{i}.png"), &crate::tabs::library::export::png_bytes(4, 4, &px)); }
        for (n, f) in crate::tabs::tiles::godot_sample_files("kmap") { put(&n, &f); }
        put("audio/loop.wav", &crate::tabs::music::export::encode_wav(&[vec![0.25; 200], vec![-0.25; 200]], 44100, Some((10, 149)), 16));
    }
}
/// Workspace id as shown to people ("rig2d" -> "Rig 2D").
pub fn origin_label(id: &str) -> String { match id { "build" | "model" => "Model", "level" => "Level", "world" => "World", "animate" => "Animate", "rig2d" => "Rig 2D", "paint" => "Paint", "generate" => "Generate", "patterns" => "Patterns", "shaders" => "Shaders", "nodes" => "Anim nodes", "dialogue" => "Dialogue", "studio" => "Studio", "music" => "Tracker", "daw" => "DAW", "scribe" => "Scribe", "present" => "Present", "database" => "Database", "particles" => "Particles", "brushes" => "Brushes", "ref" => "Ref", "tiles" => "Tiles", "rooms" => "Rooms", "foley" => "Foley", "playtest" => "Playtest", "jams" => "Jams", "uidesign" => "UI", "scenes" => "Scenes", "board" => "Board", "notes" => "Notes", "mind" => "Mind", "pixel" => "Pixel", "cut" => "Cut", "library" => "Library", "sound fx" => "Sound FX", o => o }.to_string() }
