//! Settings' "Panels and layout" page: how panels fit the window, and how sharp the scene view is.
use crate::theme::{self, kit};
use crate::ui::dock::adaptive::{self, Fit};
use eframe::egui::{self, RichText};

pub(super) fn ui(ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    theme::section(ui, "Window layout");
    let mut fit = adaptive::fit(&ctx);
    kit::form_row(ui, "Panels", "How the panels of every module fit the window", |ui| {
        let items: Vec<(Fit, &str, &str, &str)> = Fit::ALL.iter().map(|f| (*f, f.glyph(), f.name(), f.hint())).collect();
        if theme::segmented_icons(ui, &mut fit, &items) {
            adaptive::set_fit(&ctx, fit);
        }
    });
    ui.add(egui::Label::new(RichText::new(fit.hint()).color(theme::TEXT_MUTED)).wrap());
    theme::section(ui, "Scene view");
    super::edit_look(ui, |ui, cfg| {
        kit::form_row(ui, "Quality", "How sharp the 3D view is, against how fast it moves", |ui| {
            theme::segmented(
                ui,
                &mut cfg.view_quality,
                &[
                    (0u8, "Fast", "Fewest pixels and softer while you move: best on slow computers"),
                    (1u8, "Balanced", "Full detail, softer only while moving if your computer cannot keep up"),
                    (2u8, "Sharp", "Every pixel, always, even while moving"),
                ],
            );
        });
    });
}
