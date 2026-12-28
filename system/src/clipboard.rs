//! Pictures on the system's clipboard.

use std::sync::{Mutex, PoisonError};

use arboard::{Clipboard, Error, ImageData};
use image::RgbaImage;

/// Puts a picture on the clipboard.
pub fn copy_image(picture: RgbaImage) -> Result<(), Error> {
    let (width, height) = (picture.width() as usize, picture.height() as usize);
    with_clipboard(|clipboard| clipboard.set_image(ImageData { width, height, bytes: picture.into_raw().into() }))
}

/// Reads the picture on the clipboard. None when it holds something else, or nothing.
pub fn paste_image() -> Option<RgbaImage> {
    let found = with_clipboard(Clipboard::get_image).ok()?;
    let picture = RgbaImage::from_raw(found.width as u32, found.height as u32, found.bytes.into_owned())?;
    (picture.width() > 0 && picture.height() > 0).then_some(picture)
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
