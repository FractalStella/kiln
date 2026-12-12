//! Drag-and-drop that winit 0.30 misses (QA-0135): on Wayland it reads no drops at all, and on Windows it only takes
//! files (`CF_HDROP`), so a picture dragged from a web browser never arrived. This module reads drops on Kiln's main
//! window itself (`wl` for Wayland, `win` for Windows) and hands them to egui as ordinary dropped files: a picture
//! that comes as bytes or as a web link is saved to a temporary file first, so every module that takes dropped files
//! takes it too. X11 keeps winit's own drops (files only).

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

/// Drops read beside winit; nothing when Kiln's window system already gives them (X11).
pub struct Drops {
    rx: Receiver<Msg>,
    tx: Sender<Msg>,
    hovering: bool,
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
    /// Adds this frame's hovered and dropped files to egui's input.
    pub fn feed(&mut self, raw: &mut egui::RawInput) {
        if raw.viewport_id != egui::ViewportId::ROOT {
            return;
        }
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Hover(on) => self.hovering = on,
                Msg::Got(Got::Files(paths)) | Msg::Ready(paths) => {
                    self.hovering = false;
                    raw.dropped_files.extend(paths.into_iter().map(|p| std::sync::Arc::new(Local(p)) as egui::DroppedFileHandle));
                }
                Msg::Got(got) => {
                    self.hovering = false;
                    let tx = self.tx.clone();
                    let wake = crate::ui::files::ctx();
                    std::thread::spawn(move || {
                        let _ = tx.send(match resolve(got, &drop_dir()) {
                            Ok(paths) => Msg::Ready(paths),
                            Err(e) => Msg::Failed(format!("{e:#}")),
                        });
                        if let Some(c) = wake {
                            c.request_repaint();
                        }
                    });
                }
                Msg::Failed(e) => crate::modules::notify(crate::modules::Level::Warn, e),
            }
        }
        if self.hovering {
            raw.hovered_files.push(egui::HoveredFile::default());
        }
    }
}

pub fn start(cc: &eframe::CreationContext<'_>) -> Option<Drops> {
    let (tx, rx) = std::sync::mpsc::channel();
    #[cfg(target_os = "linux")]
    {
        let reader = wl::start(cc, tx.clone())?;
        Some(Drops { rx, tx, hovering: false, reader: Some(reader) })
    }
    #[cfg(windows)]
    {
        win::start(cc, tx.clone())?;
        Some(Drops { rx, tx, hovering: false })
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
    std::env::temp_dir().join("kiln-drops").join(format!("{}-{stamp}", std::process::id()))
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
                    (fetch(&url)?, name)
                }
                None => anyhow::bail!("Kiln can't use what was dropped: drop a picture, a picture's link or a file"),
            }
        }
    };
    let Ok(format) = image::guess_format(&bytes) else {
        anyhow::bail!("What was dropped is not a picture Kiln can read. On a web page, drag the picture itself, not its link")
    };
    let ext = format.extensions_str().first().copied().unwrap_or("png");
    let stem = Path::new(&name).file_stem().and_then(|s| s.to_str()).map(clean_name).filter(|s| !s.is_empty());
    std::fs::create_dir_all(dir)?;
    let path = dir.join(format!("{}.{ext}", stem.as_deref().unwrap_or("dropped picture")));
    std::fs::write(&path, bytes)?;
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
