// Home's vertical budget: the sizes the launcher is drawn with, and the height they add up to, so a test can hold it to one screen.
#[cfg(test)]
pub(super) const TOP_PAD: f32 = 10.0;
#[cfg(test)]
pub(super) const TITLE_H: f32 = 34.0;
#[cfg(test)]
pub(super) const STRIP_H: f32 = 28.0;
#[cfg(test)]
pub(super) const HEADING_H: f32 = 20.0;
pub(super) const PIN_H: f32 = 66.0;
pub(super) const RECENT_H: f32 = 46.0;
#[cfg(test)]
pub(super) const BUTTON_H: f32 = 28.0;
pub(super) const SHELF_ROW_H: f32 = 30.0;
pub(super) const SHELF_ROW_STEP: f32 = SHELF_ROW_H + 2.0;
pub(super) const SHELF_HEAD_H: f32 = 24.0;
pub(super) const SHELF_BETWEEN: f32 = 8.0;
#[cfg(test)]
pub(super) const SECTION_GAP: f32 = 10.0;
#[cfg(test)]
pub(super) const ITEM_GAP: f32 = 4.0;
/// The recent card's picture: as high as the card less its inset, and never wider than this.
pub(super) const THUMB_W: f32 = 40.0;
pub(super) const THUMB_INSET: f32 = 6.0;

/// Height of the module wall: its tallest column, each column a list of the module counts of its groups.
pub fn wall_height(columns: &[Vec<usize>]) -> f32 {
    columns.iter().map(|c| c.iter().map(|n| SHELF_HEAD_H + *n as f32 * SHELF_ROW_STEP + SHELF_BETWEEN).sum::<f32>()).fold(0.0, f32::max)
}

#[cfg(test)]
/// Height of the whole launcher with `pin_rows` rows of pinned tiles, a row of recent files or not, and this wall.
pub fn content_height(pin_rows: usize, recent: bool, wall: &[Vec<usize>]) -> f32 {
    let pins =
        if pin_rows > 0 { HEADING_H + ITEM_GAP + pin_rows as f32 * PIN_H + (pin_rows as f32 - 1.0) * 10.0 + SECTION_GAP } else { 0.0 };
    let recent = if recent { HEADING_H + ITEM_GAP + RECENT_H + SECTION_GAP } else { 0.0 };
    TOP_PAD + TITLE_H + SECTION_GAP + STRIP_H + 12.0 + pins + recent + BUTTON_H + ITEM_GAP + 8.0 + wall_height(wall)
}

#[cfg(test)]
#[path = "../../../tests/unit/app/home/fit.rs"]
mod tests;
