//! What is left of Settings' "Updates" page: control names, which wait for usage counting. The developer overlay is `Fixed::Timings` now.
use crate::theme::{self, kit};
use eframe::egui;

fn testing(ui: &mut egui::Ui) {
    theme::section(ui, "For testing");
    kit::setting_row(ui, "Control names", "Every control's name over it; red outline: no name", |ui| {
        let mut on = crate::ui::usage::names_shown();
        if kit::switch(ui, &mut on, "", "Show control names").changed() {
            crate::ui::usage::toggle_names();
        }
    });
}
