use super::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::SystemTime;

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Batch {
    pub added: Vec<PathBuf>,
    pub removed: Vec<PathBuf>,
    pub modified: Vec<PathBuf>,
}
impl Batch {
    pub fn structural(&self) -> bool {
        !self.added.is_empty() || !self.removed.is_empty()
    }
}

type Snap = HashMap<PathBuf, (SystemTime, u64, bool)>;

const SKIP: [&str; 4] = ["builds", "node_modules", "target", "__pycache__"];

pub(super) fn snapshot(root: &Path) -> Snap {
    fn walk(d: &Path, out: &mut Snap) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            if out.len() > 400_000 {
                return;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || SKIP.contains(&name.as_str()) {
                continue;
            }
            let p = e.path();
            let Ok(t) = e.file_type() else { continue };
            if t.is_dir() {
                out.insert(p.clone(), (SystemTime::UNIX_EPOCH, 0, true));
                walk(&p, out);
            } else if let Ok(m) = e.metadata() {
                out.insert(p, (m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len(), false));
            }
        }
    }
    let mut out = HashMap::new();
    walk(root, &mut out);
    out
}

pub(super) fn diff(old: &Snap, new: &Snap) -> Batch {
    let mut b = Batch::default();
    for (p, v) in new {
        match old.get(p) {
            None => b.added.push(p.clone()),
            Some(o) => {
                if !v.2 && (o.0 != v.0 || o.1 != v.1) {
                    b.modified.push(p.clone());
                }
            }
        }
    }
    for p in old.keys() {
        if !new.contains_key(p) {
            b.removed.push(p.clone());
        }
    }
    b.added.sort();
    b.removed.sort();
    b.modified.sort();
    b
}

pub(crate) struct Watch {
    rx: mpsc::Receiver<Batch>,
    stop: Arc<AtomicBool>,
    focused: Arc<AtomicBool>,
    pub root: PathBuf,
}

impl Watch {
    pub fn start(root: PathBuf, ctx: egui::Context) -> Watch {
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let focused = Arc::new(AtomicBool::new(true));
        let (s2, f2, r2) = (stop.clone(), focused.clone(), root.clone());
        std::thread::spawn(move || {
            let mut old = snapshot(&r2);
            let mut slow = 1u32;
            while !s2.load(Ordering::Relaxed) {
                let wait = Duration::from_millis(if f2.load(Ordering::Relaxed) { 1000 } else { 4000 } * slow as u64);
                let t = Instant::now();
                while t.elapsed() < wait && !s2.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(100));
                }
                if s2.load(Ordering::Relaxed) {
                    break;
                }
                let started = Instant::now();
                let new = snapshot(&r2);
                slow = if started.elapsed() > Duration::from_millis(150) { 3 } else { 1 };
                let b = diff(&old, &new);
                old = new;
                if b != Batch::default() {
                    if tx.send(b).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
            }
        });
        Watch { rx, stop, focused, root }
    }
    pub fn set_focus(&self, on: bool) {
        self.focused.store(on, Ordering::Relaxed);
    }
    pub fn poll(&self) -> Vec<Batch> {
        let mut v = vec![];
        while let Ok(b) = self.rx.try_recv() {
            v.push(b);
        }
        v
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

pub(super) const AS_WRITTEN: [&str; 3] = ["tscn", "scn", "tres"];
pub(super) const IMPORTED: [&str; 14] =
    ["png", "jpg", "jpeg", "webp", "svg", "wav", "ogg", "mp3", "glb", "gltf", "ttf", "otf", "hdr", "exr"];
fn ext(p: &Path) -> String {
    p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase()
}

/// Backups, temporary and editor leftovers: not something the player (or the game) cares about, so no list shows them.
pub(super) fn is_leftover(name: &str) -> bool {
    let lower: String = name.to_lowercase();
    ["bak", "tmp", "orig", "swp", "temp"].iter().any(|ext| lower.ends_with(&format!(".{ext}")))
        || lower.ends_with('~')
        || lower == "thumbs.db"
        || lower == "desktop.ini"
}

pub(super) fn scan_rows(root: &Path, collapsed: &HashSet<PathBuf>) -> Vec<(PathBuf, usize, bool)> {
    fn walk(d: &Path, depth: usize, out: &mut Vec<(PathBuf, usize, bool)>, collapsed: &HashSet<PathBuf>) {
        let mut v: Vec<(PathBuf, bool)> = std::fs::read_dir(d)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| !e.file_name().to_string_lossy().starts_with('.') && !is_leftover(&e.file_name().to_string_lossy()))
            .map(|e| {
                let dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                (e.path(), dir)
            })
            .collect();
        v.sort_by_key(|(p, dir)| (!*dir, p.file_name().map(|n| n.to_string_lossy().to_lowercase())));
        for (p, dir) in v {
            if out.len() >= 150_000 {
                return;
            }
            out.push((p.clone(), depth, dir));
            if dir && !collapsed.contains(&p) {
                walk(&p, depth + 1, out, collapsed);
            }
        }
    }
    let mut out = vec![];
    walk(root, 0, &mut out, collapsed);
    out
}

impl Engine {
    /// Runs every frame: one background watcher replaces the periodic project walks the UI thread used to do.
    // Picks up a finished file scan. A worker that died (a panic) is dropped, so scans start again and the
    // repaint below stops.
    fn collect_scan(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.xf.x.scan_rx {
            match rx.try_recv() {
                Ok(rows) => {
                    self.files = rows;
                    self.files_at = Instant::now();
                    self.xf.x.scan_rx = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.xf.x.scan_rx = None,
                Err(mpsc::TryRecvError::Empty) => {
                    // A scan started by scan_files has no context to wake the window with.
                    ctx.request_repaint_after(Duration::from_millis(50));
                }
            }
        }
    }

    pub(super) fn watch_tick(&mut self, ctx: &egui::Context) {
        // Before the no-host return: a scan of a folder opened without a host still lands.
        self.collect_scan(ctx);
        let Some(root) = self.project() else {
            self.xf.x.watch = None;
            return;
        };
        if self.xf.x.watch.as_ref().is_none_or(|w| w.root != root) {
            self.xf.x.watch = Some(Watch::start(root.clone(), ctx.clone()));
            self.xf.x.watch_rev += 1;
        }
        let focused = ctx.input(|i| i.focused);
        let batches = self
            .xf
            .x
            .watch
            .as_ref()
            .map(|w| {
                w.set_focus(focused);
                w.poll()
            })
            .unwrap_or_default();
        let mut structural = false;
        let mut modified: Vec<PathBuf> = vec![];
        for b in batches {
            structural |= b.structural();
            modified.extend(b.modified.iter().cloned());
            modified.extend(b.added.iter().filter(|p| !p.is_dir()).cloned());
            self.xf.x.watch_rev += 1;
        }
        if self.xf.x.scan_rx.is_none() && (structural || self.files_at.elapsed() > Duration::from_secs(30)) {
            let (tx, rx) = mpsc::channel();
            let (r, c, cx) = (root.clone(), self.collapsed.clone(), ctx.clone());
            self.xf.x.scan_rx = Some(rx);
            std::thread::spawn(move || {
                let _ = tx.send(scan_rows(&r, &c));
                cx.request_repaint();
            });
        }
        if self.xf.x.classes_due.is_some_and(|t| Instant::now() >= t) {
            self.xf.x.classes_due = None;
            self.scan_project_classes();
        }
        if structural || !modified.is_empty() {
            super::library_bar::forget_owners();
        }
        if modified.is_empty() {
            self.after_imports(&root);
            return;
        }
        if modified.iter().any(|p| ext(p) == "gd") && self.host.as_ref().is_some_and(|h| h.is_ready()) {
            self.xf.x.classes_due = Some(Instant::now() + Duration::from_millis(700));
        }
        for p in &modified {
            let rel = res_path(&root, p);
            ctx.data_mut(|d| d.insert_temp(egui::Id::unique(("lib_thumb", rel.as_str())), library::ThumbState::Ready(None)));
            ctx.data_mut(|d| d.remove::<library::ThumbState>(egui::Id::unique(("lib_thumb", rel.as_str()))));
        }
        self.xf.x.lib_cache = None;
        if self.game_host.is_some() {
            self.xf
                .x
                .play_changed
                .extend(modified.iter().filter(|p| IMPORTED.contains(&ext(p).as_str()) || AS_WRITTEN.contains(&ext(p).as_str())).cloned());
        }
        self.on_external_changes(&root, &modified);
    }

    fn text_hash(text: &str) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        text.hash(&mut h);
        h.finish()
    }

    /// What the scene file looked like when Kiln last loaded or saved it: a file that still reads the same was not changed by anyone else.
    pub(super) fn remember_current_scene(&mut self) {
        if let (Some(project), Some(path)) = (self.project(), self.scene.as_ref().map(|s| s.path.clone())) {
            self.remember_scene_disk(&super::scene_ops::disk_path(&project, &path));
        }
    }

    pub(super) fn remember_scene_disk(&mut self, path: &Path) {
        if let Ok(text) = std::fs::read_to_string(path) {
            self.xf.x.scene_disk.insert(path.to_path_buf(), Self::text_hash(&text));
        }
    }

    fn on_external_changes(&mut self, root: &Path, modified: &[PathBuf]) {
        let recent_save = self.xf.x.self_write_at.elapsed() < Duration::from_secs(3);
        let scene_path = self.scene.as_ref().map(|s| (s.path.clone(), s.dirty));
        for p in modified {
            let unchanged = ext(p) == "tscn"
                && std::fs::read_to_string(p).ok().is_some_and(|t| self.xf.x.scene_disk.get(p) == Some(&Self::text_hash(&t)));
            if ext(p) == "tscn" && !unchanged {
                if let Some((sp, dirty)) = &scene_path {
                    if res_path(root, p) == *sp && !recent_save {
                        if *dirty {
                            if self.xf.x.changed_notified.insert(p.clone()) {
                                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                                let kept = keep_their_version(root, p).map_or_else(
                                    || "Do not save until you have copied it".to_string(),
                                    |at| format!("A copy of the new one is in {}", at.display()),
                                );
                                notify(
                                    Level::Warn,
                                    format!("{name} changed outside Forge while you have unsaved edits. Saving replaces it. {kept}"),
                                );
                            }
                        } else {
                            notify(Level::Info, "The scene changed on disk: reloaded");
                            self.reload_scene();
                        }
                    }
                }
            }
            if let Some(f) = self.open_files.iter_mut().find(|f| &f.path == p) {
                if let Ok(disk) = std::fs::read_to_string(p) {
                    if disk != f.text && disk != f.saved {
                        if f.text == f.saved {
                            f.text = disk.clone();
                            f.saved = disk;
                            f.lint_hash = 0;
                        } else if self.xf.x.changed_notified.insert(p.clone()) {
                            notify(
                                Level::Warn,
                                format!(
                                    "{} changed on disk while you have unsaved edits here",
                                    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
                                ),
                            );
                        }
                    } else if disk == f.saved {
                        self.xf.x.changed_notified.remove(p);
                    }
                }
            }
        }
        if self.game_host.is_none() {
            for p in modified {
                if IMPORTED.contains(&ext(p).as_str()) && !self.xf.x.pending_import.contains(p) {
                    self.xf.x.pending_import.push(p.clone());
                }
            }
            self.xf.x.import_due = Some(Instant::now() + Duration::from_millis(900));
        }
    }

    fn after_imports(&mut self, root: &Path) {
        let mut finished: Vec<Vec<PathBuf>> = vec![];
        self.xf.x.edit_imports.retain(|(rx, paths)| match rx.try_recv() {
            Ok(_) => {
                finished.push(paths.clone());
                false
            }
            Err(mpsc::TryRecvError::Empty) => true,
            Err(_) => false,
        });
        for paths in finished {
            self.xf.x.lib_cache = None;
            notify(
                Level::Info,
                format!(
                    "Reimported {}",
                    if paths.len() == 1 {
                        paths[0].file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
                    } else {
                        format!("{} files", paths.len())
                    }
                ),
            );
            if self.scene.is_some() {
                let list: Vec<String> = paths.iter().map(|p| res_path(root, p)).collect();
                self.call("retexture", json!([list]), Rk::Quiet);
            }
        }
        if self.xf.x.import_due.is_some_and(|t| Instant::now() >= t)
            && !self.xf.x.pending_import.is_empty()
            && self.xf.x.edit_imports.is_empty()
        {
            self.xf.x.import_due = None;
            let Some(bin) = self.bin.clone() else {
                self.xf.x.pending_import.clear();
                return;
            };
            let paths: Vec<PathBuf> = std::mem::take(&mut self.xf.x.pending_import);
            let (tx, rx) = mpsc::channel();
            let (b, r) = (bin, root.to_path_buf());
            std::thread::spawn(move || {
                let _ = tx.send(host::import_project(&b, &r, true).is_ok());
            });
            self.xf.x.edit_imports.push((rx, paths));
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/host/watch/tests.rs"]
mod tests;

pub(crate) fn keep_their_version(root: &Path, file: &Path) -> Option<PathBuf> {
    let folder = root.join(".kiln").join("overwritten");
    std::fs::create_dir_all(&folder).ok()?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let to = folder.join(format!("{stamp}-{}", file.file_name()?.to_string_lossy()));
    std::fs::copy(file, &to).ok()?;
    Some(to)
}
