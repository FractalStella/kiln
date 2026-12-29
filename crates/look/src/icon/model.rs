//! Models, bones and levels.
use super::{
    Icon,
    pen::{Pen, arc_points},
};
use crate::colours::faded;
use egui::*;
use std::f32::consts::PI;

/// Draws `icon`, or answers false when it is in another file.
pub(super) fn draw(icon: Icon, pen: &mut Pen) -> bool {
    let &mut Pen { st, thin, soft, col, .. } = pen;
    match icon {
        Icon::Cube | Icon::WireCube => {
            let (f, t, r) = (
                [pos2(-6.0, -2.0), pos2(1.0, -2.0), pos2(1.0, 6.0), pos2(-6.0, 6.0)],
                [pos2(-6.0, -2.0), pos2(-2.0, -6.5), pos2(5.0, -6.5), pos2(1.0, -2.0)],
                [pos2(1.0, -2.0), pos2(5.0, -6.5), pos2(5.0, 1.5), pos2(1.0, 6.0)],
            );
            if icon == Icon::Cube {
                pen.add(Shape::convex_polygon(f.to_vec(), soft, st));
                pen.add(Shape::convex_polygon(t.to_vec(), faded(col, 40), st));
                pen.add(Shape::convex_polygon(r.to_vec(), faded(col, 25), st));
            } else {
                for q in [f, t, r] {
                    pen.add(Shape::closed_line(q.to_vec(), thin));
                }
            }
        }
        Icon::Box => {
            pen.rect_filled(Rect::from_center_size(Pos2::ZERO, vec2(13.0, 10.0)), 0.0, faded(col, 40));
            pen.rect_stroke(Rect::from_center_size(Pos2::ZERO, vec2(13.0, 10.0)), 0.0, Stroke::new(1.3, col), StrokeKind::Inside);
        }
        Icon::Face => {
            pen.add(Shape::convex_polygon(vec![pos2(-6.0, -4.0), pos2(5.0, -6.0), pos2(6.0, 5.0), pos2(-5.0, 6.0)], faded(col, 120), thin));
        }
        Icon::Edge => {
            pen.add(Shape::closed_line(
                vec![pos2(-6.0, -4.0), pos2(5.0, -6.0), pos2(6.0, 5.0), pos2(-5.0, 6.0)],
                Stroke::new(1.0, faded(col, 90)),
            ));
            pen.segment((5.0, -6.0), (6.0, 5.0), Stroke::new(2.4, col));
        }
        Icon::Vertex => {
            pen.add(Shape::closed_line(
                vec![pos2(-6.0, -4.0), pos2(5.0, -6.0), pos2(6.0, 5.0), pos2(-5.0, 6.0)],
                Stroke::new(1.0, faded(col, 90)),
            ));
            for q in [pos2(-6.0, -4.0), pos2(5.0, -6.0), pos2(6.0, 5.0), pos2(-5.0, 6.0)] {
                pen.circle_filled(q, 2.0, col);
            }
        }
        Icon::Extrude => {
            pen.segment((-6.0, 6.0), (6.0, 6.0), st);
            pen.segment((-6.0, 6.0), (-6.0, 2.0), thin);
            pen.segment((6.0, 6.0), (6.0, 2.0), thin);
            pen.segment((-6.0, 2.0), (6.0, 2.0), thin);
            pen.segment((0.0, 2.0), (0.0, -7.0), st);
            pen.segment((0.0, -7.0), (-3.0, -4.0), st);
            pen.segment((0.0, -7.0), (3.0, -4.0), st);
        }
        Icon::Inset => {
            for (a, b, s) in [(6.5, 6.5, st), (3.0, 3.0, thin)] {
                pen.segment((-a, -b), (a, -b), s);
                pen.segment((a, -b), (a, b), s);
                pen.segment((a, b), (-a, b), s);
                pen.segment((-a, b), (-a, -b), s);
            }
        }
        Icon::Bevel => {
            pen.segment((-7.0, 6.0), (-1.0, 6.0), st);
            pen.segment((-1.0, 6.0), (6.0, -1.0), st);
            pen.segment((6.0, -1.0), (6.0, -7.0), st);
            pen.segment((-1.0, 6.0), (6.0, 6.0), thin);
            pen.segment((6.0, 6.0), (6.0, -1.0), thin);
        }
        Icon::LoopCut => {
            pen.segment((-6.5, -6.0), (6.5, -6.0), thin);
            pen.segment((-6.5, 6.0), (6.5, 6.0), thin);
            pen.segment((-6.5, -6.0), (-6.5, 6.0), thin);
            pen.segment((6.5, -6.0), (6.5, 6.0), thin);
            pen.segment((0.0, -8.0), (0.0, 8.0), st);
        }
        Icon::Subdivide => {
            pen.segment((-6.5, -6.5), (6.5, -6.5), st);
            pen.segment((6.5, -6.5), (6.5, 6.5), st);
            pen.segment((6.5, 6.5), (-6.5, 6.5), st);
            pen.segment((-6.5, 6.5), (-6.5, -6.5), st);
            pen.segment((0.0, -6.5), (0.0, 6.5), thin);
            pen.segment((-6.5, 0.0), (6.5, 0.0), thin);
        }
        Icon::Hole => {
            pen.segment((-6.5, -6.5), (6.5, -6.5), thin);
            pen.segment((6.5, -6.5), (6.5, 6.5), thin);
            pen.segment((6.5, 6.5), (-6.5, 6.5), thin);
            pen.segment((-6.5, 6.5), (-6.5, -6.5), thin);
            pen.circle_stroke(pos2(0.0, 0.0), 3.6, st);
        }
        Icon::Door => {
            pen.add(Shape::line(vec![pos2(-5.0, 7.0), pos2(-5.0, -7.0), pos2(5.0, -7.0), pos2(5.0, 7.0)], st));
            pen.segment((-7.5, 7.0), (7.5, 7.0), thin);
            pen.circle_filled(pos2(2.2, 0.5), 1.4, col);
        }
        Icon::Corridor => {
            pen.add(Shape::line(vec![pos2(-7.0, 7.0), pos2(-7.0, -7.0), pos2(7.0, -7.0)], st));
            pen.add(Shape::line(vec![pos2(0.0, 7.0), pos2(0.0, 0.0), pos2(7.0, 0.0)], st));
        }
        Icon::Room => {
            pen.add(Shape::line(vec![pos2(-7.0, -5.0), pos2(-7.0, 6.0), pos2(7.0, 6.0), pos2(7.0, -5.0)], st));
            pen.add(Shape::line(vec![pos2(-7.0, 6.0), pos2(-3.0, 2.0), pos2(3.0, 2.0), pos2(7.0, 6.0)], thin));
            pen.segment((-3.0, 2.0), (-3.0, -6.0), thin);
            pen.segment((3.0, 2.0), (3.0, -6.0), thin);
        }
        Icon::Uv => {
            pen.segment((-6.5, -6.5), (6.5, -6.5), thin);
            pen.segment((6.5, -6.5), (6.5, 6.5), thin);
            pen.segment((6.5, 6.5), (-6.5, 6.5), thin);
            pen.segment((-6.5, 6.5), (-6.5, -6.5), thin);
            pen.segment((-3.5, 3.5), (3.5, 2.0), st);
            pen.segment((3.5, 2.0), (1.5, -3.5), st);
            pen.segment((1.5, -3.5), (-3.5, 3.5), st);
        }
        Icon::Sculpt => {
            pen.add(Shape::line(
                (0..=14)
                    .map(|i| {
                        let t = i as f32 / 14.0;
                        pos2(-8.0 + 16.0 * t, 5.0 - (t * PI).sin().max(0.0).powf(1.6) * 9.0)
                    })
                    .collect(),
                st,
            ));
            pen.segment((-8.0, 6.0), (8.0, 6.0), thin);
        }
        Icon::Mesh => {
            pen.add(Shape::closed_line(vec![pos2(0.0, -7.5), pos2(7.5, 6.0), pos2(-7.5, 6.0)], st));
            pen.segment((-3.7, -0.8), (3.7, -0.8), thin);
            pen.segment((-3.7, -0.8), (0.0, 6.0), thin);
            pen.segment((3.7, -0.8), (0.0, 6.0), thin);
            for (x, y) in [(0.0, -7.5), (7.5, 6.0), (-7.5, 6.0)] {
                pen.circle_filled(pos2(x, y), 1.5, col);
            }
        }
        Icon::Wireframe => {
            pen.add(Shape::closed_line(vec![pos2(-7.0, -6.0), pos2(7.0, -6.0), pos2(7.0, 6.0), pos2(-7.0, 6.0)], thin));
            pen.segment((-7.0, -6.0), (7.0, 6.0), thin);
            pen.segment((0.0, -6.0), (0.0, 6.0), thin);
            pen.segment((-7.0, 0.0), (7.0, 0.0), thin);
            for (x, y) in [(-7.0, -6.0), (7.0, 6.0), (0.0, 0.0)] {
                pen.circle_filled(pos2(x, y), 1.5, col);
            }
        }
        Icon::Weights => {
            pen.circle_stroke(pos2(0.0, 0.0), 7.0, thin);
            pen.circle_filled(pos2(0.0, 0.0), 4.6, faded(col, 55));
            pen.circle_filled(pos2(0.0, 0.0), 2.4, col);
        }
        Icon::Bone => {
            pen.add(Shape::convex_polygon(vec![pos2(-6.0, 6.0), pos2(-2.2, 0.8), pos2(6.0, -6.0), pos2(0.8, 2.2)], soft, thin));
            pen.circle_filled(pos2(-6.0, 6.0), 2.4, col);
            pen.circle_stroke(pos2(6.0, -6.0), 1.6, thin);
        }
        Icon::Pose => {
            pen.circle_stroke(pos2(0.0, -5.5), 2.2, st);
            pen.segment((0.0, -3.2), (0.0, 2.5), st);
            pen.segment((0.0, -1.5), (-5.0, -4.0), st);
            pen.segment((0.0, -1.5), (5.0, 0.5), st);
            pen.segment((0.0, 2.5), (-3.5, 7.5), st);
            pen.segment((0.0, 2.5), (4.0, 7.0), st);
        }
        Icon::Pivot => {
            pen.circle_stroke(pos2(0.0, 0.0), 4.0, st);
            pen.segment((0.0, -8.0), (0.0, -5.0), st);
            pen.segment((0.0, 5.0), (0.0, 8.0), st);
            pen.segment((-8.0, 0.0), (-5.0, 0.0), st);
            pen.segment((5.0, 0.0), (8.0, 0.0), st);
            pen.circle_filled(pos2(0.0, 0.0), 1.2, col);
        }
        Icon::OwnPivot => {
            pen.frame(-6.5, -6.5, 13.0, 13.0, 1.0, thin);
            pen.dot(-3.4, 3.4, 2.4);
        }
        Icon::Centre => {
            pen.frame(-6.5, -6.5, 13.0, 13.0, 1.0, thin);
            pen.dot(0.0, 0.0, 2.4);
        }
        Icon::Axes => {
            pen.line(&[(-5.0, -7.0), (-5.0, 5.0), (7.0, 5.0)], st);
            pen.line(&[(-5.0, 5.0), (3.0, -3.0)], thin);
            pen.line(&[(-7.0, -5.0), (-5.0, -7.2), (-3.0, -5.0)], thin);
            pen.line(&[(5.0, 3.0), (7.2, 5.0), (5.0, 7.0)], thin);
        }
        Icon::Light => {
            pen.circle_stroke(pos2(0.0, -1.5), 4.2, st);
            pen.segment((-2.0, 3.6), (2.0, 3.6), thin);
            pen.segment((-1.5, 5.6), (1.5, 5.6), thin);
            for k in 0..5 {
                let t = -PI + 0.35 + k as f32 * 0.6;
                pen.line_segment([pos2(t.cos() * 6.0, -1.5 + t.sin() * 6.0), pos2(t.cos() * 7.8, -1.5 + t.sin() * 7.8)], thin);
            }
        }
        Icon::Fog => {
            pen.segment((-7.0, -4.0), (3.0, -4.0), st);
            pen.segment((-4.0, 0.0), (7.0, 0.0), st);
            pen.segment((-7.0, 4.0), (4.0, 4.0), st);
        }
        Icon::Camera => {
            pen.rect_stroke(Rect::from_center_size(pos2(-1.5, 0.0), vec2(11.0, 9.0)), 1.5, st, StrokeKind::Inside);
            pen.add(Shape::convex_polygon(vec![pos2(4.5, -1.5), pos2(8.5, -4.0), pos2(8.5, 4.0), pos2(4.5, 1.5)], soft, thin));
            pen.circle_filled(pos2(-1.5, 0.0), 1.7, col);
        }
        Icon::CameraView => {
            for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                pen.add(Shape::line(vec![pos2(sx * 7.5, sy * 3.0), pos2(sx * 7.5, sy * 5.5), pos2(sx * 4.5, sy * 5.5)], st));
            }
            pen.circle_stroke(Pos2::ZERO, 2.0, thin);
        }
        Icon::Anchor => {
            pen.circle_stroke(pos2(0.0, -5.0), 2.0, st);
            pen.segment((0.0, -3.0), (0.0, 6.0), st);
            pen.segment((-3.0, -0.5), (3.0, -0.5), thin);
            pen.add(Shape::line(arc_points(0.0, 1.0, 6.0, 0.2, PI - 0.2), st));
        }
        Icon::Collider => {
            pen.circle_stroke(Pos2::ZERO, 7.0, thin);
            pen.block(-3.4, -3.4, 6.8, 6.8, 1.0, soft);
            pen.frame(-3.4, -3.4, 6.8, 6.8, 0.5, st);
        }
        Icon::Trigger => {
            for (a0, b0) in [
                ((-7.0, -7.0), (-2.0, -7.0)),
                ((2.0, -7.0), (7.0, -7.0)),
                ((7.0, -7.0), (7.0, -2.0)),
                ((7.0, 2.0), (7.0, 7.0)),
                ((7.0, 7.0), (2.0, 7.0)),
                ((-2.0, 7.0), (-7.0, 7.0)),
                ((-7.0, 7.0), (-7.0, 2.0)),
                ((-7.0, -2.0), (-7.0, -7.0)),
            ] {
                pen.segment(a0, b0, st);
            }
            pen.circle_filled(Pos2::ZERO, 2.0, col);
        }
        Icon::Spawn => pen.shape(&[(0.0, -6.5), (5.0, 6.0), (0.0, 3.0), (-5.0, 6.0)], faded(col, 90), st),
        Icon::Decal => {
            pen.rect_stroke(Rect::from_center_size(Pos2::ZERO, vec2(14.0, 14.0)), 1.0, thin, StrokeKind::Inside);
            pen.circle_filled(pos2(-1.0, 1.0), 4.0, soft);
            pen.circle_stroke(pos2(-1.0, 1.0), 4.0, st);
            pen.circle_filled(pos2(4.0, -4.0), 1.4, col);
        }
        _ => return false,
    }
    true
}
