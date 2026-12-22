use super::*;
use crate::ui::window;

pub(super) static HEAT_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn set_heat(on: bool) {
    HEAT_ON.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn heat_on() -> bool {
    HEAT_ON.load(std::sync::atomic::Ordering::Relaxed)
}

static SEE_THROUGH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the background picture is drawn behind the chrome this frame (docs/design.md, Background picture and pattern).
pub fn see_through() -> bool {
    SEE_THROUGH.load(std::sync::atomic::Ordering::Relaxed)
}

/// A chrome surface (dock, header, gap): see-through by CHROME_ALPHA while the picture is behind it, exact otherwise.
pub fn chrome(c: Color32) -> Color32 {
    if see_through() { a(c, CHROME_ALPHA) } else { c }
}

/// The window's back: the backdrop already paints it, so it is clear while the picture shows.
pub fn back_fill() -> Color32 {
    if see_through() { Color32::TRANSPARENT } else { BACKGROUND }
}

/// Set once a frame by the shell, before any panel; keeps the panel fill in step.
pub fn set_see_through(ctx: &egui::Context, on: bool) {
    SEE_THROUGH.store(on, std::sync::atomic::Ordering::Relaxed);
    let fill = chrome(DOCK);
    if ctx.global_style().visuals.panel_fill != fill {
        ctx.all_styles_mut(|s| s.visuals.panel_fill = fill);
    }
}

// Draws the user's chosen backdrop pattern (app/backdrop.rs) behind `rect`; caching and repaint live there.
/// Heat lines drawn after the page (docs/design.md: decoration never slows the work): keep their place behind the
/// page with `heat_lines_later(ui)`, draw the page, then `fill`. Skipped on a late frame like `heat_lines`.
pub struct HeatSlot {
    painter: egui::Painter,
    slot: egui::layers::ShapeIdx,
}

pub fn heat_lines_later(ui: &egui::Ui) -> HeatSlot {
    let painter = ui.painter().clone();
    let slot = painter.add(egui::Shape::Noop);
    HeatSlot { painter, slot }
}

impl HeatSlot {
    pub fn fill(self, rect: Rect, strength: f32) {
        if !heat_on() || rect.width() < 40.0 || rect.height() < 40.0 || strength <= 0.0 {
            return;
        }
        let (pattern, scale) = crate::backdrop::chosen();
        if let Some(shape) = crate::backdrop::shape(self.painter.ctx(), rect, &pattern, strength * scale) {
            let clip = rect.intersect(self.painter.clip_rect());
            self.painter.with_clip_rect(clip).set(self.slot, shape);
        }
    }
}

pub fn heat_lines(ui: &egui::Ui, rect: Rect, strength: f32) {
    if !heat_on() || rect.width() < 40.0 || rect.height() < 40.0 || strength <= 0.0 {
        return;
    }
    let (pattern, scale) = crate::backdrop::chosen();
    crate::backdrop::paint(&ui.painter().with_clip_rect(rect.intersect(ui.clip_rect())), ui.ctx(), rect, &pattern, strength * scale);
}

pub fn list_keys(ctx: &egui::Context) -> (bool, bool) {
    if ctx.text_edit_focused() || egui::Popup::is_any_open(ctx) {
        return (false, false);
    }
    ctx.input_mut(|i| (i.consume_key(egui::Modifiers::NONE, egui::Key::Delete), i.consume_key(egui::Modifiers::NONE, egui::Key::F2)))
}

pub fn esc(ctx: &egui::Context) -> bool {
    if ctx.text_edit_focused() || egui::Popup::is_any_open(ctx) {
        return false;
    }
    ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
}

pub fn rename_key(ctx: &egui::Context) -> bool {
    if ctx.text_edit_focused() || egui::Popup::is_any_open(ctx) {
        return false;
    }
    ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F2))
}

pub fn delete_here(ui: &egui::Ui) -> bool {
    if ui.ctx().text_edit_focused() || egui::Popup::is_any_open(ui.ctx()) || !ui.rect_contains_pointer(ui.max_rect()) {
        return false;
    }
    ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Delete))
}

pub fn delete_twice(ui: &egui::Ui, what: &str, name: &str) -> bool {
    if !delete_here(ui) {
        return false;
    }
    let id = egui::Id::unique(("delete_twice", what.to_string()));
    let now = ui.input(|i| i.time);
    let before: Option<(String, f64)> = ui.data(|d| d.get_temp(id));
    if before.is_some_and(|(n, at)| n == name && now - at < 4.0) {
        ui.data_mut(|d| d.remove_temp::<(String, f64)>(id));
        return true;
    }
    ui.data_mut(|d| d.insert_temp(id, (name.to_string(), now)));
    crate::modules::notify(crate::modules::Level::Info, format!("Press Delete again to delete “{name}”"));
    false
}

pub fn focus_field(ctx: &egui::Context, id: &str) {
    ctx.memory_mut(|m| m.request_focus(egui::Id::unique(id)));
}

pub fn dialog_look(ui: &mut egui::Ui) {
    window_heat(ui);
    spacing_rules(ui.style_mut());
    ui.add_space(2.0);
}

/// A small question or settings window: centred, not collapsible, `width` wide. Every Paint dialog starts from this
/// frame, so they match (critique part 3); the body adds its fields and the footer buttons. Only the width is set: a
/// fixed height of 0 left scroll areas inside (New canvas size list) only the first rows tall.
pub fn dialog_window(title: impl Into<egui::WidgetText>, width: f32) -> crate::ui::window::Window<'static> {
    window::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .min_width(width)
        .max_width(width)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
}

/// A one pixel line across a panel body between two groups of rows (Clip Studio style rows).
pub fn hairline(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), BORDER_WIDTH), egui::Sense::hover());
    ui.painter().rect_filled(r, 0.0, SEPARATOR);
}

pub fn window_heat(ui: &egui::Ui) {
    let r = ui.max_rect().expand(ui.spacing().window_margin.leftf());
    heat_lines(ui, r, 0.35);
}

pub fn brick_motif(p: &Painter, rect: Rect, col: Color32) {
    let (bw, bh) = ((rect.width() - 2.0) / 2.5, (rect.height() - 1.0) / 2.0);
    let clip = p.with_clip_rect(rect.intersect(p.clip_rect()));
    for (row, xs) in [(0.0f32, [0.0f32, 1.0, 2.0]), (1.0, [-0.5, 0.5, 1.5])] {
        for k in xs {
            let x = rect.min.x + k * (bw + 1.0);
            let y = rect.min.y + row * (bh + 1.0);
            clip.rect_filled(
                Rect::from_min_size(pos2(x, y), vec2(bw, bh)),
                1.0,
                if row == 0.0 { col } else { a(col, (col.a() as f32 * 0.7) as u8) },
            );
        }
    }
}

pub fn scrollbar(ui: &mut egui::Ui, id: &str, rect: Rect, vertical: bool, pos: &mut f32, view: f32, total: f32) -> bool {
    let max = (total - view).max(0.0);
    let before = *pos;
    *pos = pos.clamp(0.0, max);
    let p = ui.painter().with_clip_rect(rect.expand(1.0));
    let a = 12.0_f32.min(if vertical { rect.height() } else { rect.width() } / 4.0);
    let (b0, b1, track) = if vertical {
        (
            Rect::from_min_size(rect.min, vec2(rect.width(), a)),
            Rect::from_min_max(pos2(rect.min.x, rect.max.y - a), rect.max),
            Rect::from_min_max(pos2(rect.min.x, rect.min.y + a + 1.0), pos2(rect.max.x, rect.max.y - a - 1.0)),
        )
    } else {
        (
            Rect::from_min_size(rect.min, vec2(a, rect.height())),
            Rect::from_min_max(pos2(rect.max.x - a, rect.min.y), rect.max),
            Rect::from_min_max(pos2(rect.min.x + a + 1.0, rect.min.y), pos2(rect.max.x - a - 1.0, rect.max.y)),
        )
    };
    p.rect_filled(track, 4.0, BACKGROUND);
    p.rect_stroke(track, 4.0, Stroke::new(1.0, SEPARATOR), egui::StrokeKind::Inside);
    let step = (view * 0.15).max(max / 200.0).max(1e-4);
    for (k, b) in [b0, b1].into_iter().enumerate() {
        let r = ui.interact(b, egui::Id::unique((id, "arrow", k)), egui::Sense::click_and_drag());
        let hot = r.hovered() || r.is_pointer_button_down_on();
        if r.is_pointer_button_down_on() {
            *pos = (*pos + if k == 0 { -step * 0.25 } else { step * 0.25 }).clamp(0.0, max);
            ui.ctx().request_repaint();
        }
        let c = b.center();
        let s = a * 0.28;
        let col = if max <= 0.0 {
            TEXT_MUTED.gamma_multiply(0.4)
        } else if hot {
            ACCENT
        } else {
            TEXT_SECONDARY
        };
        let pts = match (vertical, k) {
            (true, 0) => [c + vec2(-s, s * 0.6), c + vec2(s, s * 0.6), c + vec2(0.0, -s * 0.7)],
            (true, _) => [c + vec2(-s, -s * 0.6), c + vec2(s, -s * 0.6), c + vec2(0.0, s * 0.7)],
            (false, 0) => [c + vec2(s * 0.6, -s), c + vec2(s * 0.6, s), c + vec2(-s * 0.7, 0.0)],
            _ => [c + vec2(-s * 0.6, -s), c + vec2(-s * 0.6, s), c + vec2(s * 0.7, 0.0)],
        };
        p.add(egui::Shape::convex_polygon(pts.to_vec(), col, Stroke::NONE));
        r.on_hover_text(if k == 0 { "Scroll back" } else { "Scroll on" });
    }
    let len = if vertical { track.height() } else { track.width() };
    if len < 8.0 {
        return *pos != before;
    }
    let frac = if total > 0.0 { (view / total).clamp(0.05, 1.0) } else { 1.0 };
    let hl = (len * frac).max(20.0).min(len);
    let room = len - hl;
    let at = if max > 0.0 { *pos / max * room } else { 0.0 };
    let handle = if vertical {
        Rect::from_min_size(pos2(track.min.x + 2.0, track.min.y + at), vec2(track.width() - 4.0, hl))
    } else {
        Rect::from_min_size(pos2(track.min.x + at, track.min.y + 2.0), vec2(hl, track.height() - 4.0))
    };
    let tr = ui.interact(track, egui::Id::unique((id, "track")), egui::Sense::click_and_drag());
    if tr.dragged() && room > 0.0 {
        let d = if vertical { tr.drag_delta().y } else { tr.drag_delta().x };
        *pos = (*pos + d / room * max).clamp(0.0, max);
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
    let hot = tr.hovered() || tr.dragged();
    if max > 0.0 {
        p.rect_filled(
            handle,
            3.0,
            if tr.dragged() {
                ACCENT
            } else if hot {
                TEXT_MUTED
            } else {
                crate::theme::a(TEXT_MUTED, 110)
            },
        );
        p.rect_stroke(handle, 3.0, Stroke::new(1.0, crate::theme::a(TEXT, if hot { 50 } else { 22 })), egui::StrokeKind::Inside);
    }
    *pos != before
}

pub fn scroll_list<R>(ui: &mut egui::Ui, id: &str, max_h: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let key = egui::Id::unique(("scroll_list_want", id));
    let mut sa = egui::ScrollArea::vertical()
        .id_salt(id)
        .max_height((max_h - 32.0).max(40.0))
        .auto_shrink([false, true])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible);
    if let Some(w) = ui.data_mut(|d| d.remove_temp::<f32>(key)) {
        sa = sa.vertical_scroll_offset(w);
    }
    let out = sa.show(ui, add);
    let (off, maxo) = (out.state.clamped_offset().y, (out.content_size.y - out.inner_rect.height()).max(0.0));
    if maxo > 1.0 {
        let page = out.inner_rect.height() * 0.8;
        let mut want = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let b = |ui: &mut egui::Ui, t: &str, tip: &str, en: bool| {
                ui.add_enabled(
                    en,
                    crate::theme::kit::Button::new(egui::RichText::new(t).size(crate::theme::text::SMALL)).min_size(vec2(26.0, 18.0)),
                )
                .on_disabled_hover_text(if t == "⇑" || t == "▲" { "Already at the top" } else { "Already at the end" })
                .on_hover_text(tip)
                .clicked()
            };
            if b(ui, "⇑", "To the top", off > 0.5) {
                want = Some(0.0);
            }
            if b(ui, "▲", "Scroll up", off > 0.5) {
                want = Some((off - page).max(0.0));
            }
            if b(ui, "▼", "Scroll down", off < maxo - 0.5) {
                want = Some((off + page).min(maxo));
            }
            if b(ui, "⤓", "To the end", off < maxo - 0.5) {
                want = Some(maxo);
            }
            ui.label(egui::RichText::new(format!("{:.0}%", off / maxo * 100.0)).size(crate::theme::text::SMALL).color(TEXT_MUTED));
        });
        if let Some(w) = want {
            ui.data_mut(|d| d.insert_temp(key, w));
            ui.ctx().request_repaint();
        }
    }
    out.inner
}
