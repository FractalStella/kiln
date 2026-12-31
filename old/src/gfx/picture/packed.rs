//! Pictures on their way into a file. Packing a big one as PNG takes a tenth of a second, so an autosave only copies the
//! pixels on the window's thread and packs them on its own.
use super::buf::PixBuf;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

/// Names one picture of one buffer: its pixel storage, length and version (`PixBuf::new`). A picture that no buffer has
/// is named with a place where none can be.
pub type Key = (usize, usize, u64);
/// Packed layer and mask pictures: a save packs only what changed (B9).
pub type Pngs = Arc<Mutex<HashMap<Key, Arc<Vec<u8>>>>>;

pub fn key(b: &PixBuf) -> Key {
    (b.px.as_ptr() as usize, b.px.len(), b.version)
}
pub fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The picture of a layer or mask for the file.
pub enum Picture {
    Packed(Arc<Vec<u8>>),
    /// Copied pixels, still to be packed.
    Pixels {
        key: Key,
        w: u32,
        h: u32,
        px: Arc<Vec<u8>>,
    },
}
impl From<Vec<u8>> for Picture {
    fn from(png: Vec<u8>) -> Self {
        Picture::Packed(Arc::new(png))
    }
}
impl Picture {
    pub fn pack(self, pngs: &Pngs) -> Result<Arc<Vec<u8>>, String> {
        match self {
            Picture::Packed(png) => Ok(png),
            Picture::Pixels { key, w, h, px } => {
                let png = crate::imgfmt::png(w, h, &px, image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())?;
                let png = Arc::new(png);
                lock(pngs).insert(key, png.clone());
                Ok(png)
            }
        }
    }
}
