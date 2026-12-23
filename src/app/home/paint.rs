// Drawing helpers for Home's tiles, cards and headings.
use super::*;

pub(super) fn group_colour(g: &str) -> Color32 {
    suite::group(g).map_or(theme::ACCENT, |g| g.colour)
}

pub(super) fn mark_well(p: &Painter, r: Rect, m: &suite::Module) {
    let g = hearth::glaze(m.id);
    p.rect_filled(r, 8.0, theme::BACKGROUND);
    p.rect_filled(r, 8.0, theme::a(g, 20));
    p.line_segment([r.left_top() + vec2(6.0, 0.5), r.right_top() + vec2(-6.0, 0.5)], Stroke::new(1.0, theme::a(theme::SHADOW, 160)));
    p.line_segment([r.left_bottom() + vec2(6.0, -0.5), r.right_bottom() + vec2(-6.0, -0.5)], Stroke::new(1.0, theme::a(theme::TEXT, 12)));
    hearth::mark(p, m.id, r.center(), r.height() / 36.0 * 0.66, g);
}
pub(super) fn heading(ui: &mut egui::Ui, p: &Painter, w: f32, title: &str, hint: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(w, 20.0), egui::Sense::hover());
    let t = p.text(
        pos2(r.left() + 2.0, r.center().y),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::new(crate::theme::text::BODY, theme::logo_font()),
        theme::TEXT,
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
            theme::DOCK
        } else if hot || lit {
            theme::CONTROL
        } else {
            theme::DOCK
        },
    );
    p.line_segment(
        [r.left_top() + vec2(8.0, 0.5), r.right_top() + vec2(-8.0, 0.5)],
        Stroke::new(1.0, theme::a(theme::TEXT, if down { 6 } else { 18 })),
    );
    p.line_segment(
        [r.left_bottom() + vec2(8.0, -0.5), r.right_bottom() + vec2(-8.0, -0.5)],
        Stroke::new(1.0, theme::a(theme::SHADOW, 150)),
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
/// Allocates `count` equal cells, `per` to a row, and returns where each one goes.
pub(super) fn grid(ui: &mut egui::Ui, w: f32, count: usize, per: usize, h: f32, gap: f32) -> impl Fn(usize) -> Rect + use<> {
    let cw = (w - (per as f32 - 1.0) * gap) / per as f32;
    let rows = count.div_ceil(per);
    let tall = rows as f32 * h + rows.saturating_sub(1) as f32 * gap;
    let (zone, _) = ui.allocate_exact_size(vec2(w, tall), egui::Sense::hover());
    move |k| Rect::from_min_size(zone.min + vec2((k % per) as f32 * (cw + gap), (k / per) as f32 * (h + gap)), vec2(cw, h))
}
/// Two lines of text left of `right`, after a 40 px icon column: a module tile or a To do card.
pub(super) fn two_lines(p: &Painter, r: Rect, title: &str, sub: &str, sub_col: Color32, right: f32) {
    let x = r.left() + 42.0;
    let room = (right - x).max(10.0);
    let y = if sub.is_empty() { r.center().y } else { r.center().y - 8.0 };
    theme::text_fit(
        p,
        pos2(x, y),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::new(crate::theme::text::BODY, theme::semibold()),
        theme::TEXT,
        room,
        true,
    );
    if !sub.is_empty() {
        theme::text_fit(
            p,
            pos2(x, r.center().y + 9.0),
            egui::Align2::LEFT_CENTER,
            sub,
            egui::FontId::proportional(crate::theme::text::SMALL),
            sub_col,
            room,
            false,
        );
    }
}
/// A module's tile: its mark, name and what the project holds for it; a pinned one carries its number.
pub(super) fn tile(p: &Painter, r: Rect, m: &suite::Module, sub: &str, key: Option<usize>, hot: bool, down: bool) {
    brick_face(p, r, hot, down, false);
    hearth::mark(p, m.id, pos2(r.left() + 22.0, r.center().y), 0.55, hearth::glaze(m.id));
    let mut right = r.right() - 8.0;
    if let Some(k) = key
        && r.width() >= 108.0
    {
        let b = Rect::from_center_size(pos2(r.right() - 17.0, r.center().y), vec2(16.0, 16.0));
        p.rect_stroke(b, 3.0, Stroke::new(1.0, theme::SEPARATOR), egui::StrokeKind::Inside);
        p.text(
            b.center(),
            egui::Align2::CENTER_CENTER,
            (k + 1).to_string(),
            egui::FontId::proportional(crate::theme::text::SMALL),
            theme::TEXT_MUTED,
        );
        right = b.left() - 4.0;
    }
    two_lines(p, r, m.title, sub, theme::TEXT_MUTED, right);
}
pub(super) fn slot(p: &Painter, r: Rect, hot: bool, label: &str) {
    p.rect_filled(r, 8.0, theme::a(theme::SHADOW, 210));
    p.line_segment([r.left_top() + vec2(8.0, 0.5), r.right_top() + vec2(-8.0, 0.5)], Stroke::new(1.0, theme::a(theme::SHADOW, 200)));
    p.rect_stroke(
        r,
        8.0,
        Stroke::new(1.0, if hot { crate::theme::a(crate::theme::ACCENT, 170) } else { theme::SEPARATOR }),
        egui::StrokeKind::Inside,
    );
    let col = if hot { theme::ACCENT } else { theme::TEXT_SECONDARY };
    let g = p.layout_no_wrap(label.to_string(), egui::FontId::new(crate::theme::text::BODY, theme::medium()), col);
    let x = r.center().x - (g.size().x + 22.0) * 0.5;
    theme::glyph(p, "plus", pos2(x + 7.0, r.center().y), col);
    p.galley(pos2(x + 22.0, r.center().y - g.size().y * 0.5), g, col);
}
