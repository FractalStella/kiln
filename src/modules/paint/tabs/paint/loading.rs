//! Pictures read and decoded on a worker thread (B8): a big file took seconds on the UI thread. `Loads::poll`
//! hands over, once a frame, what finished; the caller then opens it as it asked.
use super::buf::PixBuf;
use super::file_formats;
use super::layers::Stack;
use crate::modules::PictureTags;
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;

/// What a picture is read for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Want {
    /// The Import window; `into` places it on the current canvas.
    Import { into: bool },
    /// A new layer on canvas `into`, the one open when it was asked for.
    Layer { into: u32 },
    /// A canvas for a game file opened in place.
    Asset,
}

/// A read picture: one flat image, with a note when its colours were converted and the print size and linear mark
/// it carries (F6), or a layered file with its picture.
pub enum Picture {
    Flat { w: u32, h: u32, d: Vec<u8>, note: Option<String>, tags: Option<PictureTags> },
    Layered { stack: Box<Stack>, live: Box<PixBuf>, flat: Vec<u8> },
}

pub struct Loaded {
    pub path: PathBuf,
    pub want: Want,
    /// The picture, or what to tell the user.
    pub got: Result<Picture, String>,
}

#[derive(Default)]
pub struct Loads {
    jobs: Vec<(Want, JoinHandle<Loaded>)>,
}

impl Loads {
    pub fn start(&mut self, path: &Path, want: Want) {
        let path = path.to_path_buf();
        let job = std::thread::spawn(move || {
            let got = read(&path, want);
            Loaded { path, want, got }
        });
        self.jobs.push((want, job));
    }
    /// Forgets the pictures being read for a canvas's layer: their canvases are gone.
    pub fn drop_layers(&mut self) {
        self.jobs.retain(|(want, _)| !matches!(want, Want::Layer { .. }));
    }
    pub fn busy(&self) -> bool {
        !self.jobs.is_empty()
    }
    /// The loads that finished, in the order they were started.
    pub fn poll(&mut self) -> Vec<Loaded> {
        let mut done = vec![];
        let mut i = 0;
        while i < self.jobs.len() {
            if self.jobs[i].1.is_finished() {
                let (_, job) = self.jobs.remove(i);
                match job.join() {
                    Ok(l) => done.push(l),
                    Err(_) => crate::modules::notify(crate::modules::Level::Error, "Reading a picture failed".to_string()),
                }
            } else {
                i += 1;
            }
        }
        done
    }
}

/// Reads and decodes `path` as `want` needs it.
pub fn read(path: &Path, want: Want) -> Result<Picture, String> {
    let unread = || format!("Could not read {}", path.display());
    match want {
        Want::Import { .. } if file_formats::is_layered(path) => {
            let (stack, live) = file_formats::open_layered(path)?;
            let flat = stack.flat(&live);
            Ok(Picture::Layered { stack: Box::new(stack), live: Box::new(live), flat })
        }
        Want::Import { .. } => {
            let b = std::fs::read(path).map_err(|_| unread())?;
            let (w, h, d, from) = crate::imgfmt::decode_rgba_managed(&b).ok_or("Could not decode image")?;
            Ok(Picture::Flat { w, h, d, note: from.map(|f| file_formats::converted_note(&f)), tags: crate::imgfmt::picture_tags(&b) })
        }
        Want::Layer { .. } => {
            let (w, h, d, from) = file_formats::decode_any(path).ok_or_else(unread)?;
            Ok(Picture::Flat { w, h, d, note: from.map(|f| file_formats::converted_note(&f)), tags: None })
        }
        Want::Asset => {
            let b = std::fs::read(path).map_err(|_| unread())?;
            let (w, h, d, _) = crate::imgfmt::decode_rgba_managed(&b).ok_or_else(unread)?;
            Ok(Picture::Flat { w, h, d, note: None, tags: crate::imgfmt::picture_tags(&b) })
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/loading/tests.rs"]
mod tests;
