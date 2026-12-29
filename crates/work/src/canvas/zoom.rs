//! The zoom of a canvas in the bar of its module.
use super::Canvas;
use egui::Ui;
use kiln_controls::Button;
use kiln_look::Icon;

/// How much one press of a button, or of its key, zooms.
pub const ZOOM_STEP: f32 = 1.25;

/// Room for "6400%", so the buttons beside it stand still.
const PERCENT: f32 = 52.0;

/// The shortcuts that the tooltips name; empty for none.
#[derive(Clone, Copy, Debug, Default)]
pub struct ZoomKeys<'a> {
    pub smaller: &'a str,
    pub larger: &'a str,
    pub actual: &'a str,
    pub fit: &'a str,
}

/// Smaller, the percentage (a click gives 100%), larger, fit: at the right end of the bar of every module with a canvas.
/// `on` is off while nothing is open.
pub fn zoom_buttons(ui: &mut Ui, canvas: &mut Canvas, on: bool, keys: ZoomKeys) {
    let zoom = canvas.zoom;
    let mut buttons = [
        (Button::icon(Icon::Minus, "Zoom out").keys(keys.smaller), 0),
        (Button::quiet(format!("{:.0}%", zoom * 100.0)).width(PERCENT).tip(actual(keys.actual)), 1),
        (Button::icon(Icon::Plus, "Zoom in").keys(keys.larger), 2),
        (Button::icon(Icon::Fit, "Show all").keys(keys.fit), 3),
    ];
    // The right end of a bar is laid out from the end.
    if ui.layout().prefer_right_to_left() {
        buttons.reverse();
    }
    for (button, which) in buttons {
        if button.on_if(on).why_off("Nothing is open").show(ui).clicked() {
            match which {
                0 => canvas.zoom_to(zoom / ZOOM_STEP),
                1 => canvas.zoom_to(1.0),
                2 => canvas.zoom_to(zoom * ZOOM_STEP),
                _ => canvas.fit(),
            }
        }
    }
}

fn actual(keys: &str) -> String {
    if keys.is_empty() { "Click for 100%".to_string() } else { format!("Click for 100% ({keys})") }
}
