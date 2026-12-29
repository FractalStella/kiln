//! What a module is about.
use super::{Icon, pen::Pen};
use crate::colours::faded;
use egui::*;

/// Draws `icon`, or answers false when it is in another file.
pub(super) fn draw(icon: Icon, pen: &mut Pen) -> bool {
    let col = pen.col;
    let st = Stroke::new(1.6, col);
    match icon {
        Icon::Rig => {
            pen.circle_stroke(pos2(-6.0, 6.0), 3.0, st);
            pen.circle_stroke(pos2(6.0, -6.0), 2.4, st);
            pen.segment((-4.0, 4.0), (4.0, -4.0), st);
            pen.segment((1.0, 8.0), (7.0, 4.0), st);
        }
        Icon::Build => {
            pen.add(Shape::closed_line(
                vec![pos2(0.0, -9.0), pos2(8.0, -4.5), pos2(8.0, 4.5), pos2(0.0, 9.0), pos2(-8.0, 4.5), pos2(-8.0, -4.5)],
                st,
            ));
            pen.segment((0.0, 0.0), (0.0, 9.0), st);
            pen.segment((0.0, 0.0), (8.0, -4.5), st);
            pen.segment((0.0, 0.0), (-8.0, -4.5), st);
        }
        Icon::Sun => {
            pen.circle_stroke(pos2(0.0, 1.0), 4.2, st);
            for k in 0..8 {
                let t = k as f32 * std::f32::consts::FRAC_PI_4;
                pen.segment((t.cos() * 6.5, 1.0 + t.sin() * 6.5), (t.cos() * 9.0, 1.0 + t.sin() * 9.0), st);
            }
        }
        Icon::Animate => {
            pen.segment((-9.0, 5.0), (9.0, 5.0), st);
            for x in [-6.0f32, 0.0, 6.0] {
                pen.add(Shape::convex_polygon(
                    vec![pos2(x, -4.0), pos2(x + 3.0, -1.0), pos2(x, 2.0), pos2(x - 3.0, -1.0)],
                    if x == 0.0 { col } else { faded(col, 120) },
                    st,
                ));
            }
        }
        Icon::Generate => {
            let pts: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let x = -9.0 + i as f32 * 1.125;
                    pos2(x, (i as f32 * 0.9).sin() * 4.0 * (1.0 - (i as f32 - 8.0).abs() / 12.0))
                })
                .collect();
            pen.add(Shape::line(pts, st));
            for (x, y) in [(-6.0, 7.0), (0.0, -8.0), (6.0, 7.0)] {
                pen.circle_filled(pos2(x, y), 1.4, col);
            }
        }
        Icon::Patterns => {
            for (i, j) in [(0, 0), (1, 1)] {
                pen.rect_filled(Rect::from_min_size(pos2(-8.0 + i as f32 * 8.5, -8.0 + j as f32 * 8.5), vec2(7.5, 7.5)), 0.0, col);
            }
            for (i, j) in [(1, 0), (0, 1)] {
                pen.rect_stroke(
                    Rect::from_min_size(pos2(-8.0 + i as f32 * 8.5, -8.0 + j as f32 * 8.5), vec2(7.5, 7.5)),
                    0.0,
                    st,
                    StrokeKind::Inside,
                );
            }
        }
        Icon::Shaders => {
            pen.circle_stroke(pos2(0.0, 0.0), 8.0, st);
            pen.add(Shape::line(
                (0..=6)
                    .map(|i| {
                        let t = 3.6 + i as f32 * 0.35;
                        pos2(t.cos() * 5.0, t.sin() * 5.0)
                    })
                    .collect(),
                Stroke::new(1.4, col),
            ));
            pen.circle_filled(pos2(-2.5, -2.5), 1.4, col);
        }
        Icon::Nodes => {
            pen.rect_stroke(Rect::from_min_size(pos2(-9.0, -8.0), vec2(7.0, 5.0)), 1.0, st, StrokeKind::Inside);
            pen.rect_stroke(Rect::from_min_size(pos2(2.0, 3.0), vec2(7.0, 5.0)), 1.0, st, StrokeKind::Inside);
            pen.add(Shape::line(vec![pos2(-2.0, -5.5), pos2(1.0, -5.5), pos2(0.0, 5.5), pos2(2.0, 5.5)], Stroke::new(1.2, col)));
        }
        Icon::Dialogue => {
            pen.add(Shape::closed_line(
                vec![pos2(-9.0, -7.0), pos2(9.0, -7.0), pos2(9.0, 3.0), pos2(0.0, 3.0), pos2(-5.0, 8.0), pos2(-4.0, 3.0), pos2(-9.0, 3.0)],
                st,
            ));
            for x in [-4.0, 0.0, 4.0] {
                pen.circle_filled(pos2(x, -2.0), 1.1, col);
            }
        }
        Icon::Music => {
            pen.add(Shape::ellipse_filled(pos2(-3.0, 6.0), vec2(4.0, 3.0), col));
            pen.segment((0.5, 6.0), (0.5, -8.0), st);
            pen.segment((0.5, -8.0), (7.0, -4.0), st);
        }
        Icon::Microphone => {
            pen.rect_stroke(Rect::from_min_size(pos2(-3.5, -9.0), vec2(7.0, 11.0)), 3.5, st, StrokeKind::Inside);
            pen.segment((-6.5, -1.0), (-6.5, 1.0), st);
            pen.segment((6.5, -1.0), (6.5, 1.0), st);
            pen.add(Shape::line(vec![pos2(-6.5, 1.0), pos2(-4.5, 4.5), pos2(0.0, 5.5), pos2(4.5, 4.5), pos2(6.5, 1.0)], st));
            pen.segment((0.0, 5.5), (0.0, 9.0), st);
            pen.segment((-4.0, 9.0), (4.0, 9.0), st);
        }
        Icon::Tracks => {
            for (i, (x, w)) in [(-9.0f32, 7.0f32), (-1.0, 10.0), (-6.0, 6.0)].iter().enumerate() {
                pen.rect_filled(Rect::from_min_size(pos2(*x, -8.0 + i as f32 * 6.0), vec2(*w, 4.0)), 1.0, col);
            }
            pen.segment((3.0, -9.0), (3.0, 9.0), st);
        }
        Icon::Font => {
            pen.segment((-8.0, 7.0), (-2.5, -8.0), st);
            pen.segment((-2.5, -8.0), (3.0, 7.0), st);
            pen.segment((-6.0, 2.0), (1.0, 2.0), st);
            pen.circle_stroke(pos2(6.5, 4.0), 2.6, st);
            pen.segment((9.2, 1.0), (9.2, 7.0), st);
        }
        Icon::Library => {
            for (i, (h, w)) in [(15.0, 4.5), (11.0, 4.5), (17.0, 4.5)].iter().enumerate() {
                let x = -8.0 + i as f32 * 6.0;
                pen.rect_stroke(Rect::from_min_size(pos2(x, 8.0 - h), vec2(*w, *h)), 0.0, st, StrokeKind::Inside);
            }
        }
        _ => return false,
    }
    // These are drawn larger than the other icons.
    pen.scale(0.85);
    true
}
