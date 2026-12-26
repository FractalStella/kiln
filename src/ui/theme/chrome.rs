use super::*;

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

/// The user's backdrop pattern (app/backdrop.rs) in Home's empty areas, never behind text or work (docs/design.md).
/// Drawn after the page, which only then knows where it is empty: keep its place behind the page with
/// `heat_lines_later(ui)`, draw the page, then `fill`.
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
    /// `solids` are the parts of `rect` that hold content.
    pub fn fill(self, rect: Rect, strength: f32, solids: &[Rect]) {
        if !heat_on() || rect.width() < 40.0 || rect.height() < 40.0 || strength <= 0.0 {
            return;
        }
        let (pattern, scale) = crate::backdrop::chosen();
        if let Some(egui::Shape::Mesh(whole)) = crate::backdrop::shape(self.painter.ctx(), rect, &pattern, strength * scale) {
            let clip = rect.intersect(self.painter.clip_rect());
            self.painter.with_clip_rect(clip).set(self.slot, egui::Shape::Mesh(crate::wallpaper::cut_cached(&whole, solids)));
        }
    }
}

/// A text field or a menu has the keys, or had them when this frame began. An open dialog takes them out of the input
/// (`ui::dialog::keys`). Ask this before a key of a screen: Tab, Enter and Esc in a field take the focus from it first, so
/// `text_edit_focused` alone gives them to the screen as well.
pub fn keys_taken(ctx: &egui::Context) -> bool {
    crate::ui::dialog::keys::were_taken(ctx) || ctx.text_edit_focused() || egui::Popup::is_any_open(ctx)
}

pub fn list_keys(ctx: &egui::Context) -> (bool, bool) {
    if keys_taken(ctx) {
        return (false, false);
    }
    ctx.input_mut(|i| (i.consume_key(egui::Modifiers::NONE, egui::Key::Delete), i.consume_key(egui::Modifiers::NONE, egui::Key::F2)))
}

/// Esc for a canvas or a panel: false when it only left a text field or closed a menu.
pub fn esc(ctx: &egui::Context) -> bool {
    esc_heard(ctx) && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
}

/// The same, but the key stays for what is drawn later, such as a panel being dragged or a window that Esc closes.
pub fn esc_heard(ctx: &egui::Context) -> bool {
    !keys_taken(ctx) && esc_pressed(ctx)
}

pub fn rename_key(ctx: &egui::Context) -> bool {
    if keys_taken(ctx) {
        return false;
    }
    ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F2))
}

pub fn delete_here(ui: &egui::Ui) -> bool {
    if keys_taken(ui.ctx()) || !ui.rect_contains_pointer(ui.max_rect()) {
        return false;
    }
    ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Delete))
}

pub fn focus_field(ctx: &egui::Context, id: &str) {
    ctx.memory_mut(|m| m.request_focus(egui::Id::unique(id)));
}

pub fn dialog_look(ui: &mut egui::Ui) {
    spacing_rules(ui.style_mut());
    ui.add_space(2.0);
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

pub fn scroll_list<R>(ui: &mut egui::Ui, id: &str, max_h: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let key = egui::Id::unique(("scroll_list_want", id));
    let mut sa = egui::ScrollArea::vertical().id_salt(id).max_height((max_h - 32.0).max(40.0)).auto_shrink([false, true]);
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
            let b = |ui: &mut egui::Ui, id: &str, tip: &str, en: bool| {
                let end = if matches!(id, "top" | "up") { "Already at the top" } else { "Already at the end" };
                icon_btn_if(ui, en, id, tip).on_disabled_hover_text(end).clicked()
            };
            if b(ui, "top", "To the top", off > 0.5) {
                want = Some(0.0);
            }
            if b(ui, "up", "Scroll up", off > 0.5) {
                want = Some((off - page).max(0.0));
            }
            if b(ui, "down", "Scroll down", off < maxo - 0.5) {
                want = Some((off + page).min(maxo));
            }
            if b(ui, "bottom", "To the end", off < maxo - 0.5) {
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
