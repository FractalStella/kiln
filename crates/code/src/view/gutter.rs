//! The left edge: line numbers, breakpoints, bookmarks, changed lines, mistakes and folds.
use egui::{Align2, FontId, Id, Rect, Sense, Shape, Stroke, pos2, vec2};
use kiln_controls::{button::fold_icon, by_hand};
use kiln_look::colours::{ACCENT, DANGER, GROUP_6, TEXT, TEXT_MUTED, WARNING};
use kiln_look::kinds::Change;
use kiln_look::sizes::{BADGE, text::BODY};

use super::keys::toggle;
use super::{Editor, Line, Page, Seen, TAB};
use crate::text::Text;

/// How wide the edge is.
pub(super) const GUTTER: f32 = 64.0;
/// How strong the colour of the line is where the game stands still.
pub(super) const RUNNING: f32 = 0.22;
/// Where the marks of folds begin.
const FOLDS: f32 = GUTTER - 14.0;

impl Editor {
    /// The mouse on the left edge.
    pub(super) fn gutter(&mut self, page: &Page, text: &mut Text, id: Id, response: egui::Response) -> Seen {
        let edge = by_hand::at(page.ui, page.gutter, id.with("edge"), Sense::click(), "Lines, breakpoints and folds");
        let point = edge.interact_pointer_pos().or(edge.hover_pos());
        let edge_line = point.filter(|point| (point.y - page.area.top() + self.y(page.row)) < self.rows.all() as f32 * page.row);
        let edge_line = edge_line.map(|point| self.place_at(page, text, point).line);
        let mut breakpoint = None;
        if let (true, Some(line), Some(point)) = (edge.clicked(), edge_line, point) {
            if point.x > page.gutter.left() + FOLDS && text.language().is_code() && text.can_fold(line, TAB) {
                toggle(&mut text.pins_mut().folds, line);
            } else {
                toggle(&mut text.pins_mut().breakpoints, line);
                breakpoint = Some(line);
            }
        }
        let caret = Rect::NOTHING;
        Seen { response, edge, edge_line, changed: false, hover: None, definition: None, breakpoint, caret, replaced: None, shown: 0..0 }
    }

    /// Draws the edge beside a line.
    pub(super) fn paint_gutter(&self, page: &Page, text: &Text, line: &Line, over: bool) {
        let p = page.ui.painter().with_clip_rect(page.gutter);
        let (left, top, n) = (page.gutter.left(), line.top, line.line);
        let middle = top + page.row / 2.0;
        let height = line.galley.rows.len().max(1) as f32 * page.row;
        if page.marks.running == Some(n) {
            p.rect_filled(Rect::from_min_size(pos2(left, top), vec2(GUTTER, height)), 0.0, ACCENT.gamma_multiply(RUNNING));
        }
        if let Some(change) = page.marks.changed.and_then(|changed| changed.get(&n)) {
            if *change == Change::Removed {
                let corners = vec![pos2(left + 3.0, top - 3.0), pos2(left + 8.0, top), pos2(left + 3.0, top + 3.0)];
                p.add(Shape::convex_polygon(corners, change.colour(), Stroke::NONE));
            } else {
                p.rect_filled(Rect::from_min_size(pos2(left + 4.0, top + 1.0), vec2(3.0, height - 2.0)), 0.0, change.colour());
            }
        }
        if text.pins().bookmarks.contains(&n) {
            p.rect_filled(Rect::from_min_size(pos2(left, top + 2.0), vec2(3.0, page.row - 4.0)), 1.0, GROUP_6);
        }
        let stops = text.pins().breakpoints.contains(&n);
        let centre = pos2(left + 12.0, middle);
        if stops {
            p.circle_filled(centre, 5.0, self.stop_colour(page, n));
        }
        if page.marks.running == Some(n) {
            let corners = vec![centre + vec2(-3.0, -4.5), centre + vec2(4.5, 0.0), centre + vec2(-3.0, 4.5)];
            p.add(Shape::convex_polygon(corners, if stops { TEXT } else { ACCENT }, Stroke::NONE));
        }
        if let Some(worst) = page.marks.on(n).max_by_key(|mistake| mistake.severity) {
            p.circle_filled(pos2(left + 22.0, middle), 2.5, worst.colour());
        }
        if page.look.line_numbers {
            let ink = if n == text.main().to.line { TEXT } else { TEXT_MUTED };
            p.text(pos2(left + FOLDS - 1.0, middle), Align2::RIGHT_CENTER, (n + 1).to_string(), FontId::monospace(BODY), ink);
        }
        let folded = text.pins().folds.contains(&n);
        if text.language().is_code() && (folded || over) && text.can_fold(n, TAB) {
            let ink = if folded { ACCENT } else { TEXT_MUTED };
            fold_icon(!folded).draw_sized(&p, pos2(left + FOLDS + 7.0, middle), ink, BADGE);
        }
    }

    /// The colour of a breakpoint: one that only stops at times is another.
    pub(super) fn stop_colour(&self, page: &Page, line: usize) -> egui::Color32 {
        if page.marks.conditional.is_some_and(|lines| lines.contains(&line)) { WARNING } else { DANGER }
    }
}
