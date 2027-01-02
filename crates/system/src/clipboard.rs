//! Pictures on the system's clipboard.

use std::sync::{Mutex, PoisonError};

use arboard::{Clipboard, Error, ImageData};

/// Puts a picture on the clipboard: its size, and its pixels as red, green, blue and opacity.
pub fn copy_image([width, height]: [u32; 2], rgba: Vec<u8>) -> Result<(), Error> {
    with_clipboard(|clipboard| clipboard.set_image(ImageData { width: width as usize, height: height as usize, bytes: rgba.into() }))
}

/// Reads the picture on the clipboard, in the same form. None when it holds something else, or nothing.
pub fn paste_image() -> Option<([u32; 2], Vec<u8>)> {
    let found = with_clipboard(Clipboard::get_image).ok()?;
    let is_whole = found.bytes.len() == found.width * found.height * 4 && !found.bytes.is_empty();
    is_whole.then(|| ([found.width as u32, found.height as u32], found.bytes.into_owned()))
}

/// Does something with the clipboard, opening it the first time. It stays open for as long as Kiln runs: on Linux a
/// copied picture stays in the program it comes from, and is lost when that closes the clipboard.
fn with_clipboard<T>(work: impl FnOnce(&mut Clipboard) -> Result<T, Error>) -> Result<T, Error> {
    static OPEN: Mutex<Option<Clipboard>> = Mutex::new(None);
    let mut open = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
    let clipboard = match &mut *open {
        Some(clipboard) => clipboard,
        closed => closed.insert(Clipboard::new()?),
    };
    work(clipboard)
}
