//! Drag-and-drop that winit 0.30 misses (QA-0135): on Wayland it reads no drops at all, and on Windows it only takes
//! files (`CF_HDROP`), so a picture dragged from a web browser never arrived. This module reads drops on Kiln's
//! windows itself (`wl` for Wayland, `win` for Windows) and hands them to egui as ordinary dropped files: a picture
//! that comes as bytes or as a web link is saved to a temporary file first, so every module that takes dropped files
//! takes it too. X11 keeps winit's own drops (files only).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};

/// What a drop carried, as read from the window system.
#[derive(Debug, PartialEq)]
pub enum Got {
    Files(Vec<PathBuf>),
    /// A picture's bytes, with the name the source gave it (may be empty).
    Data {
        bytes: Vec<u8>,
        name: String,
    },
    /// A link, a `text/uri-list` or HTML with an `<img>`.
    Text(String),
}

pub(crate) enum Msg {
    Hover(bool),
    Got(Got),
    Ready(Vec<PathBuf>),
    Failed(String),
}

/// A dropped file on disk, as egui hands it on.
#[derive(Debug)]
struct Local(PathBuf);

impl egui::DroppedFile for Local {
    fn path(&self) -> &Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

/// What happened over one of Kiln's windows.
pub(crate) type Sent = (egui::ViewportId, Msg);

/// Drops read beside winit; nothing when Kiln's window system already gives them (X11).
pub struct Drops {
    rx: Receiver<Sent>,
    tx: Sender<Sent>,
    /// The window something is dragged over.
    hovering: Option<egui::ViewportId>,
    /// What was dropped on each window, until that window takes its input.
    dropped: HashMap<egui::ViewportId, Vec<PathBuf>>,
    #[cfg(windows)]
    targets: win::Targets,
    #[cfg(target_os = "linux")]
    reader: Option<crate::platform::wayland::Stop<wl::Reader>>,
}

impl Drop for Drops {
    fn drop(&mut self) {
        #[cfg(target_os = "linux")]
        if let Some(r) = self.reader.take() {
            r.stop();
        }
    }
}

impl Drops {
    /// Adds what is dragged over and dropped on a window to that window's input.
    pub fn feed(&mut self, raw: &mut egui::RawInput) {
        #[cfg(windows)]
        self.targets.watch_new_windows(&self.tx);
        while let Ok((window, m)) = self.rx.try_recv() {
            match m {
                Msg::Hover(on) => self.hovering = on.then_some(window),
                Msg::Got(Got::Files(paths)) | Msg::Ready(paths) => self.dropped.entry(window).or_default().extend(paths),
                Msg::Got(got) => {
                    let tx = self.tx.clone();
                    let wake = crate::ui::files::ctx();
                    std::thread::spawn(move || {
                        let done = match resolve(got, &drop_dir()) {
                            Ok(paths) => Msg::Ready(paths),
                            Err(e) => Msg::Failed(format!("{e:#}")),
                        };
                        let _ = tx.send((window, done));
                        if let Some(c) = wake {
                            c.request_repaint_of(window);
                        }
                    });
                }
                Msg::Failed(e) => crate::modules::notify(crate::modules::Level::Warn, e),
            }
        }
        if self.hovering == Some(raw.viewport_id) {
            raw.hovered_files.push(egui::HoveredFile::default());
        }
        let mine = self.dropped.remove(&raw.viewport_id).unwrap_or_default();
        raw.dropped_files.extend(mine.into_iter().map(|p| std::sync::Arc::new(Local(p)) as egui::DroppedFileHandle));
        // A window closed meanwhile must not find the files when it opens again.
        self.dropped.retain(|window, _| raw.viewports.contains_key(window));
    }
}

pub fn start(cc: &eframe::CreationContext<'_>) -> Option<Drops> {
    std::thread::spawn(|| sweep(&drops_root(), KEEP_DROPS));
    let (tx, rx) = std::sync::mpsc::channel();
    #[cfg(target_os = "linux")]
    {
        let reader = wl::start(cc, tx.clone())?;
        Some(Drops { rx, tx, hovering: None, dropped: HashMap::new(), reader: Some(reader) })
    }
    #[cfg(windows)]
    {
        Some(Drops { rx, tx, hovering: None, dropped: HashMap::new(), targets: win::Targets::new(cc.egui_ctx.clone()) })
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = (cc, tx, rx);
        None
    }
}

/// Where pictures that came as bytes or links are saved: a new folder for each drop, so names never clash.
fn drop_dir() -> PathBuf {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    drops_root().join(format!("{}-{stamp}", std::process::id()))
}

fn drops_root() -> PathBuf {
    std::env::temp_dir().join("kiln-drops")
}

/// How long a saved drop is kept: modules read the file when it is dropped (Ref keeps its own copy), but a module
/// that links the file (Paint's import) may read it again later in the session.
const KEEP_DROPS: std::time::Duration = std::time::Duration::from_secs(7 * 24 * 3600);

/// Deletes the drop folders in `root` older than `keep`.
pub fn sweep(root: &Path, keep: std::time::Duration) {
    let Ok(list) = std::fs::read_dir(root) else { return };
    for e in list.flatten() {
        let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age > keep);
        if old {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// The files a drop stands for: pictures that came as bytes or links are saved into `dir` (web links are fetched).
pub fn resolve(got: Got, dir: &Path) -> anyhow::Result<Vec<PathBuf>> {
    use crate::util::picture_link::{Link, fetch, picture_link};
    let (bytes, name) = match got {
        Got::Files(paths) => return Ok(paths),
        Got::Data { bytes, name } => (bytes, name),
        Got::Text(text) => {
            let files = uri_files(&text);
            if !files.is_empty() {
                return Ok(files);
            }
            match picture_link(&text) {
                Some(Link::File(p)) => return Ok(vec![p]),
                Some(Link::Data(d)) => (crate::util::text::unb64_lossy(d.trim()), String::new()),
                Some(Link::Web(url)) => {
                    let name = url_name(&url);
                    let bytes = fetch(&url).map_err(|e| {
                        anyhow::anyhow!("Could not download the dropped picture ({e:#}). Save it from the browser, then drop the file")
                    })?;
                    (bytes, name)
                }
                None => anyhow::bail!("Kiln can't use what was dropped: drop a picture or a link to one"),
            }
        }
    };
    let Ok(format) = image::guess_format(&bytes) else {
        anyhow::bail!("What was dropped is not a picture Kiln can read. On a web page, drag the picture itself, not its link")
    };
    let ext = format.extensions_str().first().copied().unwrap_or("png");
    let stem = Path::new(&name).file_stem().and_then(|s| s.to_str()).map(clean_name).filter(|s| !s.is_empty());
    let path = dir.join(format!("{}.{ext}", stem.as_deref().unwrap_or("dropped picture")));
    std::fs::create_dir_all(dir)
        .and_then(|_| std::fs::write(&path, bytes))
        .map_err(|e| anyhow::anyhow!("Could not save the dropped picture in {}: {e}", dir.display()))?;
    Ok(vec![path])
}

/// The local files of a `text/uri-list`, only when every entry is one (a browser's list names web pages).
pub fn uri_files(text: &str) -> Vec<PathBuf> {
    use crate::util::picture_link::{Link, picture_link};
    let entries: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    if entries.is_empty() || !entries.iter().all(|e| e.starts_with("file://")) {
        return vec![];
    }
    entries.iter().filter_map(|e| if let Some(Link::File(p)) = picture_link(e) { Some(p) } else { None }).collect()
}

/// A file name from a link's last path part, without its query; empty for a bare site.
fn url_name(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or("");
    let after_host = path.split_once("://").map_or(path, |x| x.1).split_once('/').map_or("", |x| x.1);
    after_host.rsplit('/').find(|p| !p.is_empty()).unwrap_or("").to_string()
}

/// Letters, digits, spaces, `-` and `_` only, at most 60 characters.
fn clean_name(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_')).take(60).collect::<String>().trim().to_string()
}

/// UTF-16 text (little-endian, as Windows and Firefox send it) up to its first NUL.
pub fn utf16(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&u| u != 0).collect();
    String::from_utf16_lossy(&units)
}

/// The first file's name in a Windows `FileGroupDescriptorW` (cItems, then FILEDESCRIPTORW records whose name is
/// 260 UTF-16 units at byte 72).
pub fn file_group_name(bytes: &[u8]) -> String {
    bytes.get(4 + 72..4 + 72 + 520).map(utf16).unwrap_or_default()
}

#[cfg(target_os = "linux")]
mod wl;

#[cfg(windows)]
mod win;

#[cfg(test)]
#[path = "../../tests/unit/platform/drops/tests.rs"]
mod tests;
