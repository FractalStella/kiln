//! Controls whose words change keep the width of the longest they showed, so what stands beside them stays in place
//! (docs/design.md, rule 7).

use eframe::egui::{Id, Ui};

/// The least width for the control that `key` stands for: `own`, or the width it once needed when that is more.
pub(in crate::ui::theme) fn width(ui: &Ui, key: Id, own: f32) -> f32 {
    let was: f32 = ui.data(|d| d.get_temp(key)).unwrap_or(0.0);
    // Not past the room it has, or a narrowed panel would push it out.
    own.max(was.min(ui.available_width()))
}

/// Call it after the control is drawn. Only a control that its words made wider than `asked` is remembered: one that
/// fills its panel has to follow the panel.
pub(in crate::ui::theme) fn keep(ui: &Ui, key: Id, drawn: f32, asked: f32) {
    if drawn > asked {
        ui.data_mut(|d| d.insert_temp(key, drawn));
    }
}
