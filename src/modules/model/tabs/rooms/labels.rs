//! The plans' labels: each takes a place, so that no text lies over other text (UI plan 6.10).
use crate::theme;
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Vec2};

/// Room left around a label.
const PAD: f32 = 2.0;

#[derive(Default)]
pub(super) struct Labels {
    pub used: Vec<Rect>,
}
impl Labels {
    /// The first of `spots` (centres) where a box of `size` is clear of the labels placed so far and of `avoid`.
    pub fn place(&mut self, size: Vec2, spots: &[Pos2], avoid: &[Rect]) -> Option<Rect> {
        let free = spots
            .iter()
            .map(|c| Rect::from_center_size(*c, size + Vec2::splat(2.0 * PAD)))
            .find(|r| !self.used.iter().chain(avoid).any(|u| u.intersects(*r)))?;
        self.used.push(free);
        Some(free)
    }
    /// Lines of text, one under the other and centred, at the first free spot. `backed` puts a dark plate behind them,
    /// for labels that lie on the grid or a wall. False when no spot is free: nothing is drawn.
    pub fn draw(&mut self, p: &egui::Painter, lines: &[(&str, FontId, Color32)], spots: &[Pos2], avoid: &[Rect], backed: bool) -> bool {
        let galleys: Vec<_> = lines.iter().map(|(t, f, c)| (p.layout_no_wrap((*t).to_string(), f.clone(), *c), *c)).collect();
        let size = galleys.iter().fold(Vec2::ZERO, |a, (g, _)| egui::vec2(a.x.max(g.size().x), a.y + g.size().y));
        let Some(r) = self.place(size, spots, avoid) else {
            return false;
        };
        if backed {
            p.rect_filled(r, 3.0, theme::a(theme::BACKGROUND, 215));
        }
        let mut y = r.top() + PAD;
        for (g, c) in galleys {
            let at = egui::pos2(r.center().x - g.size().x * 0.5, y);
            y += g.size().y;
            p.galley(at, g, c);
        }
        true
    }
}
