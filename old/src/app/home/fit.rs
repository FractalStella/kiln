// Home's measured sizes: the module tiles, recent cards and arranger are drawn with these.
pub(super) const TILE_H: f32 = 54.0;
/// The least width of a pinned tile that shows its name, its count and its number.
pub(super) const PIN_LEAST_W: f32 = 150.0;
pub(super) const SHELF_ROW_H: f32 = 30.0;
pub(super) const SHELF_ROW_STEP: f32 = SHELF_ROW_H + 2.0;
pub(super) const SHELF_HEAD_H: f32 = 24.0;
pub(super) const SHELF_BETWEEN: f32 = 8.0;
/// A recent file's card: its name line, and the least and most height of the picture over it.
pub(super) const RECENT_FOOT: f32 = 30.0;
pub(super) const RECENT_PIC: (f32, f32) = (58.0, 104.0);

/// Height of the module wall: its tallest column, each column a list of the module counts of its groups.
pub fn wall_height(columns: &[Vec<usize>]) -> f32 {
    columns.iter().map(|c| c.iter().map(|n| SHELF_HEAD_H + *n as f32 * SHELF_ROW_STEP + SHELF_BETWEEN).sum::<f32>()).fold(0.0, f32::max)
}

#[cfg(test)]
#[path = "../../../tests/unit/app/home/fit.rs"]
mod tests;
