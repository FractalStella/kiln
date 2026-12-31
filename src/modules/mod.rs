use crate::gpu::Gpu;
use eframe::{egui, egui_wgpu};
use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, Mutex},
};

pub mod assets;
pub mod audio;
pub mod board;
pub mod brushes;
pub mod code;
pub mod cut;
pub mod database;
pub mod fonts;
#[cfg(feature = "m-engine")]
pub mod forge;
pub mod git;
pub mod jams;
pub mod key_lists;
pub mod level;
pub mod mind;
pub mod model;
pub mod notes;
pub mod paint;
pub mod particles;
pub mod playtest;
pub mod present;
pub mod refboard;
pub mod rig;
pub mod scenes;
pub mod scribe;
pub mod scripting;
pub mod settings;
pub mod story;
pub mod team;
pub mod texture;
pub mod tiles;
pub mod vector;

pub fn pen_force(held: Option<f32>, phase: egui::TouchPhase, force: Option<f32>) -> Option<f32> {
    match phase {
        egui::TouchPhase::Start => force,
        egui::TouchPhase::Move => force.or(held),
        egui::TouchPhase::End | egui::TouchPhase::Cancel => held,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/modules/pen_tests.rs"]
mod pen_tests;

#[derive(Clone)]
pub struct SharedTex {
    pub id: u32,
    pub name: String,
    pub w: u32,
    pub h: u32,
    pub rgba: Arc<Vec<u8>>,
    pub rev: u32,
    /// Print resolution and colour space, written into exported PNGs.
    pub tags: PictureTags,
}

/// What a picture's pixels mean beyond their colours: its print resolution and whether it holds colours or data.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PictureTags {
    /// Pixels per inch.
    pub dpi: u32,
    /// Linear data (normal maps, masks, roughness) instead of sRGB colours.
    pub linear: bool,
}
impl PictureTags {
    /// The resolution screens assume when a picture says nothing.
    pub const SCREEN_DPI: u32 = 72;
}
impl Default for PictureTags {
    fn default() -> Self {
        Self { dpi: Self::SCREEN_DPI, linear: false }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SharedEvent {
    Added(u32),
    Removed(u32),
    Renamed(u32),
    Updated(u32),
    Reset,
}

/// A file in the shared library that is not a picture: a sound, a mesh, a shader...
#[derive(Clone)]
pub struct SharedFile {
    pub id: u32,
    pub name: String,
    pub ext: String,
    pub bytes: Arc<Vec<u8>>,
    /// Goes up each time the bytes are replaced, so views notice the change.
    pub rev: u32,
}

#[derive(Default)]
pub struct Shared {
    pub textures: Vec<SharedTex>,
    pub next_id: u32,
    /// The newest texture there was when a tab of `USES_TEXTURES` was last shown.
    pub(crate) seen_to: u32,
    /// Numbers of deleted textures that a module still keeps something of (Paint's trash).
    pub(crate) put_by: std::collections::BTreeSet<u32>,
    /// The textures of the file opened last, for a tab that keeps to its own file's (`Tab::own_textures`).
    pub(crate) opened: Vec<u32>,
    pub files: Vec<SharedFile>,
    /// Next free id in `files`; ids start at 1.
    pub next_file: u32,
    /// This library's changes, for the modules that read it. Each `Shared` has its own: a process-wide log let a
    /// temporary one (a re-export, a test beside another) reset what modules keep for this one.
    pub(crate) events: Mutex<EvLog>,
    pub(crate) autosave: Autosave,
}

/// Entries of a tab that take long to make, made on another thread. Their names are as in `Tab::save_entries`.
pub type LaterEntries = Box<dyn FnOnce() -> Vec<(String, Vec<u8>)> + Send + Sync>;

/// What the shell and the tabs agree on, so that an autosave never holds up the window.
#[derive(Default)]
pub(crate) struct Autosave {
    /// An autosave or a save comes next: a tab with big things to copy for it copies a part in each frame until then.
    pub soon: bool,
    /// Set in a frame by a tab that has more to copy: the autosave waits for another frame.
    pub copying: bool,
    /// There while an autosave or a save beside the window collects its entries, and only then: a tab may put slow ones here instead.
    pub later: Option<Vec<LaterEntries>>,
}

#[derive(Default)]
pub(crate) struct EvLog {
    log: Vec<(u64, SharedEvent)>,
    seq: u64,
    shadow: Vec<(u32, String, u32)>,
    focus: Option<u32>,
}
impl EvLog {
    fn push(&mut self, e: SharedEvent) {
        self.seq += 1;
        let n = self.seq;
        self.log.push((n, e));
        if self.log.len() > 1024 {
            self.log.drain(..256);
        }
    }
}
impl Shared {
    fn evlog(&self) -> std::sync::MutexGuard<'_, EvLog> {
        self.events.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn add_texture(&mut self, name: &str, w: u32, h: u32, rgba: Vec<u8>) -> u32 {
        self.next_id += 1;
        let id = self.next_id;
        let name = crate::util::text::numbered_name(name, "_", |name| self.textures.iter().any(|t| t.name == name));
        self.textures.push(SharedTex { id, name, w, h, rgba: Arc::new(rgba), rev: 1, tags: PictureTags::default() });
        id
    }
    /// Sets a texture's print resolution and colour space.
    pub fn set_texture_tags(&mut self, id: u32, tags: PictureTags) {
        if let Some(t) = self.textures.iter_mut().find(|t| t.id == id) {
            t.tags = tags;
        }
    }
    pub fn update_texture(&mut self, id: u32, w: u32, h: u32, rgba: Vec<u8>) {
        if let Some(t) = self.textures.iter_mut().find(|t| t.id == id) {
            t.w = w;
            t.h = h;
            t.rgba = Arc::new(rgba);
            t.rev += 1;
        }
    }
    /// `update_texture` with a copy of `rgba`, written over the old picture where nobody else reads that one: a big
    /// canvas is copied after every stroke, and new memory costs more than the copy.
    pub fn copy_to_texture(&mut self, id: u32, w: u32, h: u32, rgba: &[u8]) {
        if let Some(t) = self.textures.iter_mut().find(|t| t.id == id) {
            t.w = w;
            t.h = h;
            match Arc::get_mut(&mut t.rgba).filter(|old| old.len() == rgba.len()) {
                Some(old) => crate::util::bytes::copy(rgba, old),
                None => t.rgba = Arc::new(crate::util::bytes::copied(rgba)),
            }
            t.rev += 1;
        }
    }
    pub fn remove_texture(&mut self, id: u32) {
        self.textures.retain(|t| t.id != id);
    }
    /// Whether a module that can use textures was shown while this one was there: something may hold its number.
    pub fn seen_elsewhere(&self, id: u32) -> bool {
        id <= self.seen_to
    }
    pub fn rename_texture(&mut self, id: u32, name: &str) {
        if let Some(t) = self.textures.iter_mut().find(|t| t.id == id) {
            t.name = name.to_string();
        }
    }
    /// Adds a file as is, keeping its name even if another file has it.
    pub fn add_file(&mut self, name: &str, ext: &str, bytes: Vec<u8>) -> u32 {
        let id = self.next_file.max(1);
        self.next_file = id + 1;
        self.files.push(SharedFile { id, name: name.to_string(), ext: ext.to_string(), bytes: Arc::new(bytes), rev: 1 });
        id
    }
    /// Keeps something a module exported: a picture becomes a texture, anything else a
    /// file. `replaces` updates that earlier item instead of adding a new one; a new
    /// file whose name is taken gets "_2", "_3"... Returns the item's id.
    pub fn keep(&mut self, name: &str, ext: &str, bytes: Vec<u8>, replaces: Option<u32>) -> u32 {
        if crate::imgfmt::is_ext(ext)
            && let Some((w, h, px)) = crate::imgfmt::decode_rgba(&bytes)
        {
            if let Some(id) = replaces.filter(|id| self.texture(*id).is_some()) {
                self.update_texture(id, w, h, px);
                return id;
            }
            return self.add_texture(name, w, h, px);
        }
        if let Some(f) = self.files.iter_mut().find(|f| Some(f.id) == replaces && f.ext == ext) {
            f.bytes = Arc::new(bytes);
            f.rev += 1;
            return f.id;
        }
        let taken = |n: &str| self.files.iter().any(|f| f.ext == ext && f.name == n);
        let mut free = name.to_string();
        let mut i = 2;
        while taken(&free) {
            free = format!("{name}_{i}");
            i += 1;
        }
        self.add_file(&free, ext, bytes)
    }
    /// The shared files as save entries: `shared/files.json` lists them and
    /// `shared/file/<id>` holds each one's bytes.
    pub fn file_entries(&self) -> Vec<(String, Vec<u8>)> {
        if self.files.is_empty() {
            return vec![];
        }
        let list: Vec<serde_json::Value> =
            self.files.iter().map(|f| serde_json::json!({"id": f.id, "name": f.name, "ext": f.ext})).collect();
        let mut out = vec![(
            "shared/files.json".to_string(),
            serde_json::to_vec(&serde_json::json!({"files": list, "next": self.next_file})).unwrap_or_default(),
        )];
        out.extend(self.files.iter().map(|f| (format!("shared/file/{}", f.id), (*f.bytes).clone())));
        out
    }
    /// Loads the files saved by `file_entries`. Projects saved before the files moved
    /// here kept them in the Library tab's entries (`library/library.json`,
    /// `library/file/<id>`), so those are read too. A saved list replaces the current
    /// one, as the Library's own list did before the move (only documents that hold
    /// the Library have one); entries without a list leave the files alone.
    pub fn load_file_entries(&mut self, all: &HashMap<String, Vec<u8>>) {
        let Some((key, dir)) = [("shared/files.json", "shared/file"), ("library/library.json", "library/file")]
            .into_iter()
            .find(|(k, _)| all.contains_key(*k))
        else {
            return;
        };
        let Some(v) = all.get(key).and_then(|b| crate::project::parse::<serde_json::Value>(b)) else {
            crate::project::note_damage(key);
            return;
        };
        self.files.clear();
        self.next_file = 0;
        for f in v["files"].as_array().into_iter().flatten() {
            let id = f["id"].as_u64().unwrap_or(0) as u32;
            match all.get(&format!("{dir}/{id}")) {
                Some(b) => self.files.push(SharedFile {
                    id,
                    name: f["name"].as_str().unwrap_or("file").into(),
                    ext: f["ext"].as_str().unwrap_or("bin").into(),
                    bytes: Arc::new(b.clone()),
                    rev: 1,
                }),
                None => crate::project::note_damage(format!("{dir}/{id}")),
            }
        }
        let top = self.files.iter().map(|f| f.id + 1).max().unwrap_or(1);
        self.next_file = self.next_file.max(v["next"].as_u64().unwrap_or(1) as u32).max(top);
    }
    pub fn reset(&mut self) {
        self.files.clear();
        self.next_file = 0;
        self.reset_textures();
    }
    /// Only the textures: shared files are saved with the Library, so a new Paint file must not drop them.
    pub fn reset_textures(&mut self) {
        self.textures.clear();
        // next_id keeps counting: a new canvas with an old id picked up what modules still kept for the old one.
        let mut l = self.evlog();
        l.shadow.clear();
        l.push(SharedEvent::Reset);
    }
    pub fn cursor(&self) -> u64 {
        self.evlog().seq
    }
    pub fn poll(&self, cursor: &mut u64) -> Vec<SharedEvent> {
        let l = self.evlog();
        let v = l.log.iter().filter(|(n, _)| n > cursor).map(|(_, e)| e.clone()).collect();
        *cursor = l.seq;
        v
    }
    pub fn sync_events(&mut self) {
        let mut l = self.evlog();
        let mut ev = vec![];
        for (id, name, rev) in &l.shadow {
            match self.textures.iter().find(|t| t.id == *id) {
                None => ev.push(SharedEvent::Removed(*id)),
                Some(t) => {
                    if &t.name != name {
                        ev.push(SharedEvent::Renamed(*id));
                    }
                    if t.rev != *rev {
                        ev.push(SharedEvent::Updated(*id));
                    }
                }
            }
        }
        for t in &self.textures {
            if !l.shadow.iter().any(|(id, _, _)| *id == t.id) {
                ev.push(SharedEvent::Added(t.id));
                let cur = CUR_TAB.lock().map(|c| c.clone()).unwrap_or_default();
                if !cur.is_empty() {
                    if let Ok(mut o) = TEX_ORIGIN.lock() {
                        o.get_or_insert_with(HashMap::new).entry(t.id).or_insert(cur);
                    }
                }
            }
        }
        if ev.is_empty() {
            return;
        }
        l.shadow = self.textures.iter().map(|t| (t.id, t.name.clone(), t.rev)).collect();
        for e in ev {
            l.push(e);
        }
    }
    pub fn request_focus(&mut self, id: u32) {
        self.evlog().focus = Some(id);
    }
    pub fn take_focus(&mut self) -> Option<u32> {
        self.evlog().focus.take()
    }
    pub fn texture(&self, id: u32) -> Option<&SharedTex> {
        self.textures.iter().find(|t| t.id == id)
    }
}

static CUR_TAB: Mutex<String> = Mutex::new(String::new());
static TEX_ORIGIN: Mutex<Option<HashMap<u32, String>>> = Mutex::new(None);
pub fn set_current_tab(id: &str) {
    if let Ok(mut c) = CUR_TAB.lock() {
        c.clear();
        c.push_str(id);
    }
}
pub fn texture_origin(id: u32) -> Option<String> {
    TEX_ORIGIN.lock().ok()?.as_ref()?.get(&id).cloned()
}
static TAB_REQ: Mutex<Option<String>> = Mutex::new(None);
static UNDO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// An on-screen Undo button: the shell takes its undo step, as for Ctrl+Z.
pub fn request_undo() {
    UNDO.store(true, std::sync::atomic::Ordering::Relaxed);
}
pub fn take_undo_request() -> bool {
    UNDO.swap(false, std::sync::atomic::Ordering::Relaxed)
}
static SEARCH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Opens the one search, from a menu row of a tab.
pub fn request_search() {
    SEARCH.store(true, std::sync::atomic::Ordering::Relaxed);
}
pub fn take_search_request() -> bool {
    SEARCH.swap(false, std::sync::atomic::Ordering::Relaxed)
}
pub fn request_tab(id: &str) {
    if let Ok(mut n) = TAB_REQ.lock() {
        *n = Some(id.to_string());
    }
}
static BESIDE_REQ: Mutex<Option<String>> = Mutex::new(None);
/// Opens module `id` in its own window beside the current one (Paint's Ref board button, QA-0136), or brings that
/// window forward when it is already out.
pub fn request_beside(id: &str) {
    if let Ok(mut n) = BESIDE_REQ.lock() {
        *n = Some(id.to_string());
    }
}
pub fn take_beside_request() -> Option<String> {
    BESIDE_REQ.lock().ok().and_then(|mut n| n.take())
}
static OPEN_FILE: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);
pub fn request_open_file(path: &Path) {
    if let Ok(mut n) = OPEN_FILE.lock() {
        *n = Some(path.to_path_buf());
    }
}
pub fn take_open_file() -> Option<std::path::PathBuf> {
    OPEN_FILE.lock().ok().and_then(|mut n| n.take())
}
static BACK_IS_UNDO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// A canvas where a pen's Back button should undo calls this each frame it is true (QA-0070): the Shell then leaves
/// Alt+Left (what many tablet drivers send for it) alone instead of going back to Home. A frame without the call ends it.
pub fn set_back_is_undo(ctx: &egui::Context, on: bool) {
    let at = if on { ctx.cumulative_frame_nr().max(1) } else { 0 };
    BACK_IS_UNDO.store(at, std::sync::atomic::Ordering::Relaxed);
}
pub fn back_is_undo(ctx: &egui::Context) -> bool {
    let at = BACK_IS_UNDO.load(std::sync::atomic::Ordering::Relaxed);
    at != 0 && ctx.cumulative_frame_nr().saturating_sub(at) <= 1
}
static NEW_TAB: Mutex<Option<(String, std::path::PathBuf)>> = Mutex::new(None);
pub fn request_new_tab(id: &str, path: &Path) {
    if let Ok(mut n) = NEW_TAB.lock() {
        *n = Some((id.to_string(), path.to_path_buf()));
    }
}
pub fn take_new_tab() -> Option<(String, std::path::PathBuf)> {
    NEW_TAB.lock().ok().and_then(|mut n| n.take())
}
pub fn take_tab_request() -> Option<String> {
    TAB_REQ.lock().ok().and_then(|mut n| n.take()).or_else(crate::project::assets::take_nav_request)
}

pub mod mailbox {
    use std::sync::Mutex;
    static BOX: Mutex<Vec<(String, String, String)>> = Mutex::new(Vec::new());
    pub fn post(to_tab: &str, kind: &str, payload: String) {
        if let Ok(mut b) = BOX.lock() {
            b.push((to_tab.into(), kind.into(), payload));
        }
    }
    pub fn take(tab: &str) -> Vec<(String, String)> {
        let Ok(mut b) = BOX.lock() else { return vec![] };
        let mut out = vec![];
        b.retain(|(t, k, p)| {
            if t == tab {
                out.push((k.clone(), p.clone()));
                false
            } else {
                true
            }
        });
        out
    }

    static TYPED: Mutex<Vec<Box<dyn std::any::Any + Send>>> = Mutex::new(Vec::new());
    /// Leaves a typed message for whichever module takes messages of type `T`. The type is the address: one module receives each type.
    pub fn send<T: std::any::Any + Send>(message: T) {
        if let Ok(mut b) = TYPED.lock() {
            b.push(Box::new(message));
        }
        if let Some(ctx) = crate::ui::files::ctx() {
            ctx.request_repaint();
        }
    }
    /// Every waiting message of type `T`, oldest first.
    pub fn receive<T: std::any::Any + Send>() -> Vec<T> {
        receive_if(|_| true)
    }
    /// The waiting messages of type `T` that are for this receiver, oldest first. The others keep waiting: a module can be open twice.
    pub fn receive_if<T: std::any::Any + Send>(mine: impl Fn(&T) -> bool) -> Vec<T> {
        let Ok(mut b) = TYPED.lock() else { return vec![] };
        let mut out = vec![];
        for message in std::mem::take(&mut *b) {
            if message.downcast_ref::<T>().is_some_and(|m| !mine(m)) {
                b.push(message);
                continue;
            }
            match message.downcast::<T>() {
                Ok(m) => out.push(*m),
                Err(other) => b.push(other),
            }
        }
        out
    }
}

/// Why a file is handed to `Tab::open`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OpenAs {
    /// Dropped or opened while the user looks at this tab: the tab may add it to
    /// the current document (a dropped picture as a new layer).
    Here,
    /// The tab the user looks at refused it, or the file opens in a new tab: open it
    /// as this tab's own document.
    Other,
    /// A file from the asset library, edited in place: saving writes back to it.
    InPlace,
}

/// The tabs that can hold on to a shared texture by its number, in a material, a portrait or a node.
const USES_TEXTURES: [&str; 9] = ["model", "level", "rig2d", "library", "dialogue", "nodes", "patterns", "shaders", "generate"];

/// Draws a tab, with its keys: runs the actions whose keys were pressed this frame, so a key acts on the tab the user
/// looks at, and hands the keys the user chose to the tab's own code (`ui::key_list`).
pub fn show_tab(tab: &mut dyn Tab, ui: &mut egui::Ui, cx: &mut TabCtx) {
    let ctx = ui.ctx().clone();
    if USES_TEXTURES.contains(&tab.id()) {
        cx.shared.seen_to = cx.shared.next_id;
    }
    run_pressed_actions(tab, &ctx, cx);
    let swapped = crate::ui::key_list::swap_in(&ctx, tab.key_lists(&ctx));
    tab.ui(ui, cx);
    swapped.put_back(&ctx);
}

fn run_pressed_actions(tab: &mut dyn Tab, ctx: &egui::Context, cx: &mut TabCtx) {
    let lists = tab.key_lists(ctx).iter().filter(|l| l.runs == crate::ui::key_list::Runs::ByShell);
    // A shortcuts editor is waiting for keys: they are the new keys, not a command.
    if crate::ui::shortcuts_window::recording(ctx) {
        return;
    }
    let typing = ctx.egui_wants_keyboard_input();
    let tab_id = tab.id();
    for (list, a) in lists.flat_map(|l| l.actions().filter(|a| !a.held).map(move |a| (l, a))) {
        if list.all_keys(a.id).any(|keys| ctx.input_mut(|i| a.pressed_with(Some(keys), i, typing))) {
            let place = crate::suite::MODULES.iter().find(|m| m.tabs.contains(&tab_id)).map_or(tab_id, |m| m.id);
            crate::ui::usage::used_keys(place, a.label);
            tab.run(a, cx);
        }
    }
}

pub struct TabCtx<'a> {
    pub gpu: &'a Gpu,
    pub rs: &'a egui_wgpu::RenderState,
    pub shared: &'a mut Shared,
    pub dt: f32,
}
impl TabCtx<'_> {
    #[cfg(test)]
    pub fn notify(&self, level: Level, msg: impl Into<String>) {
        notify(level, msg);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Success,
    Warn,
    Error,
}
impl Level {
    pub fn guess(msg: &str) -> Level {
        let m = msg.to_lowercase();
        if ["fail", "could not", "error", "cannot", "can't", "not a ", "invalid", "unsupported", "corrupt"].iter().any(|k| m.contains(k)) {
            Level::Error
        } else if ["already running", " first", "keep at least", "nothing to", "no audio", "not found", "is full", "skipped"]
            .iter()
            .any(|k| m.contains(k))
        {
            Level::Warn
        } else if ["saved", "wrote", "exported", "imported", "zipped", "loaded", "added", "deleted"].iter().any(|k| m.contains(k)) {
            Level::Success
        } else {
            Level::Info
        }
    }
}
// A message for the toast and the Messages page; `detail` is the long text (an engine log) that only the page shows.
#[derive(Clone, Debug)]
pub struct Notice {
    pub level: Level,
    pub msg: String,
    pub detail: Option<String>,
    /// The toast has an Undo button, which sends this mail (`mailbox`): the tab and the kind.
    pub undo: Option<(&'static str, &'static str)>,
}
static NOTES: Mutex<Vec<Notice>> = Mutex::new(Vec::new());
static PROJECT: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);
pub fn project_path() -> Option<std::path::PathBuf> {
    PROJECT.lock().ok().and_then(|p| p.clone())
}
pub fn set_project_path(p: Option<std::path::PathBuf>) {
    if let Ok(mut x) = PROJECT.lock() {
        *x = p;
    }
}
static WORK: Mutex<Vec<(u64, String)>> = Mutex::new(Vec::new());
static WORK_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

#[must_use]
pub struct Working(u64);

impl Working {
    /// Other words for the same work, such as how far it is. Returns the ones before.
    pub fn say(&self, label: impl Into<String>) -> String {
        let mut list = WORK.lock().unwrap_or_else(|broken| broken.into_inner());
        let said = list.iter_mut().find(|(id, _)| *id == self.0);
        said.map(|(_, said)| std::mem::replace(said, label.into())).unwrap_or_default()
    }
}

impl Drop for Working {
    fn drop(&mut self) {
        if let Ok(mut list) = WORK.lock() {
            list.retain(|(id, _)| *id != self.0);
        }
        if let Some(ctx) = crate::ui::files::ctx() {
            ctx.request_repaint();
        }
    }
}

pub fn working(label: impl Into<String>) -> Working {
    let id = WORK_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if let Ok(mut list) = WORK.lock() {
        list.push((id, label.into()));
    }
    Working(id)
}

pub fn work_now() -> Vec<String> {
    WORK.lock().map(|list| list.iter().map(|(_, label)| label.clone()).collect()).unwrap_or_default()
}

pub fn notify(level: Level, msg: impl Into<String>) {
    notify_detail(level, msg, None);
}
// Like `notify`, with the full text behind the message (shown, with a Copy button, on the Messages page that a click on the toast opens).
pub fn notify_detail(level: Level, msg: impl Into<String>, detail: Option<String>) {
    let m = msg.into();
    if m.trim().is_empty() {
        return;
    }
    if let Ok(mut n) = NOTES.lock() {
        if n.len() < 64 {
            n.push(Notice { level, msg: m, detail, undo: None });
        }
    }
}
/// Says what was done, with an Undo button that shows `tab` and sends it `mail`.
pub fn notify_undo(msg: impl Into<String>, tab: &'static str, mail: &'static str) {
    if let Ok(mut notes) = NOTES.lock() {
        notes.push(Notice { level: Level::Info, msg: msg.into(), detail: None, undo: Some((tab, mail)) });
    }
}
static HINT: Mutex<Option<Notice>> = Mutex::new(None);
/// A passing hint from a tool ("Snap on"): shown like any notice but, unless it is a warning or an error, not kept
/// on the Messages page.
pub fn notify_brief(msg: impl Into<String>) {
    let msg = msg.into();
    match Level::guess(&msg) {
        level @ (Level::Warn | Level::Error) => notify(level, msg),
        level => {
            if let Ok(mut hint) = HINT.lock() {
                *hint = Some(Notice { level, msg, detail: None, undo: None });
            }
        }
    }
}
pub fn take_hint() -> Option<Notice> {
    HINT.lock().ok().and_then(|mut h| h.take())
}
pub fn take_notes() -> Vec<Notice> {
    NOTES.lock().map(|mut n| std::mem::take(&mut *n)).unwrap_or_default()
}
pub fn flush_status(s: &mut String) {
    if !s.is_empty() {
        let m = std::mem::take(s);
        notify(Level::guess(&m), m);
    }
}

static KEY_OWNERS: Mutex<Vec<egui::Id>> = Mutex::new(Vec::new());
pub fn dialog_thread<T: Send + 'static>(ctx: &egui::Context, f: impl FnOnce() -> T + Send + 'static) -> std::sync::mpsc::Receiver<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    let ctx = ctx.clone();
    #[cfg(test)]
    {
        let _ = (&ctx, f, tx);
        return rx;
    }
    #[allow(unreachable_code)]
    {
        std::thread::spawn(move || {
            let _ = tx.send(f());
            ctx.request_repaint();
        });
        rx
    }
}
pub fn keyboard_owner(id: egui::Id) {
    if let Ok(mut v) = KEY_OWNERS.lock() {
        if !v.contains(&id) {
            v.push(id);
        }
    }
}
pub fn is_keyboard_owner(id: egui::Id) -> bool {
    KEY_OWNERS.lock().is_ok_and(|v| v.contains(&id))
}
static RAW_KEY_OWNERS: Mutex<Vec<egui::Id>> = Mutex::new(Vec::new());
/// A canvas that wants every key (a game view, a code editor) registers here; the Shell then takes no shortcut while it has focus.
pub fn raw_key_owner(id: egui::Id) {
    keyboard_owner(id);
    if let Ok(mut v) = RAW_KEY_OWNERS.lock() {
        if !v.contains(&id) {
            v.push(id);
        }
    }
}
pub fn raw_keys_focused(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.focused()).is_some_and(|id| RAW_KEY_OWNERS.lock().is_ok_and(|v| v.contains(&id)))
}

/// What a tab's next Undo or Redo does.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum UndoNext {
    /// The tab does not say: the button is on, without the name of the step.
    #[default]
    Unknown,
    /// There is no step: the button is off.
    Nothing,
    /// The name of the step ("cut", "move Lamp").
    Step(String),
}

impl UndoNext {
    /// The words of the button and the menu row: "Undo cut".
    pub fn label(&self, redo: bool) -> String {
        let verb = if redo { "Redo" } else { "Undo" };
        match self {
            UndoNext::Step(name) if !name.is_empty() => format!("{verb} {name}"),
            _ => verb.to_string(),
        }
    }
}

/// One tab of a module. Every method below says what it is for; methods not yet
/// reviewed are listed in docs/refactor.md ("Review the Tab trait").
pub trait Tab {
    /// The tab's id, the same string as its entry in the tab table (`shell::tab_table`).
    /// The shell uses it to find the tab's title, description and module, and to
    /// remember which tabs are open.
    fn id(&self) -> &'static str;
    /// Draws the tab. Called every frame while the tab is shown.
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx);
    /// Called once when the tab becomes shown (opened, or switched back to).
    fn on_show(&mut self, _ctx: &egui::Context) {}
    /// True when Ctrl+N (New file, docs/design.md Shortcuts) makes a new document inside this tab, as in its field's
    /// apps (Paint: the New canvas window, adding a canvas to the project). The shell then leaves the key to the tab,
    /// which handles it in `ui`, and starts no new project. Default false: the shell's New project.
    fn claims_new_key(&self) -> bool {
        false
    }
    /// True when the tab opens things with Ctrl+O itself (Forge: a scene). The shell then leaves the key to it.
    fn claims_open_key(&self) -> bool {
        false
    }
    /// Called once when the tab stops being shown (switched away, or popped out).
    /// Stop what should not carry on unseen: playback, recording, game input.
    fn on_hide(&mut self, _ctx: &egui::Context) {}
    /// Called every frame while the tab is not shown, for work that must keep
    /// running in the background (e.g. Board's live sync). Keep it cheap.
    fn while_hidden(&mut self, _ctx: &egui::Context) {}
    /// OLD, to delete (docs/refactor.md, "One undo"): true makes the shell take
    /// snapshots of this tab for undo. Tabs move to recorded steps at their rework.
    fn shell_undo(&self) -> bool {
        false
    }
    /// OLD, to delete with `shell_undo`: the data a snapshot keeps (default: the saved data).
    fn undo_entries(&self, cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        self.save_entries(cx)
    }
    /// OLD, to delete with `shell_undo`: puts a snapshot back (default: loads it like a save).
    fn undo_restore(&mut self, entries: &std::collections::HashMap<String, Vec<u8>>, cx: &mut TabCtx) {
        self.load_entries(entries, cx)
    }
    /// What the tab's keys do now (`ui::key_list`): the shell lists the actions in the command palette and answers
    /// their keys, each list as its `runs` says; buttons take their tooltip from it. The lists come from the registry
    /// `modules::key_lists`; override this only when which of them answer depends on what the tab is doing.
    fn key_lists(&self, _ctx: &egui::Context) -> &'static [&'static crate::ui::key_list::KeyList] {
        key_lists::of(self.id())
    }
    /// Runs an action of a `Runs::ByShell` list (picked in the palette or by its keys).
    fn run(&mut self, _action: &crate::ui::actions::Action, _cx: &mut TabCtx) {}
    /// The tab's menus in the shell's one menu (the menu button at the left of the top bar), after File. It is
    /// the only ☰: a module bar never has one of its own. Draw each menu (View, Debug) with `ui::menu::named`; inside
    /// the shell's menu it opens as a submenu. A few rows need no submenu: draw them with `ui::menu::item`. A tab
    /// without menus leaves this empty and the shell's menu shows just File.
    fn menus(&mut self, _ui: &mut egui::Ui, _cx: &mut TabCtx) {}
    /// The tab's own rows in the shell's Edit menu, under Undo and Redo (Cut, Copy, Find). Start with a separator.
    fn edit_items(&mut self, _ui: &mut egui::Ui, _cx: &mut TabCtx) {}
    /// True when `file_items` draws something: a tab with documents of its own (canvases) inside its file.
    fn has_file_items(&self) -> bool {
        false
    }
    /// The tab's own entries at the top of the shell's File menu (New canvas…, Delete canvas…). The shell's New, Open
    /// and Rename, which are about the file that holds them, then move into a submenu named after the module.
    fn file_items(&mut self, _ui: &mut egui::Ui, _cx: &mut TabCtx) {}
    /// The tab's controls in the middle of the shell's top bar (Forge's Play and Stop), shown while its module has no
    /// tab picker there. Keep it to what runs or stops the whole module, at one width: it is centred.
    fn bar_middle(&mut self, _ui: &mut egui::Ui, _cx: &mut TabCtx) {}
    /// The tab's controls at the right end of the shell's top bar, laid out right to left: add the main action
    /// (Export) first so it is right-most. Keep it to the main action; the rest belongs in `menus`.
    fn bar_end(&mut self, _ui: &mut egui::Ui, _cx: &mut TabCtx) {}
    /// Opens a file; `how` says why it came. Return true if the tab took it, false
    /// if it is not for this tab (the shell then tries the next tab or module).
    /// The default calls the OLD methods below; tabs override `open` at their rework.
    fn open(&mut self, p: &Path, how: OpenAs, cx: &mut TabCtx) -> bool {
        match how {
            OpenAs::Here => self.open_path_active(p, cx),
            OpenAs::Other => self.open_path(p, cx),
            OpenAs::InPlace => self.open_asset_file(p, cx),
        }
    }
    /// OLD, to merge into `open` (OpenAs::Here) at the tab's rework.
    fn open_path_active(&mut self, p: &Path, cx: &mut TabCtx) -> bool {
        self.open_path(p, cx)
    }
    /// OLD, to merge into `open` (OpenAs::Other) at the tab's rework.
    fn open_path(&mut self, _p: &Path, _cx: &mut TabCtx) -> bool {
        false
    }
    /// The tab's document as named entries: one JSON document plus binary files
    /// (build them with `project::entries::Entries`). The shell prefixes each name
    /// with the tab id and writes them into the document or project file. A panic
    /// here is caught and the tab reported as not saved. During an autosave, or a save
    /// beside the window, a tab may put entries that are slow to make
    /// in `cx.shared.autosave.later` instead.
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        vec![]
    }
    /// Gets back what `save_entries` returned, names without the tab id (read them
    /// with `project::entries::Loaded`). A panic here is caught.
    fn load_entries(&mut self, _entries: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {}
    /// OLD, to delete (docs/refactor.md, "One export on save"): runs after a
    /// successful save; its two users (Model's Godot sync, Rig 2D's export target)
    /// move to `export_files` with `ForgeFile::to_folder` at their rework.
    fn after_save(&mut self, _cx: &mut TabCtx) {}
    /// OLD, to delete with `after_save`: true when the tab writes its own export on
    /// save, so the shell does not tell the user to export by hand.
    fn exports_itself_on_save(&self) -> bool {
        false
    }
    /// Empties the tab for a new document, or before another one is opened. Return
    /// true if you did it in place (to keep what is slow to rebuild, such as GPU
    /// resources), false to let the shell build a new tab. After a reset in place,
    /// `revision` must differ from before.
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        false
    }
    /// Runs after New (Ctrl+N, File > New) emptied the tab, not after the resets before an Open: a tab whose empty
    /// state has nothing to work on starts the new document here (Paint opens its New canvas window).
    fn started_new(&mut self, _cx: &mut TabCtx) {}
    /// A number that changes on every change to the document, used to tell unsaved
    /// work, to skip unchanged undo snapshots and asset lists. It must change on
    /// every change, or unsaved work can be lost when closing: with recorded undo
    /// steps return `Some(steps.revision())`. None lets the shell compare whole
    /// saves instead (correct, but slow for big documents).
    fn revision(&self) -> Option<u64> {
        None
    }
    /// The shared textures that belong to this tab's file, when not all of them do: a file made only of such tabs
    /// saves no others.
    fn own_textures(&self) -> Option<&std::collections::BTreeSet<u32>> {
        None
    }
    /// The saved entries that hold only how the tab looks (which view is open, where the playhead is): they go into the
    /// file, but a change in them alone is not unsaved work.
    fn look_entries(&self) -> &'static [&'static str] {
        &[]
    }
    /// Where the work itself was drawn, without the panels around it: the picture of the file on Home shows this. None
    /// takes the whole tab.
    fn picture_area(&self) -> Option<egui::Rect> {
        None
    }
    /// For tabs that edit files on disk in place (Code, Forge) instead of a Kiln
    /// document: the files with changes not yet written. The shell shows them as
    /// unsaved work and names them when asking to save before closing.
    fn unsaved_files(&self) -> Vec<std::path::PathBuf> {
        vec![]
    }
    /// Writes every file `unsaved_files` lists. Called when the user chooses Save
    /// before closing.
    fn save_files(&mut self) {}
    /// OLD, replaced by `actions`: (label, id) pairs for the command palette.
    fn commands(&self) -> Vec<(String, String)> {
        vec![]
    }
    /// OLD, replaced by `run`: runs a `commands` id.
    fn run_command(&mut self, _id: &str) {}
    /// Undo (or redo) the tab's last step. Return true if the tab handled it; false lets
    /// the shell try snapshots (old) and then pass Ctrl+Z on to the focused text field.
    fn undo_step(&mut self, _redo: bool) -> bool {
        false
    }
    /// What Undo (or Redo) would do now, for its button and its row in Edit.
    fn undo_next(&self, _redo: bool) -> UndoNext {
        UndoNext::Unknown
    }
    /// What this tab offers to the rest of Kiln (sounds, sprites, dialogues...), read
    /// regularly by the shell (skipped while `revision` is unchanged) and listed in the
    /// Library. Each item makes its files only when someone asks for them.
    fn assets(&self) -> Vec<crate::project::assets::Provided> {
        vec![]
    }
    /// Only for tests and automated screenshots, never used by the app: true once
    /// the tab shows its real content (document loaded, first frame drawn), so a
    /// screenshot is not taken half-loaded.
    fn loaded(&self) -> bool {
        true
    }
    /// OLD, to merge into `example` at the tab's rework: sample content for the tab.
    fn test_scenario(&mut self, _cx: &mut TabCtx) {}
    /// Going away (docs/refactor.md): true only for the shell's stand-in for a tab
    /// that is not built yet. Real tabs keep the default.
    fn placeholder(&self) -> bool {
        false
    }
    /// The file name to suggest the first time a new document is saved, taken from
    /// the document itself (a title, or the file it was imported from). None lets
    /// the shell suggest one from the project and module names.
    fn suggested_name(&self) -> Option<String> {
        None
    }
    /// OLD, to delete (docs/refactor.md, "One export on save"): the bytes of a model
    /// opened in place, used only by Forge's write-back for .glb. A tab opened with
    /// `OpenAs::InPlace` returns that file from `export_files` with `to_folder` instead.
    fn asset_bytes(&mut self, _ext: &str, _cx: &mut TabCtx) -> Option<anyhow::Result<Vec<u8>>> {
        None
    }
    /// OLD, to merge into `open` (OpenAs::InPlace) at the tab's rework.
    fn open_asset_file(&mut self, p: &Path, cx: &mut TabCtx) -> bool {
        self.open_path_active(p, cx)
    }
    /// Files to write after a successful save; the shell writes them in the
    /// background. `for_game` is true when the project has a game that updates on
    /// save: then return the files the game needs. Whatever `for_game` says, return
    /// the files headed to a folder the user chose (`ForgeFile::to_folder`), such as
    /// a Godot folder or an export target. `stem` is the saved file's name without
    /// extension. Exports belong here, never in `save_entries` (which also runs for
    /// autosaves and change checks).
    fn export_files(&mut self, for_game: bool, stem: &str, cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        if for_game { self.forge_files(stem, cx) } else { vec![] }
    }
    /// OLD, to merge into `export_files` at each tab's rework (docs/refactor.md,
    /// "One export on save"): the files the game needs, asked only when there is a game.
    fn forge_files(&mut self, _stem: &str, _cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        vec![]
    }
    /// True when the tab's own UI already handles this dropped file where it was
    /// dropped (Scribe puts a picture at the drop point); the shell then does
    /// nothing more with it, so the file is not opened twice.
    fn catches_drop(&self, _p: &Path) -> bool {
        false
    }
    /// Fills the tab with its example, built in code (no example files ship). The
    /// same content serves users (the Example menu), tests and the windowless
    /// screenshots, so tests check what users see. The default calls the OLD methods.
    fn example(&mut self, cx: &mut TabCtx) {
        self.load_example(cx);
    }
    /// OLD, to merge into `example` at the tab's rework: a richer example than
    /// `test_scenario` (6 tabs).
    fn load_example(&mut self, cx: &mut TabCtx) {
        self.test_scenario(cx);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/modules/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/unit/modules/panel_check.rs"]
mod panel_check;

#[cfg(test)]
#[path = "../../tests/unit/modules/godot_export_check.rs"]
mod godot_export_check;
pub fn origin_label(id: &str) -> String {
    match id {
        "build" | "model" => "Model",
        "level" => "Level",
        "world" => "World",
        "animate" => "Animate",
        "rig2d" => "Rig",
        "paint" => "Paint",
        "generate" | "patterns" | "shaders" | "nodes" => "Texture",
        "dialogue" => "Story",
        "studio" | "music" | "daw" | "tracker" | "sound bank" => "Audio",
        "soundfx" | "sfx" => "Sound FX",
        "fonts" | "font" => "Fonts",
        "scribe" => "Scribe",
        "present" => "Present",
        "database" => "Database",
        "particles" => "Particles",
        "brushes" => "Brushes",
        "ref" => "Ref",
        "tiles" => "Tiles",
        "foley" => "Audio",
        "playtest" => "Playtest",
        "jams" => "Jams",
        "projects" => "Projects",
        "engine" => "Forge",
        "code" => "Code",
        "import" => "Imported",
        "scenes" => "Scenes",
        "board" => "Board",
        "notes" => "Notes",
        "mind" => "Mind",
        "cut" => "Cut",
        "library" => "Assets",
        "sound fx" => "Sound FX",
        o => o,
    }
    .to_string()
}

pub fn json_entry<T: serde::Serialize + PartialEq>(name: &str, doc: &T, empty: &T) -> Vec<(String, Vec<u8>)> {
    if doc == empty { Vec::new() } else { vec![(name.to_string(), serde_json::to_vec(doc).unwrap_or_default())] }
}
