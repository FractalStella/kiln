// Drawing helpers for Home's tiles, cards and headings.
use super::*;

pub(super) fn group_colour(g: &str) -> Color32 {
    suite::MODULES.iter().find(|m| m.group == g).map_or(theme::ACCENT, |m| hearth::glaze(m.id))
}

pub(super) fn float_card(p: &Painter, r: Rect) {
    p.add(Shadow { offset: [0, 6], blur: 20, spread: 0, color: theme::a(theme::BACKGROUND, 90) }.as_shape(r, 12));
    p.rect_filled(r, 12.0, theme::SURFACE_SUNKEN);
    p.rect_stroke(r, 12.0, Stroke::new(1.0, theme::a(theme::TEXT, 16)), egui::StrokeKind::Inside);
}
pub(super) fn mark_well(p: &Painter, r: Rect, m: &suite::Module) {
    let g = hearth::glaze(m.id);
    p.rect_filled(r, 8.0, theme::BACKGROUND);
    p.rect_filled(r, 8.0, Color32::from_rgba_unmultiplied(g.r(), g.g(), g.b(), 20));
    p.line_segment([r.left_top() + vec2(6.0, 0.5), r.right_top() + vec2(-6.0, 0.5)], Stroke::new(1.0, theme::a(theme::BACKGROUND, 160)));
    p.line_segment([r.left_bottom() + vec2(6.0, -0.5), r.right_bottom() + vec2(-6.0, -0.5)], Stroke::new(1.0, theme::a(theme::TEXT, 12)));
    hearth::mark(p, m.id, r.center(), r.height() / 36.0 * 0.66, g);
}
pub(super) fn project_card(p: &Painter, r: Rect, m: &suite::Module, words: &str, hot: bool) {
    let g = hearth::glaze(m.id);
    p.rect_filled(r, 9.0, theme::SURFACE);
    p.rect_filled(r, 9.0, g.gamma_multiply(if hot { 0.22 } else { 0.13 }));
    p.rect_stroke(r, 9.0, Stroke::new(1.5, g.gamma_multiply(if hot { 1.0 } else { 0.75 })), egui::StrokeKind::Inside);
    let well = Rect::from_min_size(pos2(r.left() + 11.0, r.center().y - 18.0), vec2(36.0, 36.0));
    mark_well(p, well, m);
    let tx = well.right() + 12.0;
    let room = r.right() - tx - 10.0;
    theme::text_fit(
        p,
        pos2(tx, r.center().y - 10.0),
        egui::Align2::LEFT_CENTER,
        m.title,
        egui::FontId::new(crate::theme::text::HEADING, theme::semibold()),
        theme::TEXT,
        room,
        true,
    );
    theme::text_fit(
        p,
        pos2(tx, r.center().y + 11.0),
        egui::Align2::LEFT_CENTER,
        words,
        egui::FontId::proportional(crate::theme::text::BODY),
        theme::TEXT_SECONDARY,
        room,
        false,
    );
}
pub(super) fn heading(ui: &mut egui::Ui, p: &Painter, w: f32, title: &str, hint: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(w, 20.0), egui::Sense::hover());
    let t = p.text(
        pos2(r.left() + 2.0, r.center().y),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::new(crate::theme::text::BODY, theme::logo_font()),
        theme::ACCENT,
    );
    if !hint.is_empty() {
        theme::text_fit(
            p,
            pos2(t.right() + 12.0, r.center().y),
            egui::Align2::LEFT_CENTER,
            hint,
            egui::FontId::proportional(crate::theme::text::BODY),
            theme::TEXT_MUTED,
            r.right() - t.right() - 14.0,
            false,
        );
    }
    ui.add_space(6.0);
}
pub(super) fn brick_face(p: &Painter, r: Rect, hot: bool, down: bool, lit: bool) {
    p.rect_filled(
        r,
        8.0,
        if down {
            theme::SURFACE
        } else if hot || lit {
            theme::SURFACE_RAISED
        } else {
            theme::SURFACE
        },
    );
    p.line_segment(
        [r.left_top() + vec2(8.0, 0.5), r.right_top() + vec2(-8.0, 0.5)],
        Stroke::new(1.0, theme::a(theme::TEXT, if down { 6 } else { 18 })),
    );
    p.line_segment(
        [r.left_bottom() + vec2(8.0, -0.5), r.right_bottom() + vec2(-8.0, -0.5)],
        Stroke::new(1.0, theme::a(theme::BACKGROUND, 150)),
    );
    p.rect_stroke(
        r,
        8.0,
        if hot || lit { Stroke::new(1.5, crate::theme::a(crate::theme::ACCENT, 190)) } else { Stroke::new(1.0, theme::a(theme::TEXT, 14)) },
        egui::StrokeKind::Inside,
    );
}
pub(super) fn shelf_row(p: &Painter, r: Rect, m: &suite::Module, hot: bool, down: bool, lit: bool) {
    brick_face(p, r, hot, down, lit);
    let well = Rect::from_min_size(pos2(r.left() + 5.0, r.center().y - 14.0), vec2(28.0, 28.0));
    mark_well(p, well, m);
    theme::text_fit(
        p,
        pos2(well.right() + 10.0, r.center().y),
        egui::Align2::LEFT_CENTER,
        m.title,
        egui::FontId::new(crate::theme::text::BODY, theme::medium()),
        if hot || lit { theme::TEXT } else { theme::TEXT_SECONDARY },
        r.right() - well.right() - 16.0,
        false,
    );
}
pub(super) fn pin_tile(p: &Painter, r: Rect, m: &suite::Module, k: usize, hot: bool, down: bool) {
    p.add(Shadow { offset: [0, 3], blur: 10, spread: 0, color: theme::a(theme::BACKGROUND, if hot { 120 } else { 90 }) }.as_shape(r, 9));
    brick_face(p, r, hot, down, false);
    let g = hearth::glaze(m.id);
    p.rect_filled(Rect::from_min_size(pos2(r.left() + 9.0, r.bottom() - 3.5), vec2(r.width() - 18.0, 3.5)), 2.0, g);
    mark_well(p, Rect::from_center_size(pos2(r.center().x, r.top() + 36.0), vec2(46.0, 46.0)), m);
    theme::text_fit(
        p,
        pos2(r.center().x, r.bottom() - 19.0),
        egui::Align2::CENTER_CENTER,
        m.title,
        egui::FontId::new(crate::theme::text::HEADING, theme::medium()),
        if hot { theme::TEXT } else { theme::TEXT_SECONDARY },
        r.width() - 12.0,
        false,
    );
    if r.width() >= 80.0 {
        p.text(
            r.right_top() + vec2(-9.0, 7.0),
            egui::Align2::RIGHT_TOP,
            (k + 1).to_string(),
            egui::FontId::proportional(crate::theme::text::SMALL),
            theme::TEXT_MUTED,
        );
    }
}
pub(super) fn slot(p: &Painter, r: Rect, hot: bool, label: &str) {
    p.rect_filled(r, 8.0, theme::a(theme::BACKGROUND, 210));
    p.line_segment([r.left_top() + vec2(8.0, 0.5), r.right_top() + vec2(-8.0, 0.5)], Stroke::new(1.0, theme::a(theme::BACKGROUND, 200)));
    p.rect_stroke(
        r,
        8.0,
        Stroke::new(1.0, if hot { crate::theme::a(crate::theme::ACCENT, 170) } else { theme::BORDER }),
        egui::StrokeKind::Inside,
    );
    let col = if hot { theme::ACCENT } else { theme::TEXT_SECONDARY };
    let g = p.layout_no_wrap(label.to_string(), egui::FontId::new(crate::theme::text::BODY, theme::medium()), col);
    let x = r.center().x - (g.size().x + 22.0) * 0.5;
    theme::glyph(p, "plus", pos2(x + 7.0, r.center().y), col);
    p.galley(pos2(x + 22.0, r.center().y - g.size().y * 0.5), g, col);
}
