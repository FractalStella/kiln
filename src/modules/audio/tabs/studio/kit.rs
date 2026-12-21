use crate::theme::{self, BACKGROUND, CONTROL, DANGER, DECORATION, DOCK, FIELD, SEPARATOR, SUCCESS, TEXT, TEXT_MUTED};
use eframe::egui::{self, Align, Align2, FontId, Layout, Rect, Sense, Stroke, StrokeKind, UiBuilder, pos2, vec2};

pub fn bar3(
    ui: &mut egui::Ui,
    id: &str,
    left: impl FnOnce(&mut egui::Ui),
    center: impl FnOnce(&mut egui::Ui),
    right: impl FnOnce(&mut egui::Ui),
) {
    egui::Panel::top(egui::Id::unique(id).with("kiln_bar3")).frame(theme::bar_card()).show(ui, |ui| {
        let h = 30.0;
        let row = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), h));
        let key = egui::Id::unique(id).with("bar3_cw");
        let mut l = ui.new_child(UiBuilder::new().max_rect(row).layout(Layout::left_to_right(Align::Center)));
        l.spacing_mut().item_spacing.x = 6.0;
        left(&mut l);
        let le = if l.min_rect().width() > 0.5 { l.min_rect().right() } else { row.left() };
        let mut r = ui.new_child(UiBuilder::new().max_rect(row).layout(Layout::right_to_left(Align::Center)));
        r.spacing_mut().item_spacing.x = 6.0;
        right(&mut r);
        let rs = if r.min_rect().width() > 0.5 { r.min_rect().left() } else { row.right() };
        let cw: f32 = ui.data(|d| d.get_temp(key)).unwrap_or(300.0);
        let (crect, total) = if rs - le - 32.0 >= cw {
            let x = (row.center().x - cw / 2.0).clamp(le + 16.0, rs - 16.0 - cw);
            (Rect::from_min_size(pos2(x, row.min.y), vec2(cw.max(10.0), h)), row)
        } else {
            let r2 = row.translate(vec2(0.0, h + 4.0));
            (Rect::from_min_size(pos2((r2.center().x - cw / 2.0).max(r2.left()), r2.min.y), vec2(cw.max(10.0), h)), row.union(r2))
        };
        let mut c = ui.new_child(UiBuilder::new().max_rect(crect).layout(Layout::left_to_right(Align::Center)));
        c.spacing_mut().item_spacing.x = 6.0;
        center(&mut c);
        let w = c.min_rect().width();
        if (w - cw).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(key, w));
            ui.ctx().request_repaint();
        }
        ui.allocate_rect(total, Sense::hover());
    });
}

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

pub fn icon_button(ui: &mut egui::Ui, tip: &str, draw: impl FnOnce(&egui::Painter, Rect, egui::Color32)) -> egui::Response {
    let (rect, resp) = crate::theme::kit::hand_drawn(ui, vec2(30.0, 28.0), Sense::click(), tip);
    let on = ui.is_enabled();
    let hot = resp.hovered() && on;
    if hot {
        ui.painter().rect_filled(rect, 6.0, CONTROL);
    }
    draw(
        ui.painter(),
        rect.shrink(8.0),
        if !on {
            TEXT_MUTED.gamma_multiply(0.6)
        } else if hot {
            crate::theme::TEXT
        } else {
            theme::TEXT_SECONDARY
        },
    );
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}
pub fn icon_toggle(ui: &mut egui::Ui, on: bool, tip: &str, draw: impl FnOnce(&egui::Painter, Rect, egui::Color32)) -> egui::Response {
    let (rect, resp) = crate::theme::kit::hand_drawn(ui, vec2(30.0, 28.0), Sense::click(), tip);
    let hot = resp.hovered() && ui.is_enabled();
    if on {
        ui.painter().rect_filled(rect, 6.0, theme::ACCENT.gamma_multiply(0.12));
        ui.painter().rect_stroke(rect, 6.0, Stroke::new(1.0, theme::ACCENT.gamma_multiply(0.45)), StrokeKind::Inside);
    } else if hot {
        ui.painter().rect_filled(rect, 6.0, CONTROL);
    }
    draw(
        ui.painter(),
        rect.shrink(8.0),
        if on {
            theme::ACCENT
        } else if hot {
            crate::theme::TEXT
        } else {
            theme::TEXT_SECONDARY
        },
    );
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}
pub fn draw_metronome(p: &egui::Painter, r: Rect, c: egui::Color32) {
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
pub fn draw_rewind(p: &egui::Painter, r: Rect, c: egui::Color32) {
    p.rect_filled(Rect::from_min_size(r.left_top(), vec2(2.0, r.height())), 0.0, c);
    p.add(egui::Shape::convex_polygon(
        vec![pos2(r.left() + 3.0, r.center().y), pos2(r.right(), r.top()), pos2(r.right(), r.bottom())],
        c,
        Stroke::NONE,
    ));
}

pub fn lcd(ui: &mut egui::Ui, main: &str, sub: &str, w: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 6.0, BACKGROUND);
    p.rect_stroke(rect, 6.0, Stroke::new(1.0, SEPARATOR), StrokeKind::Inside);
    if sub.is_empty() {
        // A pad readout, like a small display: heading size so the value reads at a glance.
        p.text(rect.center(), Align2::CENTER_CENTER, main, FontId::monospace(crate::theme::text::HEADING), DECORATION);
    } else {
        p.text(
            pos2(rect.center().x, rect.top() + 11.0),
            Align2::CENTER_CENTER,
            main,
            FontId::monospace(crate::theme::text::BODY),
            DECORATION,
        );
        p.text(
            pos2(rect.center().x, rect.bottom() - 7.0),
            Align2::CENTER_CENTER,
            sub,
            FontId::proportional(crate::theme::text::SMALL),
            TEXT_MUTED,
        );
    }
    resp
}

pub fn mini_meter(ui: &mut egui::Ui, peak: f32, w: f32) {
    let (rc, _) = ui.allocate_exact_size(vec2(w, 5.0), Sense::hover());
    ui.painter().rect_filled(rc, 1.0, FIELD);
    let fw = peak.clamp(0.0, 1.0).sqrt() * rc.width();
    ui.painter().rect_filled(Rect::from_min_size(rc.min, vec2(fw, rc.height())), 1.0, if peak > 0.98 { DANGER } else { SUCCESS });
}

pub fn toggle(ui: &mut egui::Ui, on: &mut bool, text: &str, tip: &str) -> egui::Response {
    let r = ui.add(crate::theme::kit::Button::selectable(*on, text).min_size(vec2(0.0, 28.0)));
    if r.clicked() {
        *on = !*on;
    }
    if tip.is_empty() { r } else { r.on_hover_text(tip) }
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
