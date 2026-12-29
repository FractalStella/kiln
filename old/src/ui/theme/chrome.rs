// Keys are in crates/controls/src/keyboard.rs, a list with buttons under it in crates/controls/src/scroll.rs. What is left: the warm lines
// of the window go with Kiln's window, `scrollbar` with the timeline, `hairline` with the panels.
// Panels that let a picture through are in crates/look/src/see_through.rs.
use super::*;

pub(super) static HEAT_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn set_heat(on: bool) {
    HEAT_ON.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn heat_on() -> bool {
    HEAT_ON.load(std::sync::atomic::Ordering::Relaxed)
}

/// The user's backdrop pattern (app/backdrop.rs), drawn behind Home's page (docs/design.md, Background picture and pattern).
pub fn heat_lines(ui: &egui::Ui, rect: Rect, strength: f32) {
    if !heat_on() || rect.width() < 40.0 || rect.height() < 40.0 || strength <= 0.0 {
        return;
    }
    let (pattern, scale) = crate::backdrop::chosen();
    if let Some(lines) = crate::backdrop::shape(ui.ctx(), rect, &pattern, strength * scale) {
        ui.painter().with_clip_rect(rect.intersect(ui.clip_rect())).add(lines);
    }
}

/// A one pixel line across a panel body between two groups of rows (Clip Studio style rows).
pub fn hairline(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), BORDER_WIDTH), egui::Sense::hover());
    ui.painter().rect_filled(r, 0.0, SEPARATOR);
}

/// A scroll bar for a view that scrolls itself (the timeline), drawn like the ones egui draws for scroll areas: a track
/// and a handle, no arrows. `view` of `total` shows, from `pos`. Returns whether `pos` changed.
pub fn scrollbar(ui: &mut egui::Ui, id: &str, rect: Rect, vertical: bool, pos: &mut f32, view: f32, total: f32) -> bool {
    let max = (total - view).max(0.0);
    let before = *pos;
    *pos = pos.min(max).max(0.0);
    let len = if vertical { rect.height() } else { rect.width() };
    let style = ui.spacing().scroll;
    let frac = if total > 0.0 { (view / total).min(1.0) } else { 1.0 };
    let hl = (len * frac).max(style.handle_min_length).min(len);
    let room = len - hl;
    let at = if max > 0.0 { *pos / max * room } else { 0.0 };
    let handle = if vertical {
        Rect::from_min_size(pos2(rect.min.x, rect.min.y + at), vec2(rect.width(), hl))
    } else {
        Rect::from_min_size(pos2(rect.min.x + at, rect.min.y), vec2(hl, rect.height()))
    };
    let tr = ui.interact(rect, egui::Id::unique((id, "track")), egui::Sense::click_and_drag());
    if tr.dragged() && room > 0.0 {
        let d = if vertical { tr.drag_delta().y } else { tr.drag_delta().x };
        *pos = (*pos + d / room * max).min(max).max(0.0);
    } else if tr.clicked()
        && let Some(q) = tr.interact_pointer_pos()
    {
        let v = if vertical { q.y } else { q.x };
        let (lo, hi) = if vertical { (handle.min.y, handle.max.y) } else { (handle.min.x, handle.max.x) };
        if v < lo {
            *pos = (*pos - view).max(0.0);
        } else if v > hi {
            *pos = (*pos + view).min(max);
        }
    }
    let over_handle = tr.hovered() && ui.input(|i| i.pointer.latest_pos().is_some_and(|p| handle.contains(p)));
    let visuals = ui.visuals();
    let widget = if tr.is_pointer_button_down_on() {
        &visuals.widgets.active
    } else if over_handle {
        &visuals.widgets.hovered
    } else {
        &visuals.widgets.inactive
    };
    let ground = if tr.hovered() || tr.dragged() {
        style.interact_background_opacity
    } else if ui.ui_contains_pointer() {
        style.active_background_opacity
    } else {
        style.dormant_background_opacity
    };
    let p = ui.painter();
    p.rect_filled(rect, widget.corner_radius, visuals.extreme_bg_color.gamma_multiply(ground));
    p.rect_filled(handle, widget.corner_radius, widget.bg_fill);
    *pos != before
}

