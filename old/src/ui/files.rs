use crate::modules::{Level, notify};
use eframe::egui;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock, mpsc},
};

static CTX: OnceLock<egui::Context> = OnceLock::new();
static PENDING: Mutex<Vec<(String, mpsc::Receiver<Vec<PathBuf>>)>> = Mutex::new(Vec::new());
static READY: Mutex<Option<HashMap<String, Vec<PathBuf>>>> = Mutex::new(None);

pub fn init(ctx: &egui::Context) {
    let _ = CTX.set(ctx.clone());
    place::on_screen_thread();
}
pub fn ctx() -> Option<egui::Context> {
    CTX.get().cloned()
}
static GAME: Mutex<Option<PathBuf>> = Mutex::new(None);
pub fn game_project() -> Option<PathBuf> {
    GAME.lock().ok().and_then(|g| g.clone()).filter(|p| p.is_dir())
}
pub fn set_game_project(p: Option<PathBuf>) {
    if let Ok(mut g) = GAME.lock() {
        *g = p;
    }
}

pub mod inbox;
pub mod layout;
pub mod place;

pub struct Dialog {
    title: String,
    name: String,
    filters: Vec<(String, Vec<String>)>,
    directory: Option<PathBuf>,
    anywhere: bool,
    module: String,
}

impl Default for Dialog {
    fn default() -> Self {
        Dialog::new()
    }
}

impl Dialog {
    pub fn for_module(mut self, module: Option<&str>) -> Dialog {
        if let Some(m) = module {
            self.module = m.to_string();
        }
        self
    }
    pub fn new() -> Dialog {
        Dialog {
            title: String::new(),
            name: String::new(),
            filters: vec![],
            directory: None,
            anywhere: false,
            module: crate::suite::current().map_or_else(String::new, |m| crate::suite::base_id(m.id).to_string()),
        }
    }
    pub fn set_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }
    pub fn set_file_name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }
    // Linux file portals often ignore the start folder, which is why the project case uses a Kiln window.
    pub fn set_directory(mut self, dir: impl AsRef<Path>) -> Self {
        self.directory = Some(dir.as_ref().to_path_buf());
        self
    }
    pub fn add_filter<S: ToString>(mut self, name: impl Into<String>, extensions: &[S]) -> Self {
        self.filters.push((name.into(), extensions.iter().map(|e| e.to_string()).collect()));
        self
    }
    pub fn outside_projects(mut self) -> Self {
        self.anywhere = true;
        self
    }

    fn project(&self) -> Option<PathBuf> {
        if self.anywhere {
            return None;
        }
        crate::workspace::current_folder().filter(|p| p.is_dir())
    }
    fn start_folder(&self) -> Option<PathBuf> {
        self.directory.clone().or_else(|| if self.anywhere { None } else { self.project().or_else(game_project) })
    }
    fn native(&self, folder: Option<PathBuf>) -> rfd::FileDialog {
        let mut d = rfd::FileDialog::new();
        if !self.title.is_empty() {
            d = d.set_title(self.title.clone());
        }
        if !self.name.is_empty() {
            d = d.set_file_name(self.name.clone());
        }
        for (name, extensions) in &self.filters {
            d = d.add_filter(name.clone(), extensions);
        }
        if let Some(folder) = folder {
            d = d.set_directory(folder);
        }
        d
    }
    pub fn pick_file(self) -> Option<PathBuf> {
        let folder = self.start_folder();
        self.native(folder).pick_file()
    }
    pub fn pick_files(self) -> Option<Vec<PathBuf>> {
        let folder = self.start_folder();
        self.native(folder).pick_files()
    }
    pub fn pick_folder(self) -> Option<PathBuf> {
        let folder = self.start_folder();
        self.native(folder).pick_folder()
    }
    // Blocks while the window is open: call from a worker thread. On the screen thread it falls back to the system dialog.
    pub fn save_file(self) -> Option<PathBuf> {
        self.choose(false)
    }
    pub fn export_folder(self) -> Option<PathBuf> {
        self.choose(true)
    }

    fn choose(self, folder_only: bool) -> Option<PathBuf> {
        let system = |d: &Dialog, at: Option<PathBuf>| {
            let d2 = d.native(at);
            if folder_only { d2.pick_folder() } else { d2.save_file() }
        };
        let Some(project) = self.project().filter(|_| !place::is_screen_thread()) else {
            let at = self.start_folder();
            return system(&self, at);
        };
        let extensions: Vec<String> = self.filters.first().map(|f| f.1.clone()).unwrap_or_default();
        let ask = place::describe(&project, &self.title, &self.name, extensions, folder_only, self.directory.as_deref(), &self.module);
        match place::request(ask).recv() {
            Ok(place::Answer::Path(path) | place::Answer::Library(path)) => Some(path),
            Ok(place::Answer::Elsewhere) => system(&self, Some(project)),
            _ => None,
        }
    }
}

pub fn res_prefix(dir: &Path) -> String {
    let own = crate::project::godot::game_of(dir);
    let game: Option<PathBuf> = own.or_else(|| GAME.lock().ok().and_then(|g| g.clone()));
    match game.and_then(|g| dir.strip_prefix(&g).ok().map(|r| r.to_string_lossy().replace('\\', "/"))) {
        Some(rel) if rel.is_empty() => "res://".to_string(),
        Some(rel) => format!("res://{}/", rel.trim_matches('/')),
        None => "res://".to_string(),
    }
}
/// Draws the window again, from any thread.
pub fn repaint() {
    if let Some(c) = CTX.get() {
        c.request_repaint();
    }
}

pub fn save(dialog: impl FnOnce() -> Dialog + Send + 'static, write: impl FnOnce(&Path) -> anyhow::Result<String> + Send + 'static) {
    #[cfg(test)]
    {
        let _ = (dialog, write);
        return;
    }
    #[allow(unreachable_code)]
    std::thread::spawn(move || {
        if let Some(p) = dialog().save_file() {
            match write(&p) {
                Ok(m) => notify(Level::Success, m),
                Err(e) => notify(Level::Error, format!("{e:#}")),
            }
        }
        repaint();
    });
}
#[cfg(test)]
pub static TEST_OUT: Mutex<Option<PathBuf>> = Mutex::new(None);
pub fn save_into(dialog: impl FnOnce() -> Dialog + Send + 'static, write: impl FnOnce(&Path) -> anyhow::Result<String> + Send + 'static) {
    #[cfg(test)]
    {
        let _ = dialog;
        if let Some(d) = TEST_OUT.lock().ok().and_then(|g| g.clone()) {
            match write(&d) {
                Ok(m) => notify(Level::Success, m),
                Err(e) => notify(Level::Error, format!("{e:#}")),
            }
        }
        return;
    }
    #[allow(unreachable_code)]
    std::thread::spawn(move || {
        if let Some(p) = dialog().export_folder() {
            match write(&p) {
                Ok(m) => notify(Level::Success, m),
                Err(e) => notify(Level::Error, format!("{e:#}")),
            }
        }
        repaint();
    });
}
pub fn save_bytes(dialog: impl FnOnce() -> Dialog + Send + 'static, bytes: Vec<u8>) {
    save(dialog, move |p| {
        crate::util::files::save_file(p, &bytes)
            .map(|_| format!("Saved {}", p.display()))
            .map_err(|e| anyhow::anyhow!("Could not write {}: {e}", p.display()))
    });
}
enum Pick {
    One,
    Many,
    Folder,
    Save,
    Export,
}
fn start(key: &str, dialog: impl FnOnce() -> Dialog + Send + 'static, how: Pick) {
    #[cfg(test)]
    {
        let _ = (key, dialog, how);
        return;
    }
    #[allow(unreachable_code)]
    if busy(key) {
        return;
    }
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let d = dialog();
        let r: Vec<PathBuf> = match how {
            Pick::One => d.pick_file().into_iter().collect(),
            Pick::Many => d.pick_files().unwrap_or_default(),
            Pick::Folder => d.pick_folder().into_iter().collect(),
            Pick::Save => d.save_file().into_iter().collect(),
            Pick::Export => d.export_folder().into_iter().collect(),
        };
        let _ = tx.send(r);
        repaint();
    });
    if let Ok(mut p) = PENDING.lock() {
        p.push((key.to_string(), rx));
    }
}
pub fn pick(key: &str, dialog: impl FnOnce() -> Dialog + Send + 'static) {
    start(key, dialog, Pick::One)
}
pub fn pick_many(key: &str, dialog: impl FnOnce() -> Dialog + Send + 'static) {
    start(key, dialog, Pick::Many)
}
pub fn ask_save(key: &str, dialog: impl FnOnce() -> Dialog + Send + 'static) {
    start(key, dialog, Pick::Save)
}
pub fn pick_folder(key: &str, dialog: impl FnOnce() -> Dialog + Send + 'static) {
    start(key, dialog, Pick::Folder)
}
pub fn export_folder(key: &str, dialog: impl FnOnce() -> Dialog + Send + 'static) {
    start(key, dialog, Pick::Export)
}
fn collect() {
    let Ok(mut p) = PENDING.lock() else { return };
    let Ok(mut r) = READY.lock() else { return };
    let ready = r.get_or_insert_with(HashMap::new);
    p.retain(|(k, rx)| match rx.try_recv() {
        Ok(v) => {
            if !v.is_empty() {
                ready.insert(k.clone(), v);
            }
            false
        }
        Err(mpsc::TryRecvError::Empty) => true,
        Err(_) => false,
    });
}
/// The keys for the file dialogs of what a tab has open. Make it anew with each file or project the tab loads: the
/// answer of a dialog asked before then goes to nobody, not into the file that is open now.
pub struct Asker(u64);

impl Default for Asker {
    fn default() -> Asker {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        Asker(NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
    }
}

impl Asker {
    /// The keys of one project, for what is kept per project and not per tab: the answer waits for the project that asked.
    pub fn of(project: &Path) -> Asker {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut hasher = DefaultHasher::new();
        project.hash(&mut hasher);
        Asker(hasher.finish())
    }

    pub fn key(&self, what: &str) -> String {
        format!("{what} {}", self.0)
    }
}

pub fn take_many(key: &str) -> Option<Vec<PathBuf>> {
    collect();
    READY.lock().ok()?.as_mut()?.remove(key)
}
pub fn take(key: &str) -> Option<PathBuf> {
    take_many(key).and_then(|v| v.into_iter().next())
}
pub fn take_peek(key: &str) -> bool {
    collect();
    READY.lock().map(|r| r.as_ref().is_some_and(|m| m.contains_key(key))).unwrap_or(false)
}
pub fn busy(key: &str) -> bool {
    PENDING.lock().map(|p| p.iter().any(|(k, _)| k == key)).unwrap_or(false)
}
