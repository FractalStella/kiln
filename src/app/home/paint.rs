// Drawing helpers for Home's tiles, cards and headings.
use super::*;

pub(super) fn group_colour(g: &str) -> Color32 {
    suite::group(g).map_or(theme::ACCENT, |g| g.colour)
}

pub(super) fn heading(ui: &mut egui::Ui, p: &Painter, w: f32, title: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(w, 20.0), egui::Sense::hover());
    p.text(
        pos2(r.left() + 2.0, r.center().y),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::new(crate::theme::text::BODY, theme::logo_font()),
        theme::TEXT,
    );
    ui.add_space(6.0);
}
/// The fill of a tile or card: the same states as every other tile in Kiln.
pub(super) fn tile_face(p: &Painter, r: Rect, hot: bool, down: bool, picked: bool) {
    let state = if down && !picked { theme::look::State::Pressed } else { theme::look::State::row(picked, hot) };
    theme::look::tile(p, r, state, theme::BAR);
}
pub(super) fn shelf_row(p: &Painter, r: Rect, m: &suite::Module, hot: bool, down: bool, picked: bool) {
    tile_face(p, r, hot, down, picked);
    hearth::mark(p, m.id, pos2(r.left() + 22.0, r.center().y), 0.55, hearth::glaze(m.id));
    let text = r.left() + 42.0;
    theme::text_fit(
        p,
        pos2(text, r.center().y),
        egui::Align2::LEFT_CENTER,
        m.title,
        egui::FontId::new(crate::theme::text::BODY, theme::medium()),
        if hot || picked { theme::TEXT } else { theme::TEXT_SECONDARY },
        r.right() - text - 6.0,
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
/// Two lines of text left of `right`, after a 40 px icon column: a module tile or a To do card. Without a second line the
/// title stands in the middle; an empty one keeps its place.
pub(super) fn two_lines(p: &Painter, r: Rect, title: &str, sub: Option<&str>, sub_col: Color32, right: f32) {
    let x = r.left() + 42.0;
    let room = (right - x).max(10.0);
    let y = if sub.is_none() { r.center().y } else { r.center().y - 8.0 };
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
    if let Some(sub) = sub.filter(|s| !s.is_empty()) {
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
pub(super) fn tile(p: &Painter, r: Rect, m: &suite::Module, sub: Option<&str>, key: Option<usize>, hot: bool, down: bool) {
    tile_face(p, r, hot, down, false);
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
    // The page's own colour and an outline: a place for a tile, opaque over the pattern as the tiles are.
    p.rect_filled(r, theme::look::ROUND, theme::BACKGROUND);
    p.rect_stroke(
        r,
        theme::look::ROUND,
        Stroke::new(1.0, if hot { theme::TEXT_MUTED } else { theme::SEPARATOR }),
        egui::StrokeKind::Inside,
    );
    let col = if hot { theme::TEXT } else { theme::TEXT_SECONDARY };
    let g = p.layout_no_wrap(label.to_string(), egui::FontId::new(crate::theme::text::BODY, theme::medium()), col);
    let x = r.center().x - (g.size().x + 22.0) * 0.5;
    theme::glyph(p, "plus", pos2(x + 7.0, r.center().y), col);
    p.galley(pos2(x + 22.0, r.center().y - g.size().y * 0.5), g, col);
}
