//! The picture of Kiln's window, for the bar of the system.
use egui::IconData;

const SVG: &str = include_str!("../assets/kiln.svg");
const SIZE: u32 = 256;

/// Draws it. That of a beta is blue, to tell the two apart at a glance.
pub fn icon(is_beta: bool) -> Option<IconData> {
    let picture = kiln_pictures::svg::rasterize(SVG, SIZE, SIZE)?;
    let (width, height) = picture.dimensions();
    let mut rgba = picture.into_raw();
    if is_beta {
        // The orange of the flame with its red and its blue changed over.
        rgba.chunks_mut(4).for_each(|pixel| pixel.swap(0, 2));
    }
    Some(IconData { rgba, width, height })
}
