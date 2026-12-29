// Buttons, sliders and numbers are in crates/controls/src/. What is left: place_button, icon_count_button and status_item go with
// Kiln's window (top bar, status bar); stretch_* and not_reworked_corner with the one screen that uses each.
use super::*;

/// A button of the top bar that opens a place: its name, then a mark `mark_w` wide that `draw` paints from the point it
/// is given. An empty `label` leaves the mark alone. `selected` while that place is open.
pub fn place_button(
    ui: &mut egui::Ui,
    label: &str,
    selected: bool,
    name: &str,
    mark_w: f32,
    draw: impl FnOnce(&egui::Painter, Pos2),
) -> egui::Response {
    let font = FontId::new(body(ui), semibold());
    let words = ui.painter().layout_no_wrap(label.to_string(), font, Color32::PLACEHOLDER);
    let words_w = if label.is_empty() { 0.0 } else { words.size().x + size::GAP_S };
    let area = vec2(size::GAP_M + words_w + mark_w + size::GAP_M, ROW_H);
    let (rect, resp) = super::kit::hand_drawn_selected(ui, area, egui::Sense::click(), name, selected);
    let state = look::State::of(&resp, selected);
    let p = ui.painter();
    look::control(p, rect, state);
    look::focus_ring(ui, &resp);
    let (x, y) = (rect.left() + size::GAP_M, rect.center().y);
    p.galley(pos2(x, y - words.size().y / 2.0), words, state.ink());
    draw(p, pos2(x + words_w, y));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// `place_button` whose mark is a state: an icon in its colour and, when `count` is above 0, that number (the top bar's
/// Git: the tip says the state in words).
pub fn icon_count_button(
    ui: &mut egui::Ui,
    label: &str,
    selected: bool,
    icon: &str,
    colour: Color32,
    count: usize,
    tip: &str,
) -> egui::Response {
    let font = FontId::new(body(ui), semibold());
    let number = (count > 0).then(|| ui.painter().layout_no_wrap(count.to_string(), font, colour));
    let mark_w = size::ICON + number.as_ref().map_or(0.0, |n| size::GAP_S + n.size().x);
    let resp = place_button(ui, label, selected, &format!("{label}: {tip}"), mark_w, |p, at| {
        glyph(p, icon, at + vec2(size::ICON / 2.0, 0.0), colour);
        if let Some(n) = number {
            p.galley(at + vec2(size::ICON + size::GAP_S, -n.size().y / 2.0), n, colour);
        }
    });
    resp.on_hover_text(tip)
}

/// A status-bar item: an icon in its role colour, then small text (counts of errors and warnings, the caret place).
pub fn status_item(ui: &mut egui::Ui, icon: &str, colour: Color32, text: &str) -> egui::Response {
    let font = FontId::proportional(crate::theme::text::SMALL);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, TEXT_SECONDARY);
    let w = size::ICON + size::GAP_S + galley.size().x;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, size::CONTROL), egui::Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    let p = ui.painter();
    glyph(p, icon, pos2(rect.left() + size::ICON / 2.0, rect.center().y), colour);
    p.galley(pos2(rect.left() + size::ICON + size::GAP_S, rect.center().y - galley.size().y / 2.0), galley, TEXT_SECONDARY);
    resp
}

/// A picture of how a Control stretches inside its parent: the outline is the parent, the filled part is the Control.
pub fn stretch_symbol(painter: &egui::Painter, rect: egui::Rect, preset: i64, colour: Color32) {
    let (w, h) = (rect.width(), rect.height());
    let band = 0.34;
    let part = match preset {
        9 => egui::Rect::from_min_size(rect.min, vec2(w * band, h)),
        10 => egui::Rect::from_min_size(rect.min, vec2(w, h * band)),
        11 => egui::Rect::from_min_size(pos2(rect.right() - w * band, rect.top()), vec2(w * band, h)),
        12 => egui::Rect::from_min_size(pos2(rect.left(), rect.bottom() - h * band), vec2(w, h * band)),
        13 => egui::Rect::from_center_size(rect.center(), vec2(w, h * band)),
        14 => egui::Rect::from_center_size(rect.center(), vec2(w * band, h)),
        _ => rect,
    };
    painter.rect_filled(part.shrink(1.0), 1.5, a(colour, 200));
    painter.rect_stroke(rect, 2.0, egui::Stroke::new(1.3, colour), egui::StrokeKind::Inside);
}

/// A button that shows a stretch preset as a picture; `picked` is the one in use.
pub fn stretch_button(ui: &mut egui::Ui, size: egui::Vec2, preset: i64, picked: bool, tip: &str) -> egui::Response {
    let (rect, resp) = super::kit::hand_drawn_selected(ui, size, egui::Sense::click(), tip, picked);
    let state = super::look::State::of(&resp, picked);
    super::look::control(ui.painter(), rect, state);
    stretch_symbol(ui.painter(), rect.shrink2(vec2(8.0, 4.0)), preset, state.ink());
    resp.on_hover_text(tip)
}

/// The red corner of a module or game package that is not reworked yet (`Module::reworked`, a package's
/// `"reworked"` in kiln_plugin.json), in the top-right corner of [param r].
pub fn not_reworked_corner(p: &egui::Painter, r: egui::Rect) {
    let size = 11.0;
    let tip = egui::pos2(r.right() - 3.0, r.top() + 3.0);
    p.add(egui::Shape::convex_polygon(vec![tip + egui::vec2(-size, 0.0), tip, tip + egui::vec2(0.0, size)], DANGER, egui::Stroke::NONE));
}

