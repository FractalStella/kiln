//! Pictures onto the system clipboard, shared by every module that copies one (Paint, Photo).

use anyhow::{Context, Result};
use std::sync::Mutex;

/// One handle for the whole run: on Linux the copied picture is served by Kiln itself, and dropping the last
/// handle takes it off the clipboard unless a clipboard manager grabbed it first.
static CLIPBOARD: Mutex<Option<arboard::Clipboard>> = Mutex::new(None);

/// Puts a picture on the system clipboard: `rgba` is `width` × `height` pixels, 4 bytes each, straight alpha.
pub fn copy_image(width: usize, height: usize, rgba: Vec<u8>) -> Result<()> {
    let mut slot = CLIPBOARD.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let clipboard = match slot.as_mut() {
        Some(clipboard) => clipboard,
        None => slot.insert(arboard::Clipboard::new().context("opening the system clipboard")?),
    };
    clipboard.set_image(arboard::ImageData { width, height, bytes: rgba.into() }).context("putting the picture on the clipboard")
}

/// The picture on the system clipboard, if there is one: width, height and 4-byte RGBA pixels.
pub fn paste_image() -> Option<(usize, usize, Vec<u8>)> {
    let mut slot = CLIPBOARD.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let clipboard = match slot.as_mut() {
        Some(clipboard) => clipboard,
        None => slot.insert(arboard::Clipboard::new().ok()?),
    };
    let image = clipboard.get_image().ok()?;
    (image.width > 0 && image.height > 0).then(|| (image.width, image.height, image.bytes.into_owned()))
}
