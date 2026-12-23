use crate::theme::{self, size};
use eframe::egui::{self, Vec2, vec2};

/// One step of the zoom keys and buttons.
pub const ZOOM_STEP: f32 = 1.25;

/// What a zoom button asks for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Zoom {
    In,
    Out,
    Actual,
    Fit,
}

/// The zoom at the right end of a module bar: smaller, the percentage (a click gives 100%), larger, fit. Call it in the
/// bar's right slot, which is laid out from the end. `tips` are for `In`, `Out`, `Actual` and `Fit`, with their keys;
/// `on` is off while there is nothing to look at.
pub fn zoom_buttons(ui: &mut egui::Ui, zoom: f32, on: bool, tips: [&str; 4]) -> Option<Zoom> {
    let [larger, smaller, actual, fit] = tips;
    zoom_row(ui, on, [larger, smaller, fit], |ui| {
        // As wide as the longest value, so the buttons beside it stand still.
        let percent = theme::kit::Button::new(format!("{:.0}%", zoom * 100.0));
        let percent = percent.frame_when_inactive(false).min_size(vec2(size::NUMBER_W, 0.0));
        ui.add_enabled(on, percent).on_hover_text(actual).clicked().then_some(Zoom::Actual)
    })
}

/// `zoom_buttons` with a percentage of the module's own between smaller and larger, such as a field to type in. `tips`
/// are for `In`, `Out` and `Fit`.
pub fn zoom_row(ui: &mut egui::Ui, on: bool, tips: [&str; 3], percent: impl FnOnce(&mut egui::Ui) -> Option<Zoom>) -> Option<Zoom> {
    let [larger, smaller, fit] = tips;
    let mut want = None;
    if theme::icon_btn_if(ui, on, "fit", fit).clicked() {
        want = Some(Zoom::Fit);
    }
    if theme::icon_btn_if(ui, on, "plus", larger).clicked() {
        want = Some(Zoom::In);
    }
    want = percent(ui).or(want);
    if theme::icon_btn_if(ui, on, "minus", smaller).clicked() {
        want = Some(Zoom::Out);
    }
    want
}

pub fn zoom_about(pan: Vec2, anchor: Vec2, old: f32, new: f32) -> Vec2 {
    anchor - (anchor - pan) * (new / old)
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/canvas2d/zoom/tests.rs"]
mod tests;
