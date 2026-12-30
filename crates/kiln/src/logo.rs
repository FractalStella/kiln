//! Kiln's logo as pixels, for the window and for kiln.exe (build/main.rs).
use image::RgbaImage;

const SVG: &str = include_str!("../assets/kiln.svg");

/// Draws it, `size` pixels wide. That of a beta is blue, to tell the two apart at a glance.
pub fn logo(size: u32, is_beta: bool) -> Option<RgbaImage> {
    let mut picture = kiln_pictures::svg::rasterize(SVG, size, size)?;
    if is_beta {
        // The orange of the flame with its red and its blue changed over.
        picture.pixels_mut().for_each(|pixel| pixel.0.swap(0, 2));
    }
    Some(picture)
}
