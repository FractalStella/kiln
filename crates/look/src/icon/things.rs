//! Things.
use super::{
    Icon,
    pen::{Pen, arc_points},
};
use crate::colours::faded;
use crate::sizes::text;
use egui::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Draws `icon`, or answers false when it is in another file.
pub(super) fn draw(icon: Icon, pen: &mut Pen) -> bool {
    let &mut Pen { st, thin, soft, col, .. } = pen;
    match icon {
        Icon::Entity => {
            pen.add(Shape::convex_polygon(vec![pos2(0.0, -7.5), pos2(7.0, 0.0), pos2(0.0, 7.5), pos2(-7.0, 0.0)], soft, st));
            pen.circle_filled(Pos2::ZERO, 1.8, col);
        }
        Icon::Note => {
            // A page with a folded corner and lines of text.
            pen.add(Shape::closed_line(vec![pos2(-5.5, -7.0), pos2(1.5, -7.0), pos2(5.5, -3.0), pos2(5.5, 7.0), pos2(-5.5, 7.0)], st));
            pen.add(Shape::line(vec![pos2(1.5, -7.0), pos2(1.5, -3.0), pos2(5.5, -3.0)], thin));
            pen.segment((-3.0, 0.5), (3.0, 0.5), thin);
            pen.segment((-3.0, 3.5), (1.5, 3.5), thin);
        }
        Icon::Folder => {
            pen.add(Shape::closed_line(
                vec![pos2(-8.0, -5.0), pos2(-3.0, -5.0), pos2(-1.5, -3.0), pos2(8.0, -3.0), pos2(8.0, 6.0), pos2(-8.0, 6.0)],
                st,
            ));
            pen.add(Shape::line(vec![pos2(-8.0, -1.0), pos2(8.0, -1.0)], thin));
        }
        Icon::Open => {
            pen.add(Shape::closed_line(
                vec![pos2(-8.0, -5.0), pos2(-3.0, -5.0), pos2(-1.5, -3.0), pos2(6.0, -3.0), pos2(6.0, 6.0), pos2(-8.0, 6.0)],
                st,
            ));
            pen.add(Shape::line(vec![pos2(-8.0, 6.0), pos2(-5.0, 0.0), pos2(8.5, 0.0), pos2(6.0, 6.0)], thin));
        }
        Icon::Image => {
            pen.frame(-7.0, -5.5, 14.0, 11.0, 1.0, st);
            pen.line(&[(-6.0, 3.8), (-2.2, -0.8), (0.8, 2.4), (2.8, 0.4), (6.0, 3.8)], thin);
            pen.dot(3.4, -2.4, 1.2);
        }
        Icon::Assets => {
            pen.frame(-6.8, -6.8, 5.6, 5.6, 0.5, st);
            pen.circle_stroke(pos2(4.0, -4.0), 2.9, st);
            pen.shape(&[(-4.0, 1.0), (-0.8, 6.6), (-7.2, 6.6)], soft, st);
            pen.block(1.2, 1.2, 5.6, 5.6, 1.0, faded(col, 170));
        }
        Icon::Script => {
            pen.line(&[(-2.6, -4.6), (-7.0, 0.0), (-2.6, 4.6)], st);
            pen.line(&[(2.6, -4.6), (7.0, 0.0), (2.6, 4.6)], st);
        }
        Icon::Terminal => {
            pen.frame(-7.2, -6.0, 14.4, 12.0, 1.5, thin);
            pen.line(&[(-4.4, -2.6), (-1.6, 0.0), (-4.4, 2.6)], st);
            pen.line(&[(0.4, 2.8), (4.4, 2.8)], st);
        }
        Icon::Book => {
            for side in [-1.0, 1.0] {
                pen.line(&[(0.0, -5.0), (side * 3.0, -6.2), (side * 7.0, -6.0), (side * 7.0, 5.2), (side * 3.0, 5.0), (0.0, 6.2)], st);
            }
            pen.line(&[(0.0, -5.0), (0.0, 6.2)], thin);
        }
        Icon::Tag => {
            pen.add(Shape::closed_line(vec![pos2(-7.0, -6.0), pos2(0.0, -6.0), pos2(7.0, 1.0), pos2(1.0, 7.0), pos2(-7.0, -1.0)], st));
            pen.circle_filled(pos2(-3.5, -2.5), 1.4, col);
        }
        Icon::Flag => {
            pen.add(Shape::line(
                [(-4.0, 7.0), (-4.0, -6.5), (5.5, -6.5), (3.0, -3.0), (5.5, 0.5), (-4.0, 0.5)].map(|q| pos2(q.0, q.1)).to_vec(),
                st,
            ));
        }
        Icon::Star => {
            let mut v: Vec<Pos2> = vec![];
            for k in 0..10 {
                let r = if k % 2 == 0 { 7.0 } else { 3.0 };
                let ang = -FRAC_PI_2 + k as f32 * PI / 5.0;
                v.push(pos2(ang.cos() * r, ang.sin() * r));
            }
            pen.add(Shape::convex_polygon(v, soft, st));
        }
        Icon::Bolt => {
            let pts = vec![pos2(1.5, -7.0), pos2(-4.5, 1.0), pos2(-0.5, 1.0), pos2(-1.5, 7.0), pos2(4.5, -1.0), pos2(0.5, -1.0)];
            pen.add(Shape::closed_line(pts, Stroke::new(1.5, col)));
        }
        Icon::Chip => {
            pen.frame(-5.0, -5.0, 10.0, 10.0, 1.5, st);
            pen.block(-2.0, -2.0, 4.0, 4.0, 1.0, col);
            for d in [-2.8, 0.0, 2.8] {
                pen.line(&[(d, -7.5), (d, -5.0)], thin);
                pen.line(&[(d, 5.0), (d, 7.5)], thin);
                pen.line(&[(-7.5, d), (-5.0, d)], thin);
                pen.line(&[(5.0, d), (7.5, d)], thin);
            }
        }
        Icon::Crown => {
            pen.line(&[(-7.0, 5.5), (-7.0, -3.5), (-3.5, 0.8), (0.0, -5.5), (3.5, 0.8), (7.0, -3.5), (7.0, 5.5), (-7.6, 5.5)], st)
        }
        Icon::Phone => {
            pen.frame(-4.5, -7.5, 9.0, 15.0, 2.0, st);
            pen.dot(0.0, 5.0, 1.1);
        }
        Icon::Globe => {
            pen.circle_stroke(Pos2::ZERO, 6.8, st);
            pen.line(&[(-6.8, 0.0), (6.8, 0.0)], thin);
            pen.add(Shape::ellipse_stroke(Pos2::ZERO, vec2(3.0, 6.8), thin));
        }
        Icon::Frame => {
            pen.frame(-7.5, -6.0, 15.0, 12.0, 1.5, st);
            pen.frame(-4.0, -2.8, 8.0, 5.6, 0.5, thin);
        }
        Icon::Gauge => {
            pen.arc(0.0, 2.5, 7.0, -PI, 0.0, st);
            pen.line(&[(0.0, 2.5), (3.4, -2.2)], st);
            pen.dot(0.0, 2.5, 1.3);
        }
        Icon::Plug => {
            pen.line(&[(-2.6, -7.5), (-2.6, -3.0)], st);
            pen.line(&[(2.6, -7.5), (2.6, -3.0)], st);
            pen.frame(-5.2, -3.0, 10.4, 6.6, 1.5, st);
            pen.line(&[(0.0, 3.6), (0.0, 7.5)], st);
        }
        Icon::User => {
            pen.circle_stroke(pos2(0.0, -3.5), 3.2, st);
            pen.add(Shape::line(arc_points(0.0, 8.5, 6.5, PI, TAU), st));
        }
        Icon::Team => {
            pen.circle_stroke(pos2(-3.2, -3.0), 2.5, st);
            pen.add(Shape::line(arc_points(-3.2, 6.0, 5.0, PI, TAU), st));
            pen.circle_stroke(pos2(4.0, -2.2), 2.1, thin);
            pen.add(Shape::line(arc_points(4.0, 6.0, 4.0, PI * 1.05, TAU * 0.98), thin));
        }
        Icon::Board => {
            pen.rect_stroke(Rect::from_center_size(Pos2::ZERO, vec2(15.0, 14.0)), 1.5, st, StrokeKind::Inside);
            for (x, h) in [(-3.5f32, 7.0f32), (0.0, 4.0), (3.5, 6.0)] {
                pen.segment((x, -3.5), (x, -3.5 + h), st);
            }
        }
        Icon::Calendar => {
            pen.rect_stroke(Rect::from_min_max(pos2(-7.0, -5.5), pos2(7.0, 7.0)), 1.5, st, StrokeKind::Inside);
            pen.segment((-6.5, -1.5), (6.5, -1.5), thin);
            pen.segment((-3.5, -7.5), (-3.5, -4.0), st);
            pen.segment((3.5, -7.5), (3.5, -4.0), st);
            pen.circle_filled(pos2(3.0, 3.0), 1.4, col);
        }
        Icon::Roadmap => {
            for (x0, x1, y) in [(-7.0f32, 0.0f32, -5.0f32), (-3.0, 4.5, 0.0), (1.5, 7.0, 5.0)] {
                pen.segment((x0, y), (x1, y), Stroke::new(2.6, col));
            }
        }
        Icon::Archive => {
            pen.rect_stroke(Rect::from_min_max(pos2(-7.5, -6.5), pos2(7.5, -2.5)), 1.0, st, StrokeKind::Inside);
            pen.add(Shape::line(vec![pos2(-6.0, -2.5), pos2(-6.0, 6.5), pos2(6.0, 6.5), pos2(6.0, -2.5)], st));
            pen.segment((-2.0, 1.0), (2.0, 1.0), st);
        }
        Icon::Docks => {
            pen.rect_stroke(Rect::from_center_size(Pos2::ZERO, vec2(16.0, 14.0)), 1.5, st, StrokeKind::Inside);
            pen.segment((2.5, -6.5), (2.5, 6.5), st);
            pen.segment((2.5, 0.0), (7.5, 0.0), thin);
        }
        Icon::Sliders => {
            for (x, y) in [(-5.0, 2.5), (0.0, -3.0), (5.0, 1.0)] {
                pen.line(&[(x, -7.0), (x, y - 2.0)], thin);
                pen.line(&[(x, y + 2.0), (x, 7.0)], thin);
                pen.circle_stroke(pos2(x, y), 2.0, st);
            }
        }
        Icon::Chart => {
            pen.line(&[(-6.8, -7.0), (-6.8, 6.8), (7.0, 6.8)], st);
            for (x, top) in [(-4.4, 1.0), (-0.6, -2.5), (3.2, -5.8)] {
                pen.block(x, top, 2.8, 5.8 - top, 1.0, faded(col, 190));
            }
        }
        Icon::Git => {
            for q in [(-4.0, -6.0), (-4.0, 6.0), (4.0, -1.0)] {
                pen.circle_stroke(pos2(q.0, q.1), 1.9, st);
            }
            pen.segment((-4.0, -4.1), (-4.0, 4.1), st);
            pen.segment((-4.0, 2.0), (4.0, -1.0 + 1.9), thin);
        }
        Icon::Variable | Icon::Function => {
            let name = if icon == Icon::Variable { "x" } else { "f" };
            pen.letters(Pos2::ZERO, name, text::SMALL);
            if icon == Icon::Variable {
                pen.add(Shape::line(arc_points(0.0, 0.0, 6.6, PI - 0.7, PI + 0.7), thin));
                pen.add(Shape::line(arc_points(0.0, 0.0, 6.6, -0.7, 0.7), thin));
            } else {
                pen.segment((-4.6, -5.0), (-4.6, 5.0), thin);
                pen.segment((4.6, -5.0), (4.6, 5.0), thin);
            }
        }
        Icon::Condition => {
            pen.add(Shape::convex_polygon(vec![pos2(0.0, -8.0), pos2(8.0, 0.0), pos2(0.0, 8.0), pos2(-8.0, 0.0)], soft, st));
            pen.letters(Pos2::ZERO, "?", text::SMALL);
        }
        Icon::Fork => {
            pen.segment((-7.5, 0.0), (-2.5, 0.0), st);
            for up in [-1.0, 1.0] {
                pen.add(Shape::line(vec![pos2(-2.5, 0.0), pos2(1.5, up * 4.5), pos2(7.0, up * 4.5)], st));
                pen.add(Shape::line(vec![pos2(4.5, up * 4.5 - 2.5), pos2(7.0, up * 4.5), pos2(4.5, up * 4.5 + 2.5)], st));
            }
        }
        Icon::Jump => {
            let mut way = arc_points(-1.0, 4.0, 6.0, PI, PI * 1.5);
            way.push(pos2(7.0, -2.0));
            pen.add(Shape::line(way, st));
            pen.add(Shape::line(vec![pos2(4.0, -5.0), pos2(7.0, -2.0), pos2(4.0, 1.0)], st));
        }
        Icon::Finish => {
            pen.circle_stroke(Pos2::ZERO, 7.0, st);
            pen.rect_filled(Rect::from_center_size(Pos2::ZERO, vec2(6.0, 6.0)), 0.0, col);
        }
        _ => return false,
    }
    true
}
