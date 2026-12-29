//! What keeps a control and its neighbours in place: widths that do not shrink, and frames drawn again before they show.
use egui::{Context, Event, Id, Ui};

/// The least width for the control that `key` stands for: `own`, or the width it once needed when that is more.
pub(crate) fn width(ui: &Ui, key: Id, own: f32) -> f32 {
    let was: f32 = ui.data(|d| d.get_temp(key)).unwrap_or(0.0);
    // Not past the room it has, or a narrowed panel would push it out.
    own.max(was.min(ui.available_width()))
}

/// Call it after the control is drawn. Only a control that its words made wider than `asked` is remembered: one that
/// fills its panel has to follow the panel.
pub(crate) fn keep(ui: &Ui, key: Id, drawn: f32, asked: f32) {
    if drawn > asked {
        ui.data_mut(|d| d.insert_temp(key, drawn));
    }
}

/// Has egui draw this frame again before it shows, now that a size is known; not when the frame carries more than
/// pointer moves. egui gives a frame's input only to its first drawing, so a click or a key would be lost.
pub(crate) fn draw_again(ctx: &Context, why: &'static str) {
    let loses = |event: &Event| !matches!(event, Event::PointerMoved(_) | Event::MouseMoved(_));
    if !ctx.input(|i| i.raw.events.iter().any(loses)) {
        ctx.request_discard(why);
    }
}
