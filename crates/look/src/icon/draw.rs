//! Drawing and painting.
use super::{
    Icon,
    pen::{Pen, arc_points},
};
use crate::colours::{GROUP_1, GROUP_4, GROUP_6, faded};
use egui::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Draws `icon`, or answers false when it is in another file.
pub(super) fn draw(icon: Icon, pen: &mut Pen) -> bool {
    let &mut Pen { st, thin, soft, col, .. } = pen;
    match icon {
        Icon::Select => {
            pen.add(Shape::convex_polygon(
                vec![pos2(-4.5, -7.5), pos2(-4.5, 5.5), pos2(-1.2, 2.4), pos2(1.2, 7.8), pos2(3.4, 6.8), pos2(1.0, 1.8), pos2(5.6, 1.8)],
                soft,
                st,
            ));
        }
        Icon::Move => {
            for (dx, dy) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                pen.segment((0.0, 0.0), (dx * 7.0, dy * 7.0), st);
                let (ex, ey) = (dx * 7.0, dy * 7.0);
                pen.add(Shape::convex_polygon(
                    vec![
                        pos2(ex, ey),
                        pos2(ex - dx * 3.0 - dy * 2.5, ey - dy * 3.0 - dx * 2.5),
                        pos2(ex - dx * 3.0 + dy * 2.5, ey - dy * 3.0 + dx * 2.5),
                    ],
                    col,
                    Stroke::NONE,
                ));
            }
        }
        Icon::Rotate => {
            pen.frame(-3.0, -1.2, 6.0, 6.0, 0.5, thin);
            pen.arc(0.0, 1.6, 7.2, -PI * 0.92, -PI * 0.12, st);
            pen.line(&[(7.4, -4.6), (6.9, -0.9), (3.3, -1.8)], st);
        }
        Icon::RotateLeft => {
            pen.frame(-3.0, -1.2, 6.0, 6.0, 0.5, thin);
            pen.arc(0.0, 1.6, 7.2, -PI * 0.88, -PI * 0.08, st);
            pen.line(&[(-7.4, -4.6), (-6.9, -0.9), (-3.3, -1.8)], st);
        }
        Icon::Scale => {
            pen.rect_stroke(Rect::from_min_max(pos2(-7.0, -1.0), pos2(1.0, 7.0)), 0.0, thin, StrokeKind::Inside);
            pen.segment((-2.0, 2.0), (6.5, -6.5), st);
            pen.add(Shape::convex_polygon(vec![pos2(7.0, -7.0), pos2(1.5, -6.5), pos2(6.5, -1.5)], col, Stroke::NONE));
        }
        Icon::Brush | Icon::PaintModel => {
            pen.segment((5.5, -7.0), (-1.0, 0.5), Stroke::new(2.2, col));
            pen.add(Shape::convex_polygon(vec![pos2(-1.5, 0.0), pos2(1.0, 2.2), pos2(-2.5, 7.0), pos2(-6.5, 6.5)], soft, st));
            if icon == Icon::PaintModel {
                pen.circle_stroke(pos2(3.5, 4.0), 3.2, thin);
            }
        }
        Icon::Eraser => {
            pen.add(Shape::closed_line(vec![pos2(-8.0, 2.0), pos2(0.0, -6.0), pos2(7.0, 1.0), pos2(1.0, 7.0), pos2(-3.0, 7.0)], thin));
            pen.segment((-4.0, -2.0), (3.0, 5.0), thin);
            pen.segment((-3.0, 7.0), (8.0, 7.0), thin);
        }
        Icon::Bucket => {
            pen.add(Shape::closed_line(vec![pos2(-6.0, -2.5), pos2(5.0, -2.5), pos2(3.5, 7.0), pos2(-4.5, 7.0)], thin));
            pen.add(Shape::line(vec![pos2(-6.0, -2.5), pos2(-0.5, -8.0), pos2(5.0, -2.5)], thin));
            pen.rect_filled(Rect::from_min_max(pos2(-5.0, 2.0), pos2(4.2, 6.5)), 0.0, soft);
        }
        Icon::Eyedropper => {
            // Bulb, collar, glass tube and a drop at the tip (QA-0142).
            pen.segment((4.0, -4.0), (6.0, -6.0), Stroke::new(3.6, col));
            pen.segment((1.5, -1.5), (4.5, -4.5), Stroke::new(1.6, col));
            pen.segment((2.5, -5.5), (5.5, -2.5), Stroke::new(1.6, col));
            pen.segment((-4.5, 4.5), (1.5, -1.5), Stroke::new(2.4, col.gamma_multiply(0.7)));
            pen.circle_filled(pos2(-6.0, 6.0), 1.2, col);
        }
        Icon::Pen => {
            pen.add(Shape::closed_line(vec![pos2(-7.0, 7.0), pos2(-6.0, 2.5), pos2(3.0, -6.5), pos2(6.5, -3.0), pos2(-2.5, 6.0)], thin));
            pen.segment((0.5, -4.0), (4.0, -0.5), thin);
        }
        Icon::PenNib => {
            pen.add(Shape::closed_line(vec![pos2(0.0, 8.0), pos2(-5.0, -0.5), pos2(-3.0, -7.5), pos2(3.0, -7.5), pos2(5.0, -0.5)], thin));
            pen.segment((0.0, 8.0), (0.0, 1.0), thin);
            pen.circle_filled(pos2(0.0, -0.5), 1.5, col);
        }
        Icon::Highlighter => {
            pen.shape(&[(-3.5, -0.5), (3.0, -7.0), (6.5, -3.5), (0.0, 3.0)], soft, st);
            pen.shape(&[(-3.5, -0.5), (0.0, 3.0), (-4.5, 4.0)], col, thin);
            pen.line(&[(-6.5, 6.8), (6.5, 6.8)], Stroke::new(2.0, col));
        }
        Icon::Knife => {
            pen.segment((-7.0, 7.0), (-2.0, 2.0), Stroke::new(2.4, col));
            pen.segment((-2.0, 2.0), (7.0, -7.0), st);
            pen.segment((-2.0, 2.0), (2.0, 3.5), thin);
            pen.segment((2.0, 3.5), (7.0, -7.0), thin);
        }
        Icon::PaintDots => {
            // Three paint dots, fading out: the colour wheel's stand-in in the Docks menu.
            for (x, y, alpha) in [(-3.5f32, -3.0f32, 255u8), (3.5, -3.0, 170), (0.0, 3.5, 90)] {
                pen.circle_filled(pos2(x, y), 3.2, faded(col, alpha));
            }
        }
        Icon::VertexColour => {
            pen.add(Shape::closed_line(vec![pos2(0.0, -6.5), pos2(6.5, 5.5), pos2(-6.5, 5.5)], thin));
            pen.circle_filled(pos2(0.0, -6.5), 2.3, GROUP_1);
            pen.circle_filled(pos2(6.5, 5.5), 2.3, GROUP_4);
            pen.circle_filled(pos2(-6.5, 5.5), 2.3, GROUP_6);
        }
        Icon::Liquid => {
            let mut v = vec![pos2(0.0, -8.0)];
            v.extend(arc_points(0.0, 2.2, 5.2, -0.45, PI + 0.45).into_iter().rev());
            pen.add(Shape::convex_polygon(v, soft, st));
            pen.circle_filled(pos2(-1.8, 3.2), 1.1, faded(col, 160));
        }
        Icon::Mask => {
            pen.rect_stroke(Rect::from_center_size(Pos2::ZERO, vec2(15.0, 12.0)), 1.0, st, StrokeKind::Inside);
            pen.circle_filled(Pos2::ZERO, 4.2, soft);
            pen.circle_stroke(Pos2::ZERO, 4.2, thin);
        }
        Icon::Opacity => {
            pen.frame(-6.5, -6.5, 13.0, 13.0, 1.0, st);
            for (x, y) in [(-5.4, -5.4), (-1.8, -1.8), (-5.4, 1.8), (-1.8, 5.4 - 3.6), (1.8, 1.8), (1.8, -5.4)] {
                pen.block(x, y, 3.6, 3.6, 1.0, faded(col, 130));
            }
        }
        Icon::Blend => {
            pen.circle_filled(pos2(-2.5, 0.0), 4.8, faded(col, 110));
            pen.circle_stroke(pos2(2.5, 0.0), 4.8, thin);
        }
        Icon::Outline => {
            // A solid shape with a line around it.
            pen.rect_filled(Rect::from_center_size(Pos2::ZERO, vec2(7.0, 7.0)), 0.0, col);
            pen.rect_stroke(Rect::from_center_size(Pos2::ZERO, vec2(14.0, 14.0)), 0.0, st, StrokeKind::Inside);
        }
        Icon::Flame => {
            pen.add(Shape::closed_line(
                vec![
                    pos2(0.5, -7.5),
                    pos2(4.5, -2.0),
                    pos2(5.0, 2.5),
                    pos2(2.5, 6.5),
                    pos2(-2.5, 6.5),
                    pos2(-5.0, 2.5),
                    pos2(-3.5, -1.5),
                    pos2(-1.5, 0.0),
                ],
                st,
            ));
            pen.add(Shape::line(vec![pos2(-1.5, 6.0), pos2(-1.0, 3.5), pos2(0.5, 1.5), pos2(1.8, 4.0), pos2(1.5, 6.0)], thin));
        }
        Icon::Effect => {
            pen.add(Shape::convex_polygon(
                vec![
                    pos2(0.0, -8.0),
                    pos2(1.9, -1.9),
                    pos2(8.0, 0.0),
                    pos2(1.9, 1.9),
                    pos2(0.0, 8.0),
                    pos2(-1.9, 1.9),
                    pos2(-8.0, 0.0),
                    pos2(-1.9, -1.9),
                ],
                soft,
                thin,
            ));
            pen.circle_filled(pos2(5.5, -5.5), 1.2, col);
        }
        Icon::EffectLayer => {
            pen.rect_stroke(Rect::from_min_size(pos2(-8.0, -1.0), vec2(16.0, 7.5)), 1.0, thin, StrokeKind::Inside);
            pen.add(Shape::convex_polygon(
                vec![
                    pos2(0.0, -8.5),
                    pos2(1.4, -4.4),
                    pos2(5.5, -3.0),
                    pos2(1.4, -1.6),
                    pos2(0.0, 2.5),
                    pos2(-1.4, -1.6),
                    pos2(-5.5, -3.0),
                    pos2(-1.4, -4.4),
                ],
                soft,
                st,
            ));
        }
        Icon::Layers => {
            for (k, o) in [4.0f32, 0.0, -4.0].iter().enumerate() {
                let cl = if k == 2 { col } else { faded(col, 150) };
                pen.add(Shape::closed_line(
                    vec![pos2(0.0, o - 3.2), pos2(7.5, *o), pos2(0.0, o + 3.2), pos2(-7.5, *o)],
                    Stroke::new(1.2, cl),
                ));
            }
        }
        Icon::Paper => {
            pen.add(Shape::closed_line(vec![pos2(-6.0, -7.0), pos2(3.0, -7.0), pos2(6.0, -4.0), pos2(6.0, 7.0), pos2(-6.0, 7.0)], thin));
            pen.segment((3.0, -7.0), (3.0, -4.0), thin);
            pen.segment((3.0, -4.0), (6.0, -4.0), thin);
            for (x, y) in [(-3.0f32, -1.0f32), (1.0, 1.5), (-2.0, 4.0), (2.5, 4.8)] {
                pen.circle_filled(pos2(x, y), 0.9, col);
            }
        }
        Icon::Pressure => {
            pen.add(Shape::closed_line(vec![pos2(-2.0, -1.0), pos2(-4.5, -7.0), pos2(4.5, -7.0), pos2(2.0, -1.0)], thin));
            pen.segment((0.0, -1.0), (0.0, 3.0), thin);
            pen.segment((0.0, 7.5), (0.0, 3.5), st);
            pen.add(Shape::line(vec![pos2(-3.0, 5.0), pos2(0.0, 7.8), pos2(3.0, 5.0)], st));
            pen.segment((-6.0, 3.0), (6.0, 3.0), thin);
        }
        Icon::Tilt => {
            pen.segment((-6.0, 6.0), (-5.0, 3.0), st);
            pen.segment((-6.0, 6.0), (-3.0, 5.0), st);
            pen.segment((-5.0, 3.0), (1.0, -3.0), st);
            pen.segment((-3.0, 5.0), (3.0, -1.0), st);
            pen.segment((1.0, -3.0), (3.0, -1.0), st);
            pen.add(Shape::line(arc_points(-6.0, 6.0, 11.0, -PI * 0.5, -PI * 0.2), st));
        }
        Icon::Radial => {
            pen.circle_filled(pos2(0.0, 0.0), 1.6, col);
            for k in 0..6 {
                let t = k as f32 * TAU / 6.0 - FRAC_PI_2;
                pen.segment((3.0 * t.cos(), 3.0 * t.sin()), (7.5 * t.cos(), 7.5 * t.sin()), st);
            }
        }
        Icon::Kaleidoscope => {
            pen.add(Shape::closed_line(
                vec![pos2(0.0, -7.5), pos2(6.5, -3.75), pos2(6.5, 3.75), pos2(0.0, 7.5), pos2(-6.5, 3.75), pos2(-6.5, -3.75)],
                thin,
            ));
            for k in 0..3 {
                let t = k as f32 * PI / 3.0 - FRAC_PI_2;
                pen.segment((-7.0 * t.cos(), -7.0 * t.sin()), (7.0 * t.cos(), 7.0 * t.sin()), thin);
            }
            pen.circle_filled(pos2(0.0, 0.0), 1.5, col);
        }
        Icon::Wrap => {
            pen.rect_stroke(Rect::from_min_size(pos2(-4.0, -4.0), vec2(8.0, 8.0)), 0.0, thin, StrokeKind::Inside);
            for (dx, dy) in [(-8.0f32, 0.0f32), (8.0, 0.0), (0.0, -8.0), (0.0, 8.0)] {
                pen.rect_stroke(
                    Rect::from_min_size(pos2(-4.0 + dx, -4.0 + dy), vec2(8.0, 8.0)),
                    0.0,
                    Stroke::new(1.0, soft),
                    StrokeKind::Inside,
                );
            }
            pen.segment((-2.0, 0.0), (2.0, 0.0), st);
        }
        Icon::Mirror => {
            pen.segment((0.0, -8.0), (0.0, 8.0), thin);
            pen.segment((-2.5, -5.0), (-2.5, 5.0), st);
            pen.segment((-2.5, 5.0), (-7.0, 5.0), st);
            pen.segment((-7.0, 5.0), (-2.5, -5.0), st);
            pen.segment((2.5, -5.0), (2.5, 5.0), thin);
            pen.segment((2.5, 5.0), (7.0, 5.0), thin);
            pen.segment((7.0, 5.0), (2.5, -5.0), thin);
        }
        Icon::Flip => {
            pen.segment((0.0, -8.0), (0.0, 8.0), thin);
            pen.line(&[(-4.5, -3.5), (-8.0, 0.0), (-4.5, 3.5)], st);
            pen.line(&[(4.5, -3.5), (8.0, 0.0), (4.5, 3.5)], st);
            pen.segment((-8.0, 0.0), (-2.5, 0.0), st);
            pen.segment((2.5, 0.0), (8.0, 0.0), st);
        }
        Icon::Silhouette => {
            pen.circle_filled(pos2(0.0, -3.5), 3.5, col);
            let mut shoulders = arc_points(0.0, 8.0, 7.0, PI, TAU);
            shoulders.push(pos2(7.0, 8.0));
            pen.add(Shape::convex_polygon(shoulders, col, Stroke::NONE));
        }
        Icon::Saturation => {
            pen.add(Shape::convex_polygon(arc_points(0.0, 0.0, 7.0, -PI * 0.5, PI * 0.5), col, Stroke::NONE));
            pen.circle_stroke(Pos2::ZERO, 7.0, st);
        }
        Icon::ColourBlind => {
            pen.circle_filled(pos2(-3.0, 0.0), 5.0, soft);
            pen.circle_stroke(pos2(-3.0, 0.0), 5.0, st);
            pen.circle_stroke(pos2(3.0, 0.0), 5.0, st);
        }
        Icon::Variations => {
            pen.frame(-8.0, -5.0, 4.5, 10.0, 1.0, thin);
            pen.block(-2.5, -7.0, 5.0, 14.0, 1.0, col);
            pen.frame(3.5, -5.0, 4.5, 10.0, 1.0, thin);
        }
        Icon::MirrorDown => {
            pen.segment((-8.0, 0.0), (8.0, 0.0), thin);
            pen.segment((-5.0, -2.5), (5.0, -2.5), st);
            pen.segment((5.0, -2.5), (5.0, -7.0), st);
            pen.segment((5.0, -7.0), (-5.0, -2.5), st);
            pen.segment((-5.0, 2.5), (5.0, 2.5), thin);
            pen.segment((5.0, 2.5), (5.0, 7.0), thin);
            pen.segment((5.0, 7.0), (-5.0, 2.5), thin);
        }
        Icon::Gradient => {
            let strip = Rect::from_min_max(pos2(-7.5, -5.5), pos2(7.5, 5.5));
            let mut mesh = Mesh::default();
            for (x, ink) in [(strip.left(), faded(col, 0)), (strip.right(), col)] {
                mesh.colored_vertex(pos2(x, strip.top()), ink);
                mesh.colored_vertex(pos2(x, strip.bottom()), ink);
            }
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(1, 2, 3);
            pen.add(mesh);
            pen.rect_stroke(strip, 0.0, thin, StrokeKind::Inside);
        }
        Icon::SelectBox => {
            let (x, y) = (6.5, 5.5);
            let corners = [pos2(-x, -y), pos2(x, -y), pos2(x, y), pos2(-x, y), pos2(-x, -y)];
            pen.extend(Shape::dashed_line(&corners, st, 3.0, 3.0));
        }
        Icon::Lasso => {
            let rope = (0..24).map(|n| Vec2::angled(n as f32 / 24.0 * TAU)).map(|at| pos2(at.x * 6.5, at.y * 4.5 - 1.5));
            pen.add(Shape::closed_line(rope.collect(), st));
            pen.line(&[(-2.5, 2.7), (-4.5, 5.0), (-1.5, 7.0)], st);
        }
        Icon::Scribble => {
            pen.line(&[(-7.0, 2.0), (-2.5, -5.5), (-3.0, 4.5), (1.5, -5.0), (1.0, 5.5), (5.0, -3.0), (7.0, 3.5)], st);
        }
        Icon::Wand => {
            pen.segment((-6.5, 6.5), (1.0, -1.0), Stroke::new(2.4, col));
            pen.segment((0.0, -3.5), (7.0, -3.5), st);
            pen.segment((3.5, -7.0), (3.5, 0.0), st);
            pen.circle_filled(pos2(-1.0, -5.5), 1.0, col);
        }
        Icon::Diamond => {
            for far in [7.5, 3.5] {
                pen.ring(&[(0.0, -far), (far, 0.0), (0.0, far), (-far, 0.0)], thin);
            }
        }
        Icon::Polygon => {
            let q = [pos2(-7.0, 5.0), pos2(-5.0, -6.0), pos2(3.0, -4.0), pos2(7.0, 2.0), pos2(1.0, 6.5)];
            pen.add(Shape::closed_line(q.to_vec(), st));
            for v in q {
                pen.circle_filled(v, 1.7, col);
            }
        }
        Icon::Rect => {
            pen.frame(-6.5, -5.0, 13.0, 10.0, 0.0, thin);
            for (x, y) in [(-8.0, -6.5), (5.0, -6.5), (-8.0, 3.5), (5.0, 3.5)] {
                pen.block(x, y, 3.0, 3.0, 1.0, col);
            }
        }
        Icon::Ellipse => {
            pen.circle_stroke(pos2(0.0, 0.0), 7.0, st);
            pen.circle_filled(pos2(0.0, 0.0), 1.2, col);
        }
        Icon::Pixels => {
            pen.block(-5.5, -5.5, 5.0, 5.0, 1.0, col);
            pen.block(0.5, 0.5, 5.0, 5.0, 1.0, col);
            pen.frame(0.5, -5.5, 5.0, 5.0, 0.5, thin);
            pen.frame(-5.5, 0.5, 5.0, 5.0, 0.5, thin);
        }
        Icon::Grid => {
            for k in [-4.0f32, 0.0, 4.0] {
                pen.segment((k, -7.0), (k, 7.0), thin);
                pen.segment((-7.0, k), (7.0, k), thin);
            }
        }
        Icon::Snap => {
            pen.line(&[(-3.2, -7.0), (-3.2, 0.5)], st);
            pen.line(&[(3.2, -7.0), (3.2, 0.5)], st);
            pen.arc(0.0, 0.5, 3.2, 0.0, PI, st);
            pen.line(&[(-6.6, -7.0), (-6.6, 0.5)], st);
            pen.line(&[(6.6, -7.0), (6.6, 0.5)], st);
            pen.arc(0.0, 0.5, 6.6, 0.0, PI, st);
            pen.block(-6.6, -7.0, 3.4, 3.4, 1.0, col);
            pen.block(3.2, -7.0, 3.4, 3.4, 1.0, col);
        }
        Icon::SnapEdges => {
            pen.line(&[(0.0, -7.5), (0.0, 7.5)], thin);
            pen.frame(-6.5, -6.0, 6.5, 4.5, 0.0, st);
            pen.frame(0.0, 1.5, 6.5, 4.5, 0.0, st);
        }
        Icon::SnapSurface => {
            pen.line(&[(-7.5, 6.5), (7.5, 6.5)], st);
            pen.frame(-3.5, -1.5, 7.0, 7.0, 0.5, st);
            pen.line(&[(0.0, -7.5), (0.0, -3.4)], thin);
            pen.line(&[(-2.0, -5.2), (0.0, -3.2), (2.0, -5.2)], thin);
        }
        Icon::Rulers => {
            pen.line(&[(7.0, -6.8), (-6.8, -6.8), (-6.8, 7.0)], st);
            for k in [-2.8, 1.0, 4.8] {
                pen.line(&[(k, -6.8), (k, -3.6)], thin);
                pen.line(&[(-6.8, k), (-3.6, k)], thin);
            }
        }
        Icon::Pencil => {
            pen.shape(&[(-7.0, 7.0), (-5.8, 2.6), (3.2, -6.4), (6.4, -3.2), (-2.6, 5.8)], soft, st);
            pen.line(&[(1.0, -4.2), (4.2, -1.0)], thin);
            pen.line(&[(-5.8, 2.6), (-2.6, 5.8)], thin);
        }
        Icon::Line => {
            pen.segment((-5.0, 5.0), (5.0, -5.0), st);
            pen.block(-7.5, 3.5, -3.5, 7.5, 0.5, col);
            pen.block(3.5, -7.5, 7.5, -3.5, 0.5, col);
        }
        Icon::Guides => {
            pen.rect_stroke(Rect::from_min_size(pos2(-5.5, -5.5), vec2(11.0, 11.0)), 1.0, thin, StrokeKind::Inside);
            pen.segment((-2.0, -8.0), (-2.0, 8.0), st);
            pen.segment((-8.0, 2.0), (8.0, 2.0), st);
        }
        Icon::Measure => {
            pen.rect_stroke(Rect::from_min_size(pos2(-8.0, -3.0), vec2(16.0, 6.0)), 1.0, st, StrokeKind::Inside);
            for k in 0..5 {
                let x = -6.0 + k as f32 * 3.0;
                pen.segment((x, -3.0), (x, if k % 2 == 0 { 0.5 } else { -0.8 }), thin);
            }
        }
        Icon::Scatter => {
            for (x, y, r) in
                [(-5.0f32, -4.0f32, 1.8f32), (3.0, -6.0, 1.4), (6.0, 1.0, 1.8), (-1.0, 2.0, 2.2), (-6.5, 5.0, 1.3), (3.5, 6.0, 1.3)]
            {
                pen.circle_filled(pos2(x, y), r, col);
            }
        }
        Icon::Hand => {
            let palm =
                [(-3.6, 1.0), (-3.6, -4.4), (-1.2, -6.4), (1.2, -6.4), (3.6, -5.2), (5.6, -2.6), (5.6, 2.4), (3.0, 7.0), (-1.6, 7.0)];
            pen.line(&palm[1..], st);
            pen.line(&[(-1.6, 7.0), (-6.4, 1.6), (-5.0, 0.2), (-3.6, 1.4), (-3.6, -4.6)], st);
            for x in [-1.2, 1.2, 3.6] {
                pen.line(&[(x, -5.2), (x, -0.6)], thin);
            }
        }
        _ => return false,
    }
    true
}
