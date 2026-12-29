//! Playing, debugging and animation.
use super::{
    Icon,
    pen::{Pen, arc_points},
};
use crate::colours::faded;
use egui::*;
use std::f32::consts::{PI, TAU};

/// Draws `icon`, or answers false when it is in another file.
pub(super) fn draw(icon: Icon, pen: &mut Pen) -> bool {
    let &mut Pen { st, thin, soft, col, .. } = pen;
    match icon {
        Icon::Play => {
            pen.add(Shape::convex_polygon(vec![pos2(-4.5, -6.5), pos2(6.0, 0.0), pos2(-4.5, 6.5)], col, Stroke::NONE));
        }
        Icon::PlayScene => {
            pen.rect_stroke(Rect::from_center_size(Pos2::ZERO, vec2(17.0, 15.0)), 2.0, st, StrokeKind::Inside);
            pen.segment((-8.0, -3.5), (8.0, -3.5), thin);
            pen.add(Shape::convex_polygon(vec![pos2(-2.5, -1.0), pos2(3.5, 2.3), pos2(-2.5, 5.6)], col, Stroke::NONE));
        }
        Icon::Record => {
            pen.circle_stroke(Pos2::ZERO, 6.5, thin);
            pen.circle_filled(Pos2::ZERO, 4.0, col);
        }
        Icon::Stop => {
            pen.rect_filled(Rect::from_center_size(Pos2::ZERO, vec2(11.0, 11.0)), 0.0, col);
        }
        Icon::Pause => {
            for x in [-3.5f32, 3.5] {
                pen.rect_filled(Rect::from_center_size(pos2(x, 0.0), vec2(3.6, 12.0)), 1.0, col);
            }
        }
        Icon::StepFrame => {
            pen.add(Shape::convex_polygon(vec![pos2(-2.5, -6.0), pos2(6.0, 0.0), pos2(-2.5, 6.0)], col, Stroke::NONE));
            pen.rect_filled(Rect::from_center_size(pos2(-5.0, 0.0), vec2(3.0, 12.0)), 1.0, col);
        }
        Icon::StepInto => {
            pen.segment((0.0, -8.0), (0.0, 0.0), st);
            pen.add(Shape::line(vec![pos2(-4.0, -4.0), pos2(0.0, 0.5), pos2(4.0, -4.0)], st));
            pen.circle_filled(pos2(0.0, 5.5), 2.4, col);
        }
        Icon::StepOut => {
            pen.segment((0.0, 1.0), (0.0, -7.0), st);
            pen.add(Shape::line(vec![pos2(-4.0, -3.0), pos2(0.0, -7.5), pos2(4.0, -3.0)], st));
            pen.circle_filled(pos2(0.0, 5.5), 2.4, col);
        }
        Icon::StepOver => {
            pen.add(Shape::line(arc_points(0.0, 1.0, 6.5, PI, TAU), st));
            pen.add(Shape::line(vec![pos2(2.8, -1.0), pos2(6.5, 1.5), pos2(8.5, -2.8)], st));
            pen.circle_filled(pos2(0.0, 5.0), 2.4, col);
        }
        Icon::SkipStart | Icon::SkipEnd => {
            let way = if icon == Icon::SkipEnd { 1.0 } else { -1.0 };
            pen.shape(&[(way * -5.5, -5.5), (way * -5.5, 5.5), (way * 3.0, 0.0)], col, Stroke::NONE);
            pen.line(&[(way * 5.0, -5.5), (way * 5.0, 5.5)], Stroke::new(2.0, col));
        }
        Icon::FrameBack | Icon::FrameOn => {
            let way = if icon == Icon::FrameOn { 1.0 } else { -1.0 };
            pen.shape(&[(way * -4.0, -4.8), (way * -4.0, 4.8), (way * 4.0, 0.0)], col, Stroke::NONE);
        }
        Icon::Key => {
            pen.add(Shape::convex_polygon(vec![pos2(0.0, -6.5), pos2(5.5, 0.0), pos2(0.0, 6.5), pos2(-5.5, 0.0)], soft, st));
        }
        Icon::KeyBefore | Icon::KeyAfter => {
            let way = if icon == Icon::KeyAfter { 1.0 } else { -1.0 };
            pen.shape(&[(way * 0.0, -4.8), (way * 0.0, 4.8), (way * 8.0, 0.0)], col, Stroke::NONE);
            pen.shape(&[(way * -4.0, -4.0), (0.0, 0.0), (way * -4.0, 4.0), (way * -8.0, 0.0)], col, Stroke::NONE);
        }
        Icon::Curve => {
            pen.add(Shape::line(
                (0..=16)
                    .map(|i| {
                        let t = i as f32 / 16.0;
                        pos2(-7.0 + 14.0 * t, 6.0 - 12.0 * (t * t * (3.0 - 2.0 * t)))
                    })
                    .collect(),
                st,
            ));
            pen.circle_filled(pos2(-7.0, 6.0), 1.6, col);
            pen.circle_filled(pos2(7.0, -6.0), 1.6, col);
        }
        Icon::KeyRows => {
            for (i, y) in [-5.5f32, 0.0, 5.5].iter().enumerate() {
                pen.segment((-8.0, *y), (8.0, *y), Stroke::new(1.0, faded(col, 90)));
                let x = [-3.5f32, 2.5, -0.5][i];
                pen.add(Shape::convex_polygon(
                    vec![pos2(x, y - 2.8), pos2(x + 2.8, *y), pos2(x, y + 2.8), pos2(x - 2.8, *y)],
                    col,
                    Stroke::NONE,
                ));
            }
        }
        Icon::OnionSkin => {
            pen.circle_stroke(pos2(-3.0, 0.0), 5.2, Stroke::new(1.2, faded(col, 120)));
            pen.circle_stroke(pos2(3.0, 0.0), 5.2, st);
        }
        Icon::Clip => {
            pen.add(Shape::closed_line(vec![pos2(-7.0, -6.0), pos2(7.0, -6.0), pos2(7.0, 6.0), pos2(-7.0, 6.0)], thin));
            for k in 0..4 {
                let t = k as f32 / 4.0;
                let (x0, y0) = (-9.0 + 18.0 * t, 9.0 - 18.0 * t);
                pen.segment((x0, y0), (x0 + 2.6, y0 - 2.6), st);
            }
        }
        Icon::Volume | Icon::Mute => {
            pen.add(Shape::convex_polygon(
                vec![pos2(-8.0, -3.0), pos2(-4.0, -3.0), pos2(1.0, -7.5), pos2(1.0, 7.5), pos2(-4.0, 3.0), pos2(-8.0, 3.0)],
                soft,
                st,
            ));
            if icon == Icon::Mute {
                pen.segment((4.0, -4.0), (9.0, 4.0), st);
                pen.segment((9.0, -4.0), (4.0, 4.0), st);
            } else {
                pen.add(Shape::line(arc_points(1.5, 0.0, 4.5, -0.9, 0.9), st));
                pen.add(Shape::line(arc_points(1.5, 0.0, 8.0, -0.9, 0.9), st));
            }
        }
        Icon::Drive => {
            // A slider and its handle: one value drives another.
            pen.segment((-6.5, 0.0), (6.5, 0.0), st);
            pen.rect_filled(Rect::from_center_size(pos2(2.0, 0.0), vec2(4.0, 9.0)), 0.0, col);
        }
        Icon::Wind => {
            for (y, len) in [(-4.5f32, 12.0f32), (0.0, 15.0), (4.5, 10.0)] {
                pen.add(Shape::line(
                    (0..=10)
                        .map(|i| {
                            let t = i as f32 / 10.0;
                            pos2(-7.5 + len * t, y - (t * 5.0).sin() * 1.4)
                        })
                        .collect(),
                    st,
                ));
            }
            pen.circle_filled(pos2(6.0, -4.5), 1.1, col);
        }
        Icon::Physics => {
            pen.add(Shape::line(
                (0..=14)
                    .map(|i| {
                        let t = i as f32 / 14.0;
                        pos2(-7.0 + 14.0 * t, (t * 3.0 * PI).sin() * 4.5 * (1.0 - t * 0.5))
                    })
                    .collect(),
                st,
            ));
        }
        _ => return false,
    }
    true
}
