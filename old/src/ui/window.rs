// Windows are in crates/controls/src/window.rs. `StillPanel`, the same rule for a docked panel, goes with the panels.
use eframe::egui::{self, InnerResponse, Ui};

/// The size rule for docked panels: content never pushes the panel's edge, only the user's drag moves it. Every panel
/// with a size of its own is shown this way (or through `theme::fixed_panel`, which it is built on).
pub trait StillPanel {
    fn show_still<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R>;
}

impl StillPanel for egui::Panel {
    fn show_still<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        self.show(ui, |ui| theme::fixed_panel(ui, add))
    }
}
