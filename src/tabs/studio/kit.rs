//! Widgets shared by the sound workspaces (Audio: Record / Compose / Arrange, and Foley): a top bar with a centred transport, round
//! record / play buttons, an LCD-style time display and a level meter. Only the sound modules use them, so they live here, not in theme.rs.
use crate::theme::{self, BONE, BONE3, DANGER, GOLD, INK0, INK2, INK3, LINE, MOSS, WELL};
use eframe::egui::{self, pos2, vec2, Align, Align2, FontId, Layout, Rect, Sense, Stroke, StrokeKind, UiBuilder};

/// Top bar in three zones, like GarageBand's control bar: `left` (mode switch, song), `center` (the transport, centred in the window when
/// there is room) and `right` (laid out right-to-left: add the primary button first so it is right-most). When the centre does not fit
/// between the two sides it gets its own row underneath instead of overlapping them.
pub fn bar3(ui: &mut egui::Ui, id: &str, left: impl FnOnce(&mut egui::Ui), center: impl FnOnce(&mut egui::Ui), right: impl FnOnce(&mut egui::Ui)) {
    egui::Panel::top(egui::Id::unique(id).with("kiln_bar3")).frame(theme::bar_card()).show(ui, |ui| {
        let h = 30.0; let row = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), h)); let key = egui::Id::unique(id).with("bar3_cw");
        let mut l = ui.new_child(UiBuilder::new().max_rect(row).layout(Layout::left_to_right(Align::Center))); l.spacing_mut().item_spacing.x = 6.0; left(&mut l);
        let le = if l.min_rect().width() > 0.5 { l.min_rect().right() } else { row.left() };
        let mut r = ui.new_child(UiBuilder::new().max_rect(row).layout(Layout::right_to_left(Align::Center))); r.spacing_mut().item_spacing.x = 6.0; right(&mut r);
        let rs = if r.min_rect().width() > 0.5 { r.min_rect().left() } else { row.right() };
        let cw: f32 = ui.data(|d| d.get_temp(key)).unwrap_or(300.0);
        let (crect, total) = if rs - le - 32.0 >= cw { let x = (row.center().x - cw / 2.0).clamp(le + 16.0, rs - 16.0 - cw); (Rect::from_min_size(pos2(x, row.min.y), vec2(cw.max(10.0), h)), row) }
            else { let r2 = row.translate(vec2(0.0, h + 4.0)); (Rect::from_min_size(pos2((r2.center().x - cw / 2.0).max(r2.left()), r2.min.y), vec2(cw.max(10.0), h)), row.union(r2)) };
        let mut c = ui.new_child(UiBuilder::new().max_rect(crect).layout(Layout::left_to_right(Align::Center))); c.spacing_mut().item_spacing.x = 6.0; center(&mut c);
        let w = c.min_rect().width(); if (w - cw).abs() > 0.5 { ui.data_mut(|d| d.insert_temp(key, w)); ui.ctx().request_repaint(); }
        ui.allocate_rect(total, Sense::hover());
    });
}

/// Round record button: a red dot on a dark disc; while recording, a white stop square on red. `d` = diameter.
pub fn record_button(ui: &mut egui::Ui, recording: bool, d: f32, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(d, d), Sense::click()); let p = ui.painter(); let c = rect.center(); let on = ui.is_enabled(); let hot = resp.hovered() && on;
    if recording { p.circle_filled(c, d / 2.0, if hot { DANGER.gamma_multiply(0.85) } else { DANGER }); p.rect_filled(Rect::from_center_size(c, vec2(d * 0.3, d * 0.3)), d * 0.05, BONE); }
    else { p.circle_filled(c, d / 2.0, if hot { INK3 } else { INK2 }); p.circle_stroke(c, d / 2.0 - 0.5, Stroke::new(1.0, LINE)); p.circle_filled(c, d * 0.29, if on { DANGER } else { BONE3 }); }
    if resp.has_focus() { p.circle_stroke(c, d / 2.0 + 1.5, Stroke::new(1.0, BONE)); }
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}

/// Round play / stop button (`d` = diameter): a triangle, or a square while playing.
pub fn play_button(ui: &mut egui::Ui, playing: bool, d: f32, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(d, d), Sense::click()); let p = ui.painter(); let c = rect.center(); let on = ui.is_enabled(); let hot = resp.hovered() && on;
    p.circle_filled(c, d / 2.0, if hot { INK3 } else { INK2 }); p.circle_stroke(c, d / 2.0 - 0.5, Stroke::new(1.0, if playing { MOSS.gamma_multiply(0.7) } else { LINE }));
    let col = if !on { BONE3 } else if playing { MOSS } else { BONE }; let s = d * 0.2;
    if playing { p.rect_filled(Rect::from_center_size(c, vec2(s * 1.6, s * 1.6)), 2.0, col); }
    else { p.add(egui::Shape::convex_polygon(vec![pos2(c.x - s * 0.75, c.y - s), pos2(c.x + s * 1.05, c.y), pos2(c.x - s * 0.75, c.y + s)], col, Stroke::NONE)); }
    if resp.has_focus() { p.circle_stroke(c, d / 2.0 + 1.5, Stroke::new(1.0, BONE)); }
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}

/// Small square icon button drawn with a painter callback (prev / next, rewind ...). 28 px.
pub fn icon_button(ui: &mut egui::Ui, tip: &str, draw: impl FnOnce(&egui::Painter, Rect, egui::Color32)) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 28.0), Sense::click()); let on = ui.is_enabled(); let hot = resp.hovered() && on;
    if hot { ui.painter().rect_filled(rect, 6.0, INK3); }
    draw(ui.painter(), rect.shrink(8.0), if !on { BONE3.gamma_multiply(0.6) } else if hot { egui::Color32::WHITE } else { theme::BONE2 });
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}
/// Icon toggle: like `icon_button`, with the ember "on" look of `theme::tool_button`.
pub fn icon_toggle(ui: &mut egui::Ui, on: bool, tip: &str, draw: impl FnOnce(&egui::Painter, Rect, egui::Color32)) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 28.0), Sense::click()); let hot = resp.hovered() && ui.is_enabled();
    if on { ui.painter().rect_filled(rect, 6.0, theme::EMBER.gamma_multiply(0.12)); ui.painter().rect_stroke(rect, 6.0, Stroke::new(1.0, theme::EMBER.gamma_multiply(0.45)), StrokeKind::Inside); } else if hot { ui.painter().rect_filled(rect, 6.0, INK3); }
    draw(ui.painter(), rect.shrink(8.0), if on { theme::EMBER_HI } else if hot { egui::Color32::WHITE } else { theme::BONE2 });
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}
/// Metronome glyph: a trapezoid body with a swinging arm.
pub fn draw_metronome(p: &egui::Painter, r: Rect, c: egui::Color32) {
    let (b, t) = (r.bottom(), r.top()); p.line(vec![pos2(r.left() + 1.0, b), pos2(r.center().x - 2.0, t), pos2(r.center().x + 2.0, t), pos2(r.right() - 1.0, b), pos2(r.left() + 1.0, b)], Stroke::new(1.5, c));
    p.line_segment([pos2(r.center().x, b - 3.0), pos2(r.right() + 1.0, t + 2.0)], Stroke::new(1.5, c));
}
/// "Back to start" glyph: bar + left triangle.
pub fn draw_rewind(p: &egui::Painter, r: Rect, c: egui::Color32) { p.rect_filled(Rect::from_min_size(r.left_top(), vec2(2.0, r.height())), 0.0, c); p.add(egui::Shape::convex_polygon(vec![pos2(r.left() + 3.0, r.center().y), pos2(r.right(), r.top()), pos2(r.right(), r.bottom())], c, Stroke::NONE)); }
/// Previous (`dir` -1) / next (`dir` 1) glyph: a chevron.
pub fn draw_step(dir: f32) -> impl FnOnce(&egui::Painter, Rect, egui::Color32) {
    move |p, r, c| { let (a, b) = if dir < 0.0 { (r.right() - 3.0, r.left() + 3.0) } else { (r.left() + 3.0, r.right() - 3.0) }; p.line(vec![pos2(a, r.top()), pos2(b, r.center().y), pos2(a, r.bottom())], Stroke::new(2.0, c)); }
}

/// LCD-style display (GarageBand's centre display): `main` big in gold monospace, `sub` small under it.
pub fn lcd(ui: &mut egui::Ui, main: &str, sub: &str, w: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::hover()); let p = ui.painter();
    p.rect_filled(rect, 6.0, INK0); p.rect_stroke(rect, 6.0, Stroke::new(1.0, LINE), StrokeKind::Inside);
    if sub.is_empty() { p.text(rect.center(), Align2::CENTER_CENTER, main, FontId::monospace(15.0), GOLD); }
    else { p.text(pos2(rect.center().x, rect.top() + 11.0), Align2::CENTER_CENTER, main, FontId::monospace(14.0), GOLD); p.text(pos2(rect.center().x, rect.bottom() - 7.0), Align2::CENTER_CENTER, sub, FontId::proportional(9.0), BONE3); }
    resp
}

/// Thin horizontal level meter (0..1 linear peak, drawn on a square-root scale); red when clipping.
pub fn mini_meter(ui: &mut egui::Ui, peak: f32, w: f32) {
    let (rc, _) = ui.allocate_exact_size(vec2(w, 5.0), Sense::hover()); ui.painter().rect_filled(rc, 1.0, WELL);
    let fw = peak.clamp(0.0, 1.0).sqrt() * rc.width(); ui.painter().rect_filled(Rect::from_min_size(rc.min, vec2(fw, rc.height())), 1.0, if peak > 0.98 { DANGER } else { MOSS });
}

/// A text toggle the height of the bar buttons (Loop, Metronome, Effects ...).
pub fn toggle(ui: &mut egui::Ui, on: &mut bool, text: &str, tip: &str) -> egui::Response {
    let r = ui.add(egui::Button::selectable(*on, text).min_size(vec2(0.0, 28.0))); if r.clicked() { *on = !*on; }
    if tip.is_empty() { r } else { r.on_hover_text(tip) }
}

/// A label in a fixed-width, left-aligned column (form rows), truncated with … when too long.
pub fn label_w(ui: &mut egui::Ui, w: f32, text: impl Into<egui::WidgetText>) -> egui::Response {
    ui.allocate_ui_with_layout(vec2(w, 20.0), Layout::left_to_right(Align::Center), |ui| { ui.set_min_width(w); ui.add(egui::Label::new(text).truncate()) }).inner
}

/// Panel width relative to the window: `frac` of the available width, clamped.
pub fn side_w(ui: &egui::Ui, frac: f32, lo: f32, hi: f32) -> f32 { (ui.available_width() * frac).clamp(lo, hi) }
