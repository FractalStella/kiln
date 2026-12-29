//! Controls drawn by hand: a card, a swatch, a row of a list. Each gets a name here, so screen readers say it and it is
//! a control like any other. `name` is what it does ("Open Forest.png").
use egui::{Response, Role, Sense, Ui, Vec2, WidgetInfo};

/// Room for a control of this size; draw it in the `rect` of the answer.
pub fn area(ui: &mut Ui, size: Vec2, sense: Sense, name: &str) -> Response {
    let resp = ui.allocate_exact_size(size, sense).1;
    say(ui, &resp, name);
    resp
}

/// [`area`] for a row, a tab or a tile that can be the chosen one: screen readers say whether it is.
pub fn area_chosen(ui: &mut Ui, size: Vec2, sense: Sense, name: &str, chosen: bool) -> Response {
    let resp = ui.allocate_exact_size(size, sense).1;
    say_chosen(ui, &resp, name, chosen);
    resp
}

/// Names a control made with `ui.interact`.
pub fn say(ui: &Ui, resp: &Response, name: &str) {
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
}

/// [`say`] for one that can be the chosen one.
pub fn say_chosen(ui: &Ui, resp: &Response, name: &str, chosen: bool) {
    resp.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), chosen, name));
}
