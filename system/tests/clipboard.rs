use image::{Rgba, RgbaImage};
use kiln_system::clipboard::*;

/// One test, as every program on the computer shares the clipboard. GitHub's Linux machines have none: there, this only
/// checks that it is an error and not a crash. On a computer with a screen it does nothing, to keep what its user copied.
#[test]
fn a_copied_picture_can_be_pasted() {
    let picture = RgbaImage::from_fn(3, 2, |x, y| Rgba([x as u8 * 100, y as u8 * 200, 50, 255]));
    let has_screen = cfg!(windows) || ["DISPLAY", "WAYLAND_DISPLAY"].iter().any(|name| std::env::var_os(name).is_some());
    if has_screen {
        if std::env::var_os("CI").is_none() {
            return;
        }
        copy_image(picture.clone()).unwrap();
        assert_eq!(paste_image(), Some(picture));
    } else {
        assert!(copy_image(picture).is_err());
        assert_eq!(paste_image(), None);
    }
}
