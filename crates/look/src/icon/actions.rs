//! What a button does.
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
        Icon::Save => {
            pen.line(&[(-6.5, -6.5), (3.5, -6.5), (6.5, -3.5), (6.5, 6.5), (-6.5, 6.5), (-6.5, -7.2)], st);
            pen.frame(-3.0, -6.5, 5.5, 4.0, 0.0, thin);
            pen.block(-3.8, 1.0, 7.6, 5.5, 1.0, soft);
            pen.frame(-3.8, 1.0, 7.6, 5.5, 0.0, thin);
        }
        Icon::Apply => {
            pen.line(&[(0.0, -7.0), (0.0, 1.0)], st);
            pen.head(0.0, 1.5, 0.0, 1.0, st);
            pen.block(-6.5, 4.0, 13.0, 3.0, 1.0, soft);
            pen.frame(-6.5, 4.0, 13.0, 3.0, 0.0, thin);
        }
        Icon::Clear => {
            pen.circle_filled(Pos2::ZERO, 6.8, soft);
            pen.circle_stroke(Pos2::ZERO, 6.8, thin);
            pen.line(&[(-2.6, -2.6), (2.6, 2.6)], st);
            pen.line(&[(-2.6, 2.6), (2.6, -2.6)], st);
        }
        Icon::Nothing => {
            pen.circle_stroke(Pos2::ZERO, 6.3, st);
            pen.line(&[(-4.4, 4.4), (4.4, -4.4)], st);
        }
        Icon::Reset => {
            pen.arc(0.0, 0.5, 5.6, -PI * 0.75, PI * 0.95, st);
            pen.line(&[(-4.4, -7.0), (-4.2, -3.2), (-0.4, -3.4)], st);
            pen.dot(0.0, 0.5, 1.5);
        }
        Icon::Refresh => {
            pen.arc(0.0, 0.5, 5.6, 0.15, PI * 1.75, st);
            pen.line(&[(4.4, -7.0), (4.2, -3.2), (0.4, -3.4)], st);
        }
        Icon::Loop => {
            pen.line(&[(-6.5, 0.5), (-6.5, -3.5), (5.8, -3.5)], st);
            pen.head(6.8, -3.5, 1.0, 0.0, st);
            pen.line(&[(6.5, -0.5), (6.5, 3.5), (-5.8, 3.5)], st);
            pen.head(-6.8, 3.5, -1.0, 0.0, st);
        }
        Icon::Undo | Icon::Redo => {
            let f = if icon == Icon::Redo { -1.0 } else { 1.0 };
            let v: Vec<Pos2> =
                arc_points(0.0, 1.0, 5.5, -FRAC_PI_2 * 1.2, FRAC_PI_2 * 1.0).into_iter().map(|q| pos2(q.x * f, q.y)).collect();
            pen.add(Shape::line(v, st));
            let tip = pos2(-5.0 * f, -4.0);
            pen.add(Shape::convex_polygon(
                vec![tip + vec2(2.0 * f, -3.2), tip + vec2(-2.2 * f, 0.4), tip + vec2(2.8 * f, 2.6)],
                col,
                Stroke::NONE,
            ));
        }
        Icon::Cut => {
            pen.circle_stroke(pos2(-3.6, 4.4), 2.3, st);
            pen.circle_stroke(pos2(3.6, 4.4), 2.3, st);
            pen.line(&[(-2.4, 2.4), (3.6, -7.0)], st);
            pen.line(&[(2.4, 2.4), (-3.6, -7.0)], st);
        }
        Icon::Copy => {
            pen.line(&[(-2.5, 3.5), (-6.0, 3.5), (-6.0, -7.0), (2.5, -7.0), (2.5, -3.8)], thin);
            pen.block(-2.5, -3.5, 8.5, 10.5, 1.0, soft);
            pen.frame(-2.5, -3.5, 8.5, 10.5, 1.0, st);
            pen.line(&[(-0.2, 0.0), (3.8, 0.0)], thin);
            pen.line(&[(-0.2, 3.2), (3.8, 3.2)], thin);
        }
        Icon::Paste => {
            // A clipboard with a sheet's lines.
            pen.rect_stroke(Rect::from_min_max(pos2(-5.5, -5.5), pos2(5.5, 7.0)), 0.0, st, StrokeKind::Inside);
            pen.rect_filled(Rect::from_min_max(pos2(-2.5, -7.5), pos2(2.5, -3.5)), 0.0, col);
            pen.segment((-3.0, 0.0), (3.0, 0.0), thin);
            pen.segment((-3.0, 3.0), (3.0, 3.0), thin);
        }
        Icon::Duplicate => {
            pen.line(&[(-3.2, 3.2), (-6.5, 3.2), (-6.5, -6.5), (3.2, -6.5), (3.2, -3.4)], thin);
            pen.frame(-3.2, -3.2, 10.0, 10.0, 1.0, st);
            pen.line(&[(1.8, -0.8), (1.8, 4.4)], st);
            pen.line(&[(-0.8, 1.8), (4.4, 1.8)], st);
        }
        Icon::Rename => {
            pen.line(&[(0.0, -4.0), (-7.0, -4.0), (-7.0, 4.0), (0.0, 4.0)], thin);
            pen.line(&[(6.0, -4.0), (7.3, -4.0), (7.3, 4.0), (6.0, 4.0)], thin);
            pen.line(&[(3.0, -6.5), (3.0, 6.5)], st);
            pen.line(&[(1.0, -7.0), (5.0, -7.0)], thin);
            pen.line(&[(1.0, 7.0), (5.0, 7.0)], thin);
            pen.line(&[(-4.4, 0.0), (0.0, 0.0)], st);
        }
        Icon::Edit => {
            pen.line(&[(0.5, -5.5), (-6.5, -5.5), (-6.5, 6.8), (5.5, 6.8), (5.5, 0.5)], thin);
            pen.shape(&[(-2.5, 2.8), (-1.8, -0.2), (4.8, -7.0), (7.2, -4.7), (0.5, 2.1)], soft, st);
        }
        Icon::Replace => {
            pen.frame(-7.0, -7.0, 5.5, 5.5, 0.5, st);
            pen.block(1.5, 1.5, 5.5, 5.5, 1.0, col);
            pen.line(&[(1.0, -4.5), (4.5, -4.5), (4.5, -0.8)], thin);
            pen.line(&[(2.8, -2.4), (4.5, -0.5), (6.2, -2.4)], thin);
            pen.line(&[(-1.0, 4.5), (-4.5, 4.5), (-4.5, 0.8)], thin);
            pen.line(&[(-2.8, 2.4), (-4.5, 0.5), (-6.2, 2.4)], thin);
        }
        Icon::Search => {
            pen.circle_stroke(pos2(-1.5, -1.5), 4.6, st);
            pen.segment((1.8, 1.8), (6.5, 6.5), Stroke::new(1.8, col));
        }
        Icon::SelectAll => {
            dashes(pen);
            pen.block(-4.0, -4.0, 8.0, 8.0, 1.0, faded(col, 170));
        }
        Icon::Deselect => {
            dashes(pen);
            pen.line(&[(-2.8, -2.8), (2.8, 2.8)], st);
            pen.line(&[(-2.8, 2.8), (2.8, -2.8)], st);
        }
        Icon::Import => {
            pen.segment((0.0, -7.0), (0.0, 3.5), st);
            pen.add(Shape::line(vec![pos2(-3.5, 0.2), pos2(0.0, 3.8), pos2(3.5, 0.2)], st));
            pen.add(Shape::line(vec![pos2(-7.0, 1.0), pos2(-7.0, 7.0), pos2(7.0, 7.0), pos2(7.0, 1.0)], st));
        }
        Icon::Export => {
            pen.segment((0.0, 3.5), (0.0, -7.0), st);
            pen.add(Shape::line(vec![pos2(-3.5, -3.5), pos2(0.0, -7.2), pos2(3.5, -3.5)], st));
            pen.add(Shape::line(vec![pos2(-7.0, 1.0), pos2(-7.0, 7.0), pos2(7.0, 7.0), pos2(7.0, 1.0)], st));
        }
        Icon::Commit => {
            pen.circle_stroke(Pos2::ZERO, 3.4, st);
            pen.line(&[(-7.5, 0.0), (-3.4, 0.0)], st);
            pen.line(&[(3.4, 0.0), (7.5, 0.0)], st);
        }
        Icon::Sync => {
            for half in [0.0, PI] {
                pen.add(Shape::line(arc_points(0.0, 0.0, 5.4, half + 0.3, half + PI - 0.9), st));
                let e = pos2(5.4 * (half + PI - 0.9).cos(), 5.4 * (half + PI - 0.9).sin());
                pen.add(Shape::convex_polygon(vec![e + vec2(-2.4, -2.4), e + vec2(2.4, -2.4), e + vec2(0.0, 2.4)], col, Stroke::NONE));
            }
        }
        Icon::Delete => {
            pen.segment((-5.5, -3.5), (5.5, -3.5), st);
            pen.segment((-2.0, -5.5), (2.0, -5.5), st);
            pen.add(Shape::closed_line(vec![pos2(-4.5, -3.5), pos2(-3.8, 7.0), pos2(3.8, 7.0), pos2(4.5, -3.5)], st));
            pen.segment((-1.4, -1.0), (-1.2, 4.5), thin);
            pen.segment((1.4, -1.0), (1.2, 4.5), thin);
        }
        Icon::Close => {
            pen.segment((-4.2, -4.2), (4.2, 4.2), Stroke::new(1.7, col));
            pen.segment((4.2, -4.2), (-4.2, 4.2), Stroke::new(1.7, col));
        }
        Icon::Plus => {
            pen.segment((0.0, -6.0), (0.0, 6.0), st);
            pen.segment((-6.0, 0.0), (6.0, 0.0), st);
        }
        Icon::Minus => {
            pen.segment((-6.0, 0.0), (6.0, 0.0), st);
        }
        Icon::Check => {
            pen.add(Shape::line(vec![pos2(-5.5, 0.5), pos2(-1.5, 4.5), pos2(6.0, -4.5)], Stroke::new(2.0, col)));
        }
        Icon::Create => {
            pen.rect_stroke(Rect::from_center_size(Pos2::ZERO, vec2(14.0, 14.0)), 2.0, thin, StrokeKind::Inside);
            pen.segment((0.0, -4.0), (0.0, 4.0), st);
            pen.segment((-4.0, 0.0), (4.0, 0.0), st);
        }
        Icon::Eye => {
            eye(pen);
            pen.dot(0.0, 0.0, 2.3);
        }
        Icon::EyeOff => {
            eye(pen);
            slash(pen);
        }
        Icon::Lock | Icon::Unlock => {
            let shut = icon == Icon::Lock;
            pen.block(-5.0, -0.5, 10.0, 7.5, 1.0, if shut { faded(col, 130) } else { faded(col, 20) });
            pen.frame(-5.0, -0.5, 10.0, 7.5, 1.0, st);
            // Open, the shackle swings out over the side.
            let x = if shut { 0.0 } else { 5.0 };
            pen.arc(x, -3.4, 3.0, -PI, 0.0, st);
            pen.line(&[(x - 3.0, -3.4), (x - 3.0, -0.5)], st);
            pen.line(&[(x + 3.0, -3.4), (x + 3.0, if shut { -0.5 } else { -2.0 })], st);
        }
        Icon::Pin => pushpin(pen),
        Icon::Unpin => {
            pushpin(pen);
            slash(pen);
        }
        Icon::Link => {
            // Two rings of a chain, leaning.
            pen.add(Shape::line(vec![pos2(-1.0, -3.0), pos2(2.5, -6.5), pos2(6.5, -2.5), pos2(3.0, 1.0)], st));
            pen.add(Shape::line(vec![pos2(1.0, 3.0), pos2(-2.5, 6.5), pos2(-6.5, 2.5), pos2(-3.0, -1.0)], st));
            pen.segment((-2.5, 2.5), (2.5, -2.5), st);
        }
        Icon::Unlink => {
            pen.line(&[(-1.5, -4.0), (0.8, -6.3), (4.0, -6.8), (6.8, -4.0), (6.3, -0.8), (4.0, 1.5)], st);
            pen.line(&[(1.5, 4.0), (-0.8, 6.3), (-4.0, 6.8), (-6.8, 4.0), (-6.3, 0.8), (-4.0, -1.5)], st);
            pen.line(&[(-6.8, -6.8), (-4.2, -4.2)], thin);
            pen.line(&[(4.2, 4.2), (6.8, 6.8)], thin);
        }
        Icon::NoteLink => {
            // The brackets of [[a link]], one bold pair: two thin pairs read as a film strip at this size.
            for side in [-1.0f32, 1.0] {
                pen.add(Shape::line(
                    vec![pos2(side * 2.5, -6.0), pos2(side * 6.0, -6.0), pos2(side * 6.0, 6.0), pos2(side * 2.5, 6.0)],
                    Stroke::new(2.2, col),
                ));
            }
        }
        Icon::LinkedPair => {
            pen.circle_stroke(pos2(-3.5, 0.0), 3.5, st);
            pen.circle_stroke(pos2(3.5, 0.0), 3.5, st);
        }
        Icon::Group | Icon::Ungroup => {
            if icon == Icon::Group {
                pen.frame(-6.0, -6.0, 12.0, 12.0, 0.0, thin);
                for (x, y) in [(-7.4, -7.4), (4.4, -7.4), (-7.4, 4.4), (4.4, 4.4)] {
                    pen.block(x, y, 3.0, 3.0, 1.0, col);
                }
                pen.block(-3.4, -3.4, 4.4, 4.4, 1.0, soft);
                pen.block(-1.0, -1.0, 4.4, 4.4, 1.0, faded(col, 170));
            } else {
                pen.frame(-7.2, -7.2, 6.6, 6.6, 0.0, st);
                pen.frame(0.6, 0.6, 6.6, 6.6, 0.0, st);
                pen.line(&[(2.6, -2.6), (6.0, -6.0)], thin);
                pen.line(&[(-2.6, 2.6), (-6.0, 6.0)], thin);
            }
        }
        Icon::Merge => {
            pen.segment((-6.5, -6.5), (0.0, 1.0), st);
            pen.segment((6.5, -6.5), (0.0, 1.0), st);
            pen.segment((0.0, 1.0), (0.0, 7.0), st);
            pen.circle_stroke(pos2(0.0, 1.0), 2.0, thin);
        }
        Icon::Separate => {
            for (x, y) in [(-3.5, -3.5), (3.5, 3.5)] {
                pen.segment((x - 3.0, y - 3.0), (x + 3.0, y - 3.0), st);
                pen.segment((x + 3.0, y - 3.0), (x + 3.0, y + 3.0), st);
                pen.segment((x + 3.0, y + 3.0), (x - 3.0, y + 3.0), st);
                pen.segment((x - 3.0, y + 3.0), (x - 3.0, y - 3.0), st);
            }
        }
        Icon::Split => {
            pen.frame(-7.0, -6.0, 5.4, 12.0, 0.5, st);
            pen.frame(1.6, -6.0, 5.4, 12.0, 0.5, st);
        }
        Icon::PopOut => {
            pen.line(&[(-0.5, -5.5), (-6.5, -5.5), (-6.5, 6.5), (5.5, 6.5), (5.5, 0.5)], st);
            pen.line(&[(-1.0, 1.0), (6.2, -6.2)], st);
            pen.line(&[(2.0, -6.8), (6.8, -6.8), (6.8, -2.0)], st);
        }
        Icon::Instance => {
            pen.frame(-7.0, -7.0, 14.0, 14.0, 1.5, thin);
            pen.block(-0.5, -0.5, 6.0, 6.0, 1.0, faded(col, 170));
            pen.line(&[(-4.8, -4.8), (-1.8, -1.8)], st);
            pen.line(&[(-1.6, -4.6), (-1.6, -1.6), (-4.6, -1.6)], st);
        }
        Icon::Swap => {
            pen.line(&[(-6.0, -3.2), (6.0, -3.2)], st);
            pen.head(6.8, -3.2, 1.0, 0.0, st);
            pen.line(&[(-6.0, 3.2), (6.0, 3.2)], st);
            pen.head(-6.8, 3.2, -1.0, 0.0, st);
        }
        Icon::Switch => {
            pen.add(Shape::closed_line(
                vec![pos2(-8.0, 6.0), pos2(-8.0, -5.0), pos2(-3.0, -5.0), pos2(-1.5, -3.0), pos2(8.0, -3.0), pos2(8.0, 6.0)],
                thin,
            ));
            for (i, x) in [-4.5f32, 0.0, 4.5].iter().enumerate() {
                if i == 1 {
                    pen.circle_filled(pos2(*x, 1.5), 1.9, col);
                } else {
                    pen.circle_stroke(pos2(*x, 1.5), 1.6, Stroke::new(1.0, faded(col, 150)));
                }
            }
        }
        Icon::Crop => {
            pen.line(&[(-4.0, -7.5), (-4.0, 4.0), (7.5, 4.0)], st);
            pen.line(&[(-7.5, -4.0), (4.0, -4.0), (4.0, 7.5)], st);
        }
        Icon::Grow => {
            pen.segment((-2.5, -2.5), (2.5, -2.5), st);
            pen.segment((2.5, -2.5), (2.5, 2.5), st);
            pen.segment((2.5, 2.5), (-2.5, 2.5), st);
            pen.segment((-2.5, 2.5), (-2.5, -2.5), st);
            for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                pen.segment((a * 4.0, b * 4.0), (a * 7.0, b * 7.0), thin);
            }
        }
        Icon::Shrink => {
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                pen.line(&[(x * 7.0, y * 7.0), (x * 2.4, y * 2.4)], thin);
                pen.line(&[(x * 5.6, y * 2.0), (x * 2.0, y * 2.0), (x * 2.0, y * 5.6)], st);
            }
        }
        Icon::Invert => {
            pen.circle_stroke(pos2(0.0, 0.0), 6.5, st);
            pen.circle_filled(pos2(-2.0, 0.0), 3.5, col);
            pen.segment((0.0, -6.5), (0.0, 6.5), thin);
        }
        Icon::Dice => {
            pen.frame(-6.5, -6.5, 13.0, 13.0, 2.0, st);
            for (x, y) in [(-3.0, -3.0), (3.0, -3.0), (0.0, 0.0), (-3.0, 3.0), (3.0, 3.0)] {
                pen.dot(x, y, 1.3);
            }
        }
        Icon::Sparkle => {
            for (x, y, r) in [(-3.0f32, -2.0f32, 5.0f32), (4.5, 4.0, 3.0)] {
                pen.add(Shape::convex_polygon(
                    vec![
                        pos2(x, y - r),
                        pos2(x + r * 0.28, y - r * 0.28),
                        pos2(x + r, y),
                        pos2(x + r * 0.28, y + r * 0.28),
                        pos2(x, y + r),
                        pos2(x - r * 0.28, y + r * 0.28),
                        pos2(x - r, y),
                        pos2(x - r * 0.28, y - r * 0.28),
                    ],
                    soft,
                    thin,
                ));
            }
        }
        Icon::History => {
            pen.circle_stroke(Pos2::ZERO, 6.5, st);
            pen.line(&[(0.0, -3.8), (0.0, 0.3), (3.0, 2.0)], st);
        }
        Icon::Gear => {
            pen.circle_stroke(Pos2::ZERO, 4.6, st);
            pen.circle_stroke(Pos2::ZERO, 1.8, thin);
            for k in 0..8 {
                let ang = k as f32 * TAU / 8.0;
                let (cs, sn) = (ang.cos(), ang.sin());
                pen.segment((cs * 4.6, sn * 4.6), (cs * 7.2, sn * 7.2), Stroke::new(2.4, col));
            }
        }
        Icon::Help => {
            pen.circle_stroke(Pos2::ZERO, 7.0, st);
            pen.letters(pos2(0.0, 0.5), "?", text::SMALL);
        }
        Icon::Info => {
            pen.circle_stroke(Pos2::ZERO, 7.0, st);
            pen.dot(0.0, -3.3, 1.1);
            pen.line(&[(0.0, -0.8), (0.0, 3.8)], st);
        }
        Icon::Keyboard => {
            pen.frame(-7.5, -5.0, 15.0, 10.0, 1.5, st);
            for x in [-4.5, -1.5, 1.5, 4.5] {
                pen.dot(x, -1.6, 0.9);
            }
            pen.line(&[(-3.2, 1.9), (3.2, 1.9)], st);
        }
        Icon::Bug => {
            pen.add(Shape::ellipse_filled(pos2(0.0, 1.2), vec2(3.4, 4.8), soft));
            pen.add(Shape::ellipse_stroke(pos2(0.0, 1.2), vec2(3.4, 4.8), st));
            pen.arc(0.0, -3.6, 2.0, -PI, 0.0, st);
            for side in [-1.0, 1.0] {
                pen.line(&[(side * 3.0, -1.0), (side * 6.5, -3.4)], thin);
                pen.line(&[(side * 3.4, 1.4), (side * 7.2, 1.4)], thin);
                pen.line(&[(side * 3.0, 3.6), (side * 6.5, 6.2)], thin);
            }
        }
        Icon::Leave => {
            pen.line(&[(0.5, -6.5), (-6.5, -6.5), (-6.5, 6.5), (0.5, 6.5)], st);
            pen.line(&[(-2.0, 0.0), (6.0, 0.0)], st);
            pen.head(7.0, 0.0, 1.0, 0.0, st);
        }
        Icon::Filter => pen.shape(&[(-6.8, -6.0), (6.8, -6.0), (1.6, 0.6), (1.6, 4.6), (-1.6, 6.8), (-1.6, 0.6)], faded(col, 0), st),
        Icon::Sort => {
            for (x, y) in [(7.0f32, -5.0f32), (3.0, 0.0), (-1.0, 5.0)] {
                pen.segment((-7.0, y), (x, y), st);
            }
        }
        Icon::Tidy => {
            for (x, y) in [(-6.8, -6.8), (0.8, -6.8), (-6.8, 0.8)] {
                pen.block(x, y, 6.0, 6.0, 1.0, soft);
                pen.frame(x, y, 6.0, 6.0, 0.5, thin);
            }
            pen.line(&[(1.2, 4.0), (3.2, 6.2), (7.2, 1.4)], st);
        }
        Icon::Menu => {
            for y in [-4.5f32, 0.0, 4.5] {
                pen.segment((-6.5, y), (6.5, y), st);
            }
        }
        Icon::Dots => {
            for x in [-5.0f32, 0.0, 5.0] {
                pen.circle_filled(pos2(x, 0.0), 1.5, col);
            }
        }
        Icon::Grip => {
            for y in [-4.5, 0.0, 4.5] {
                pen.dot(-2.2, y, 1.2);
                pen.dot(2.2, y, 1.2);
            }
        }
        Icon::ZoomIn | Icon::ZoomOut => {
            pen.circle_stroke(pos2(-1.5, -1.5), 5.2, st);
            pen.line(&[(2.4, 2.4), (7.0, 7.0)], Stroke::new(1.8, col));
            pen.line(&[(-4.0, -1.5), (1.0, -1.5)], thin);
            if icon == Icon::ZoomIn {
                pen.line(&[(-1.5, -4.0), (-1.5, 1.0)], thin);
            }
        }
        Icon::Fit => {
            for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                pen.add(Shape::line(vec![pos2(sx * 7.0, sy * 3.0), pos2(sx * 7.0, sy * 7.0), pos2(sx * 3.0, sy * 7.0)], st));
            }
            pen.rect_filled(Rect::from_center_size(Pos2::ZERO, vec2(5.0, 5.0)), 0.0, soft);
        }
        Icon::Up | Icon::Down | Icon::Left | Icon::Right => {
            let k = |x: f32, y: f32| match icon {
                Icon::Up => (x, -y),
                Icon::Left => (-y, x),
                Icon::Right => (y, x),
                _ => (x, y),
            };
            pen.add(Shape::line(
                vec![pos2(k(-4.5, -2.2).0, k(-4.5, -2.2).1), pos2(k(0.0, 2.6).0, k(0.0, 2.6).1), pos2(k(4.5, -2.2).0, k(4.5, -2.2).1)],
                Stroke::new(1.7, col),
            ));
        }
        Icon::Top | Icon::Bottom => {
            let way = if icon == Icon::Top { 1.0 } else { -1.0 };
            pen.line(&[(-5.0, way * -5.5), (5.0, way * -5.5)], st);
            pen.line(&[(-4.0, way * 3.0), (0.0, way * -1.5), (4.0, way * 3.0)], st);
        }
        Icon::Expand | Icon::Collapse => {
            pen.line(&[(-6.0, 0.0), (6.0, 0.0)], thin);
            let (tip, wing) = if icon == Icon::Expand { (7.0, 4.0) } else { (3.0, 6.0) };
            for way in [-1.0, 1.0] {
                pen.line(&[(-3.2, way * wing), (0.0, way * tip), (3.2, way * wing)], st);
            }
        }
        Icon::FullScreen | Icon::LeaveFullScreen => {
            // Two arrows from the middle to the corners, or back.
            let goes_out = icon == Icon::FullScreen;
            let (tip, tail, wing) = if goes_out { (6.5, 1.5, 2.0) } else { (1.5, 6.5, 6.0) };
            for way in [-1.0f32, 1.0] {
                pen.line(&[(way * tail, -way * tail), (way * tip, -way * tip)], st);
                pen.line(&[(way * wing, -way * tip), (way * tip, -way * tip), (way * tip, -way * wing)], st);
            }
        }
        Icon::Focus => {
            pen.circle_stroke(Pos2::ZERO, 4.6, st);
            pen.dot(0.0, 0.0, 1.6);
            for (x, y) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                pen.line(&[(x * 4.6, y * 4.6), (x * 7.5, y * 7.5)], st);
            }
        }
        _ => return false,
    }
    true
}

/// An open eye without its pupil.
fn eye(pen: &mut Pen) {
    for half in [-1.0, 1.0] {
        let lid = (0..=12).map(|step| step as f32 / 12.0).map(|t| pos2(-7.0 + 14.0 * t, half * 4.4 * (t * PI).sin()));
        pen.add(Shape::line(lid.collect(), pen.st));
    }
}

/// The line through an icon that is off.
fn slash(pen: &mut Pen) {
    pen.line(&[(-5.5, -6.0), (6.0, 6.5)], pen.st);
}

/// A pin seen from the side.
fn pushpin(pen: &mut Pen) {
    pen.shape(&[(-3.0, -6.5), (3.0, -6.5), (2.4, -0.5), (-2.4, -0.5)], pen.soft, pen.st);
    pen.line(&[(-5.0, 0.0), (5.0, 0.0)], pen.st);
    pen.line(&[(0.0, 0.0), (0.0, 6.5)], pen.st);
}

/// The dashed box of a selection.
fn dashes(pen: &mut Pen) {
    for k in [-7.0, -1.75, 3.5] {
        pen.line(&[(k, -7.0), (k + 3.5, -7.0)], pen.thin);
        pen.line(&[(k, 7.0), (k + 3.5, 7.0)], pen.thin);
        pen.line(&[(-7.0, k), (-7.0, k + 3.5)], pen.thin);
        pen.line(&[(7.0, k), (7.0, k + 3.5)], pen.thin);
    }
}
