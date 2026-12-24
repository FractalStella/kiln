//! Settings' "Panels and layout" page: how panels fit the window, and how sharp the scene view is.
use crate::theme::{self, kit};
use crate::ui::dock::adaptive::{self, Fit};
use eframe::egui;

pub(super) fn ui(ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    theme::section(ui, "Window layout");
    let mut fit = adaptive::fit(&ctx);
    kit::setting_row(ui, "Panels", fit.hint(), |ui| {
        let items: Vec<(Fit, &str, &str, &str)> = Fit::ALL.iter().map(|f| (*f, f.glyph(), f.name(), f.hint())).collect();
        if kit::segmented_even(ui, &mut fit, &items) {
            adaptive::set_fit(&ctx, fit);
        }
    });
    theme::section(ui, "Scene view");
    super::edit_look(ui, |ui, cfg| {
        kit::setting_row(ui, "Quality", "How sharp the 3D view is, against how fast it moves", |ui| {
            let items = [
                (0u8, "", "Fast", "Fewest pixels and softer while you move: best on slow computers"),
                (1u8, "", "Balanced", "Full detail, softer only while moving if your computer cannot keep up"),
                (2u8, "", "Sharp", "Every pixel, always, even while moving"),
            ];
            kit::segmented_even(ui, &mut cfg.view_quality, &items);
        });
    });
}
