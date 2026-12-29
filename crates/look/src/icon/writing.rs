//! Text, tables and pages.
use super::{Icon, pen::Pen};
use crate::colours::{DOCK, faded};
use crate::sizes::text;
use egui::*;

/// Draws `icon`, or answers false when it is in another file.
pub(super) fn draw(icon: Icon, pen: &mut Pen) -> bool {
    let &mut Pen { st, thin, soft, col, .. } = pen;
    match icon {
        Icon::Text => {
            pen.segment((-6.0, -6.0), (6.0, -6.0), st);
            pen.segment((0.0, -6.0), (0.0, 6.0), st);
            pen.segment((-2.5, 6.0), (2.5, 6.0), thin);
        }
        Icon::Heading => {
            pen.segment((-4.5, -6.0), (-4.5, 6.0), st);
            pen.segment((4.5, -6.0), (4.5, 6.0), st);
            pen.segment((-4.5, 0.0), (4.5, 0.0), st);
        }
        Icon::Bold => {
            let heavy = Stroke::new(2.4, col);
            pen.segment((-3.5, -6.0), (-3.5, 6.0), heavy);
            pen.add(Shape::line(vec![pos2(-3.5, -6.0), pos2(1.5, -6.0), pos2(3.5, -3.0), pos2(1.5, 0.0), pos2(-3.5, 0.0)], heavy));
            pen.add(Shape::line(vec![pos2(1.5, 0.0), pos2(4.5, 3.0), pos2(2.0, 6.0), pos2(-3.5, 6.0)], heavy));
        }
        Icon::Italic => {
            pen.segment((-1.0, -6.0), (5.0, -6.0), st);
            pen.segment((-5.0, 6.0), (1.0, 6.0), st);
            pen.segment((2.0, -6.0), (-2.0, 6.0), st);
        }
        Icon::Bullets => {
            for y in [-5.0f32, 0.0, 5.0] {
                pen.circle_filled(pos2(-6.0, y), 1.3, col);
                pen.segment((-2.5, y), (7.0, y), st);
            }
        }
        Icon::Numbered => {
            for (row, n) in [(-5.0, "1"), (0.0, "2"), (5.0, "3")] {
                pen.letters(pos2(-5.0, row), n, text::SMALL * 0.7);
                pen.line(&[(-1.5, row), (7.0, row)], st);
            }
        }
        Icon::Checkbox => {
            pen.rect_stroke(Rect::from_min_max(pos2(-6.5, -6.5), pos2(6.5, 6.5)), 2.0, st, StrokeKind::Inside);
            pen.add(Shape::line(vec![pos2(-3.5, 0.0), pos2(-1.0, 2.8), pos2(3.8, -2.8)], st));
        }
        Icon::Quote => {
            // A bar down the side of three lines.
            pen.segment((-5.5, -6.0), (-5.5, 6.0), Stroke::new(2.2, col));
            for (y, to) in [(-4.5, 6.5), (0.0, 6.5), (4.5, 2.5)] {
                pen.segment((-2.0, y), (to, y), st);
            }
        }
        Icon::Code => {
            pen.add(Shape::line(vec![pos2(-4.0, -4.0), pos2(-7.0, 0.0), pos2(-4.0, 4.0)], st));
            pen.add(Shape::line(vec![pos2(4.0, -4.0), pos2(7.0, 0.0), pos2(4.0, 4.0)], st));
            pen.segment((1.5, -6.0), (-1.5, 6.0), st);
        }
        Icon::Columns => {
            pen.rect_stroke(Rect::from_min_max(pos2(-7.0, -6.0), pos2(7.0, 6.0)), 1.5, st, StrokeKind::Inside);
            pen.segment((0.0, -6.0), (0.0, 6.0), st);
        }
        Icon::Table => {
            pen.frame(-7.0, -6.0, 14.0, 12.0, 0.5, st);
            pen.block(-7.0, -6.0, 14.0, 4.0, 1.0, soft);
            pen.line(&[(-7.0, -2.0), (7.0, -2.0)], thin);
            pen.line(&[(-7.0, 2.0), (7.0, 2.0)], thin);
            pen.line(&[(-1.5, -2.0), (-1.5, 6.0)], thin);
        }
        Icon::AlignLeft | Icon::AlignCentre | Icon::AlignRight | Icon::AlignJustify => {
            for (row, wide) in [(-6.0, 13.0), (-2.0, 8.0), (2.0, 13.0), (6.0, 6.0)] {
                let (x, wide) = match icon {
                    Icon::AlignLeft => (-6.5, wide),
                    Icon::AlignCentre => (-wide / 2.0, wide),
                    Icon::AlignRight => (6.5 - wide, wide),
                    _ => (-6.5, 13.0),
                };
                pen.line(&[(x, row), (x + wide, row)], st);
            }
        }
        Icon::AlignTop | Icon::AlignMiddle | Icon::AlignBottom => {
            let (edge, block_at) = match icon {
                Icon::AlignTop => (-6.5, -4.0),
                Icon::AlignMiddle => (0.0, -4.0),
                _ => (6.5, -4.0),
            };
            pen.line(&[(-7.0, edge), (7.0, edge)], st);
            pen.block(-3.5, block_at, 7.0, 8.0, 1.0, faded(col, 170));
        }
        Icon::Indent | Icon::Outdent => {
            pen.line(&[(-7.0, -6.0), (7.0, -6.0)], st);
            pen.line(&[(0.5, -2.0), (7.0, -2.0)], st);
            pen.line(&[(0.5, 2.0), (7.0, 2.0)], st);
            pen.line(&[(-7.0, 6.0), (7.0, 6.0)], st);
            let way = if icon == Icon::Indent { 1.0 } else { -1.0 };
            pen.shape(&[(-4.5 - way * 2.0, -2.6), (-4.5 - way * 2.0, 2.6), (-4.5 + way * 2.0, 0.0)], col, Stroke::NONE);
        }
        Icon::LineSpacing => {
            for row in [-6.0, 0.0, 6.0] {
                pen.line(&[(0.0, row), (7.0, row)], st);
            }
            pen.line(&[(-4.5, -5.8), (-4.5, 5.8)], thin);
            pen.line(&[(-6.7, -4.4), (-4.5, -6.8), (-2.3, -4.4)], st);
            pen.line(&[(-6.7, 4.4), (-4.5, 6.8), (-2.3, 4.4)], st);
        }
        Icon::RowsCompact | Icon::Rows | Icon::RowsLarge => {
            let (n, h) = match icon {
                Icon::RowsCompact => (4, 2.0),
                Icon::RowsLarge => (2, 5.0),
                _ => (3, 3.0),
            };
            let step = 18.0 / n as f32;
            for k in 0..n {
                let y = -9.0 + step * (k as f32 + 0.5) - h / 2.0;
                pen.rect_filled(Rect::from_min_size(pos2(-8.0, y), vec2(16.0, h)), 1.0, col);
            }
        }
        Icon::Portrait | Icon::Landscape => {
            let size = if icon == Icon::Portrait { vec2(10.0, 14.0) } else { vec2(14.0, 10.0) };
            let page = Rect::from_center_size(Pos2::ZERO, size);
            pen.rect_filled(page, 1.5, soft);
            pen.rect_stroke(page, 1.5, st, StrokeKind::Inside);
        }
        Icon::DistributeAcross => {
            pen.line(&[(-7.0, -6.5), (-7.0, 6.5)], st);
            pen.line(&[(7.0, -6.5), (7.0, 6.5)], st);
            pen.block(-2.0, -4.5, 4.0, 9.0, 1.0, faded(col, 170));
        }
        Icon::DistributeDown => {
            pen.line(&[(-6.5, -7.0), (6.5, -7.0)], st);
            pen.line(&[(-6.5, 7.0), (6.5, 7.0)], st);
            pen.block(-4.5, -2.0, 9.0, 4.0, 1.0, faded(col, 170));
        }
        Icon::ToFront => {
            pen.frame(-7.0, -7.0, 8.0, 8.0, 0.5, thin);
            pen.block(-2.5, -2.5, 9.5, 9.5, 1.0, col);
        }
        Icon::ToBack => {
            pen.block(-7.0, -7.0, 9.5, 9.5, 1.0, faded(col, 110));
            pen.block(-1.0, -1.0, 8.0, 8.0, 1.0, DOCK);
            pen.frame(-1.0, -1.0, 8.0, 8.0, 0.5, st);
        }
        Icon::Connector => {
            pen.circle_stroke(pos2(-5.0, 5.0), 2.0, st);
            pen.line(&[(-3.4, 3.4), (5.6, -5.6)], st);
            pen.line(&[(0.8, -6.0), (6.0, -6.0), (6.0, -0.8)], st);
        }
        _ => return false,
    }
    true
}
