//! Controls drawn by hand: a card, a swatch, a row of a list. Each gets a name here, so screen readers say it and it is
//! a control like any other. `name` is what it does ("Open Forest.png").
use egui::{Id, Rect, Response, Role, Sense, Ui, Vec2, WidgetInfo};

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

/// A control in a place that is already known: a tab of a header, the edge of a panel.
pub fn at(ui: &Ui, rect: Rect, id: Id, sense: Sense, name: &str) -> Response {
    let resp = ui.interact(rect, id, sense);
    say(ui, &resp, name);
    resp
}

/// [`at`] for one of several that can be the chosen one: a tab, an icon of a strip. It is clicked and dragged.
pub fn at_chosen(ui: &Ui, rect: Rect, id: Id, role: Role, name: &str, chosen: bool) -> Response {
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    resp.widget_info(|| WidgetInfo::selected(role, ui.is_enabled(), chosen, name));
    resp
}

/// A place that is typed in and draws its text itself: the code editor. `text` is what a screen reader reads out of it.
/// While it has the keyboard, no screen hears the keys.
pub fn text_at(ui: &Ui, rect: Rect, id: Id, name: &str, can_change: bool, text: &str) -> Response {
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    crate::keyboard::types_in(ui.ctx(), id);
    resp.widget_info(|| {
        let mut info = WidgetInfo::text_edit(ui.is_enabled() && can_change, text, text, "");
        info.label = Some(name.to_owned());
        info
    });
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
