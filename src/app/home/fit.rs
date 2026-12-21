// Home's measured sizes: the pinned tiles, recent cards and module wall are drawn with these.
pub(super) const PIN_H: f32 = 66.0;
pub(super) const RECENT_H: f32 = 46.0;
pub(super) const SHELF_ROW_H: f32 = 30.0;
pub(super) const SHELF_ROW_STEP: f32 = SHELF_ROW_H + 2.0;
pub(super) const SHELF_HEAD_H: f32 = 24.0;
pub(super) const SHELF_BETWEEN: f32 = 8.0;
/// The recent card's picture: as high as the card less its inset, and never wider than this.
pub(super) const THUMB_W: f32 = 40.0;
pub(super) const THUMB_INSET: f32 = 6.0;

/// Height of the module wall: its tallest column, each column a list of the module counts of its groups.
pub fn wall_height(columns: &[Vec<usize>]) -> f32 {
    columns.iter().map(|c| c.iter().map(|n| SHELF_HEAD_H + *n as f32 * SHELF_ROW_STEP + SHELF_BETWEEN).sum::<f32>()).fold(0.0, f32::max)
}

#[cfg(test)]
#[path = "../../../tests/unit/app/home/fit.rs"]
mod tests;
