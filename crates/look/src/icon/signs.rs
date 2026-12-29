//! How something stands.
use super::{
    Icon,
    pen::{Pen, arc_points},
};
use egui::*;
use std::f32::consts::TAU;

/// Draws `icon`, or answers false when it is in another file.
pub(super) fn draw(icon: Icon, pen: &mut Pen) -> bool {
    let &mut Pen { st, thin, col, .. } = pen;
    match icon {
        Icon::Warning => {
            pen.add(Shape::closed_line(vec![pos2(0.0, -6.5), pos2(7.0, 5.5), pos2(-7.0, 5.5)], st));
            pen.segment((0.0, -2.0), (0.0, 1.5), st);
            pen.circle_filled(pos2(0.0, 3.6), 0.9, col);
        }
        Icon::Error => {
            pen.circle_stroke(Pos2::ZERO, 6.8, st);
            pen.line(&[(0.0, -3.8), (0.0, 0.8)], st);
            pen.dot(0.0, 3.6, 1.1);
        }
        Icon::Empty => {
            pen.line(&[(-7.0, 1.0), (-4.5, -5.5), (4.5, -5.5), (7.0, 1.0), (7.0, 6.0), (-7.0, 6.0), (-7.0, 0.4)], st);
            pen.line(&[(-7.0, 1.0), (-2.8, 1.0), (-1.8, 3.2), (1.8, 3.2), (2.8, 1.0), (7.0, 1.0)], thin);
        }
        Icon::Dashed => {
            for k in 0..8 {
                let a0 = k as f32 * TAU / 8.0;
                pen.add(Shape::line(arc_points(0.0, 0.0, 6.0, a0, a0 + TAU / 16.0 * 1.2), thin));
            }
        }
        _ => return false,
    }
    true
}
