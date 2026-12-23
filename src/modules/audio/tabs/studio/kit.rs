use crate::theme::{self, BACKGROUND, CONTROL, DANGER, DECORATION, DOCK, SEPARATOR, SUCCESS, TEXT, TEXT_MUTED};
use eframe::egui::{self, Align, Align2, FontId, Layout, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

pub fn record_button(ui: &mut egui::Ui, recording: bool, d: f32, tip: &str) -> egui::Response {
    let (rect, resp) = crate::theme::kit::hand_drawn(ui, vec2(d, d), Sense::click(), tip);
    let p = ui.painter();
    let c = rect.center();
    let on = ui.is_enabled();
    let hot = resp.hovered() && on;
    if recording {
        p.circle_filled(c, d / 2.0, if hot { DANGER.gamma_multiply(0.85) } else { DANGER });
        p.rect_filled(Rect::from_center_size(c, vec2(d * 0.3, d * 0.3)), d * 0.05, TEXT);
    } else {
        p.circle_filled(c, d / 2.0, if hot { CONTROL } else { DOCK });
        p.circle_stroke(c, d / 2.0 - 0.5, Stroke::new(1.0, SEPARATOR));
        p.circle_filled(c, d * 0.29, if on { DANGER } else { TEXT_MUTED });
    }
    if resp.has_focus() {
        p.circle_stroke(c, d / 2.0 + 1.5, Stroke::new(1.0, TEXT));
    }
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}

pub fn play_button(ui: &mut egui::Ui, playing: bool, d: f32, tip: &str) -> egui::Response {
    let (rect, resp) = crate::theme::kit::hand_drawn(ui, vec2(d, d), Sense::click(), tip);
    let p = ui.painter();
    let c = rect.center();
    let on = ui.is_enabled();
    let hot = resp.hovered() && on;
    p.circle_filled(c, d / 2.0, if hot { CONTROL } else { DOCK });
    p.circle_stroke(c, d / 2.0 - 0.5, Stroke::new(1.0, if playing { SUCCESS.gamma_multiply(0.7) } else { SEPARATOR }));
    let col = if !on {
        TEXT_MUTED
    } else if playing {
        SUCCESS
    } else {
        TEXT
    };
    let s = d * 0.2;
    if playing {
        p.rect_filled(Rect::from_center_size(c, vec2(s * 1.6, s * 1.6)), 2.0, col);
    } else {
        p.add(egui::Shape::convex_polygon(
            vec![pos2(c.x - s * 0.75, c.y - s), pos2(c.x + s * 1.05, c.y), pos2(c.x - s * 0.75, c.y + s)],
            col,
            Stroke::NONE,
        ));
    }
    if resp.has_focus() {
        p.circle_stroke(c, d / 2.0 + 1.5, Stroke::new(1.0, TEXT));
    }
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}

/// The room of a symbol drawn here, on an icon button.
const SYMBOL: egui::Vec2 = vec2(14.0, 12.0);

/// The symbols of the play row that have no glyph, for `theme::symbol_button`.
pub fn draw_metronome(p: &egui::Painter, at: egui::Pos2, c: egui::Color32) {
    let r = Rect::from_center_size(at, SYMBOL);
    let (b, t) = (r.bottom(), r.top());
    p.line(
        vec![
            pos2(r.left() + 1.0, b),
            pos2(r.center().x - 2.0, t),
            pos2(r.center().x + 2.0, t),
            pos2(r.right() - 1.0, b),
            pos2(r.left() + 1.0, b),
        ],
        Stroke::new(1.5, c),
    );
    p.line_segment([pos2(r.center().x, b - 3.0), pos2(r.right() + 1.0, t + 2.0)], Stroke::new(1.5, c));
}
pub fn draw_rewind(p: &egui::Painter, at: egui::Pos2, c: egui::Color32) {
    let r = Rect::from_center_size(at, SYMBOL);
    p.rect_filled(Rect::from_min_size(r.left_top(), vec2(2.0, r.height())), 0.0, c);
    p.add(egui::Shape::convex_polygon(
        vec![pos2(r.left() + 3.0, r.center().y), pos2(r.right(), r.top()), pos2(r.right(), r.bottom())],
        c,
        Stroke::NONE,
    ));
}

/// The width of a clock in a module bar: the time and one short fact beside it.
pub const LCD_W: f32 = 180.0;

pub fn lcd(ui: &mut egui::Ui, main: &str, sub: &str, w: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(w, crate::theme::size::CONTROL), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 6.0, BACKGROUND);
    p.rect_stroke(rect, 6.0, Stroke::new(1.0, SEPARATOR), StrokeKind::Inside);
    let inner = rect.shrink2(vec2(crate::theme::size::GAP_M, 0.0));
    let (at, align) = if sub.is_empty() { (inner.center(), Align2::CENTER_CENTER) } else { (inner.left_center(), Align2::LEFT_CENTER) };
    p.text(at, align, main, FontId::monospace(crate::theme::text::BODY), DECORATION);
    p.text(inner.right_center(), Align2::RIGHT_CENTER, sub, FontId::proportional(crate::theme::text::SMALL), TEXT_MUTED);
    resp
}

pub fn mini_meter(ui: &mut egui::Ui, peak: f32, w: f32) {
    let (rc, _) = ui.allocate_exact_size(vec2(w, 5.0), Sense::hover());
    ui.painter().rect_filled(rc, 1.0, crate::theme::BAR);
    let fw = peak.clamp(0.0, 1.0).sqrt() * rc.width();
    ui.painter().rect_filled(Rect::from_min_size(rc.min, vec2(fw, rc.height())), 1.0, if peak > 0.98 { DANGER } else { SUCCESS });
}

pub fn label_w(ui: &mut egui::Ui, w: f32, text: impl Into<egui::WidgetText>) -> egui::Response {
    ui.allocate_ui_with_layout(vec2(w, 20.0), Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_width(w);
        ui.add(egui::Label::new(text).truncate())
    })
    .inner
}

pub fn side_w(ui: &egui::Ui, frac: f32, lo: f32, hi: f32) -> f32 {
    (ui.available_width() * frac).clamp(lo, hi)
}
