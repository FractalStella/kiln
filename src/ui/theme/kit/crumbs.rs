//! Where one is, from the outermost place in, each a click away.
use super::Button;
use crate::theme::{TEXT, TEXT_MUTED, TEXT_SECONDARY, text};

/// The `names` of the places in a row; `each` gets what happened to the one at its place in the list.
pub fn crumbs(ui: &mut egui::Ui, names: &[&str], mut each: impl FnMut(&egui::Ui, usize, &egui::Response)) {
    ui.spacing_mut().item_spacing.x = crate::theme::size::GAP_S;
    for (n, name) in names.iter().enumerate() {
        if n > 0 {
            ui.label(egui::RichText::new("›").color(TEXT_MUTED));
        }
        let ink = if n + 1 == names.len() { TEXT } else { TEXT_SECONDARY };
        let resp = ui.add(Button::new(egui::RichText::new(*name).color(ink).size(text::BODY)).frame(false));
        each(ui, n, &resp);
    }
}
