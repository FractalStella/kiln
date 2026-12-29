// How rows, tiles and controls look in each state is in crates/look/src/states.rs, egui's own look in style.rs beside it.
// What is left goes to controls/.
use super::*;

/// Runs `add` with the colour of selected text. egui has one setting for chosen rows, selected text and the filled part
/// of a slider; the theme gives it to the rows, so fields and sliders are drawn through this.
pub fn with_text_selection<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let rows = std::mem::replace(&mut ui.visuals_mut().selection.bg_fill, TEXT_SELECTION);
    let out = add(ui);
    ui.visuals_mut().selection.bg_fill = rows;
    out
}

/// A progress bar, `done` from 0 to 1, with a fill that shows on every surface and still carries a label.
pub fn progress(done: f32) -> egui::ProgressBar {
    egui::ProgressBar::new(done).fill(TEXT_SELECTION)
}
