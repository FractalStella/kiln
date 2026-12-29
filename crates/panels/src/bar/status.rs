//! The line of facts at the bottom of a module.
use egui::{Align, Color32, FontId, Frame, Label, Layout, Response, RichText, Role, Sense, Ui, UiBuilder, WidgetInfo, pos2, vec2};
use kiln_controls::tip;
use kiln_look::colours::{PANEL_HEADER, TEXT_MUTED, TEXT_SECONDARY};
use kiln_look::see_through;
use kiln_look::sizes::{CONTROL, STATUS, gap, text::SMALL};
use std::time::Duration;

/// A fact wider than this gives its room back when it gets shorter: a file name, not a number.
const HELD: f32 = 160.0;
/// How long a message shows, in seconds.
const SHOWN: f64 = 5.0;

/// The bottom line, always of the same height. Draw it before the panels: it goes from edge to edge. What does not fit is
/// cut at the end of `left`; `right` is laid out from the end.
pub fn status(ui: &mut Ui, id: &str, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui)) {
    let fill = see_through::fill(ui.ctx(), PANEL_HEADER);
    let panel = egui::Panel::bottom(ui.scope_id().with(("kiln_status", id))).exact_size(STATUS);
    panel.frame(Frame::NONE.fill(fill)).resizable(false).show_separator_line(false).show(ui, |ui| {
        let full = ui.max_rect();
        let line = full.shrink2(vec2(gap::M, 0.0));
        let part = |ui: &mut Ui, rect: egui::Rect, layout: Layout| {
            let mut part = ui.new_child(UiBuilder::new().max_rect(rect).layout(layout));
            part.set_clip_rect(rect.intersect(ui.clip_rect()));
            part.spacing_mut().item_spacing.x = gap::L;
            part
        };
        let mut end = part(ui, line, Layout::right_to_left(Align::Center));
        right(&mut end);
        let taken = end.min_rect();
        let room = if taken.width() > 0.0 { line.with_max_x((taken.left() - gap::L).max(line.left())) } else { line };
        left(&mut part(ui, room, Layout::left_to_right(Align::Center)));
        ui.advance_cursor_after_rect(full);
    });
}

/// One fact. `name` tells it from the others: its place does not get narrower, so what stands after it does not move while
/// its number changes.
pub fn fact(ui: &mut Ui, name: &str, words: &str) -> Response {
    fact_in(ui, name, words, TEXT_SECONDARY)
}

/// [`fact`] in a colour that means something: a warning, an error.
pub fn fact_in(ui: &mut Ui, name: &str, words: &str, ink: Color32) -> Response {
    let text = ui.painter().layout_no_wrap(words.to_string(), FontId::proportional(SMALL), ink);
    let key = ui.scope_id().with(("kiln_fact", name));
    let before: f32 = ui.data(|data| data.get_temp(key)).unwrap_or(0.0);
    let width = text.size().x.ceil().max(before);
    ui.data_mut(|data| data.insert_temp(key, width.min(HELD)));
    let (rect, resp) = ui.allocate_exact_size(vec2(width, CONTROL), Sense::hover());
    resp.widget_info(|| WidgetInfo::labeled(Role::Label, true, words));
    ui.painter().galley(pos2(rect.left(), rect.center().y - text.size().y / 2.0), text, ink);
    resp
}

/// What to do next in a tool that takes several steps. Cut to the room there is, and whole in its tooltip.
pub fn hint(ui: &mut Ui, words: &str) -> Response {
    let resp = ui.add(Label::new(RichText::new(words).size(SMALL).color(TEXT_MUTED)).truncate());
    tip::titled(resp, words, "")
}

/// What just happened, in a colour that means something. It goes after a few seconds; the same words said again do not
/// come back until others were there. Say no words when there is nothing.
pub fn message(ui: &mut Ui, words: &str, ink: Color32) {
    let key = ui.scope_id().with("kiln_message");
    let now = ui.input(|i| i.time);
    let (last, since): (String, f64) = ui.data(|data| data.get_temp(key)).unwrap_or_default();
    let since = if last == words { since } else { now };
    ui.data_mut(|data| data.insert_temp(key, (words.to_string(), since)));
    let left = SHOWN - (now - since);
    if !words.is_empty() && left > 0.0 {
        ui.ctx().request_repaint_after(Duration::from_secs_f64(left));
        let resp = ui.add(Label::new(RichText::new(words).size(SMALL).color(ink)).truncate());
        tip::titled(resp, words, "");
    }
}
