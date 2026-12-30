//! The picture of Kiln's window, for the bar of the system.
use crate::logo::logo;
use egui::IconData;

const SIZE: u32 = 256;

/// The logo, as egui takes it.
pub fn icon(is_beta: bool) -> Option<IconData> {
    let picture = logo(SIZE, is_beta)?;
    let (width, height) = picture.dimensions();
    Some(IconData { rgba: picture.into_raw(), width, height })
}
