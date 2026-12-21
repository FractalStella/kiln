use crate::modules::{Tab, TabCtx};
use crate::theme;
use eframe::egui;

/// Placeholder until the module is designed: shows what it will be for.
struct Translate;

pub fn new() -> Box<dyn Tab> {
    Box::new(Translate)
}

impl Tab for Translate {
    fn id(&self) -> &'static str {
        "translate"
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let rect = ui.available_rect_before_wrap();
        theme::empty_state(
            ui,
            rect,
            "Translate is coming",
            "Translate your game into many languages in one place. Until then, use Forge's Translations tab.",
            &[],
        );
    }
    fn revision(&self) -> Option<u64> {
        Some(0)
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        true
    }
}
