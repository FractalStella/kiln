use super::kinds::Glyph;
use eframe::egui::{self, Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};
use std::f32::consts::TAU;

fn line(painter: &Painter, points: &[Pos2], stroke: Stroke) {
    painter.add(Shape::line(points.to_vec(), stroke));
}

fn segment(painter: &Painter, a: Pos2, b: Pos2, stroke: Stroke) {
    painter.line_segment([a, b], stroke);
}

fn ring(painter: &Painter, center: Pos2, radius: f32, stroke: Stroke) {
    painter.circle_stroke(center, radius, stroke);
}

fn ellipse(painter: &Painter, center: Pos2, rx: f32, ry: f32, stroke: Stroke) {
    let points: Vec<Pos2> = (0..=20)
        .map(|step| {
            let angle: f32 = TAU * step as f32 / 20.0;
            center + vec2(angle.cos() * rx, angle.sin() * ry)
        })
        .collect();
    line(painter, &points, stroke);
}

fn square(painter: &Painter, center: Pos2, width: f32, height: f32, rounding: f32, stroke: Stroke) {
    painter.rect_stroke(Rect::from_center_size(center, vec2(width, height)), rounding, stroke, StrokeKind::Middle);
}

fn rays(painter: &Painter, center: Pos2, inner: f32, outer: f32, count: usize, stroke: Stroke) {
    for index in 0..count {
        let angle: f32 = TAU * index as f32 / count as f32;
        let direction: egui::Vec2 = vec2(angle.cos(), angle.sin());
        segment(painter, center + direction * inner, center + direction * outer, stroke);
    }
}

fn cube(painter: &Painter, c: Pos2, stroke: Stroke) {
    let top: Pos2 = c + vec2(0.0, -8.0);
    let corners: [Pos2; 6] = [top, c + vec2(7.0, -4.0), c + vec2(7.0, 4.0), c + vec2(0.0, 8.0), c + vec2(-7.0, 4.0), c + vec2(-7.0, -4.0)];
    let mut outline: Vec<Pos2> = corners.to_vec();
    outline.push(top);
    line(painter, &outline, stroke);
    segment(painter, c + vec2(0.0, 0.0), corners[1], stroke);
    segment(painter, c + vec2(0.0, 0.0), corners[5], stroke);
    segment(painter, c + vec2(0.0, 0.0), corners[3], stroke);
}

pub fn paint(painter: &Painter, c: Pos2, glyph: Glyph, color: Color32) {
    let stroke: Stroke = Stroke::new(1.4, color);
    let soft: Color32 = color.gamma_multiply(0.28);
    match glyph {
        Glyph::Empty => {
            ring(painter, c, 3.6, stroke);
            rays(painter, c, 5.6, 8.0, 4, stroke);
        }
        Glyph::Mesh | Glyph::Generic3D => cube(painter, c, stroke),
        Glyph::Sphere => {
            ring(painter, c, 7.0, stroke);
            ellipse(painter, c, 7.0, 2.6, Stroke::new(1.0, color.gamma_multiply(0.7)));
        }
        Glyph::Cylinder => {
            ellipse(painter, c + vec2(0.0, -5.0), 6.0, 2.4, stroke);
            line(painter, &[c + vec2(-6.0, -5.0), c + vec2(-6.0, 5.0)], stroke);
            line(painter, &[c + vec2(6.0, -5.0), c + vec2(6.0, 5.0)], stroke);
            ellipse(painter, c + vec2(0.0, 5.0), 6.0, 2.4, stroke);
        }
        Glyph::Capsule => {
            ring(painter, c + vec2(0.0, -4.0), 4.5, stroke);
            ring(painter, c + vec2(0.0, 4.0), 4.5, stroke);
            segment(painter, c + vec2(-4.5, -4.0), c + vec2(-4.5, 4.0), stroke);
            segment(painter, c + vec2(4.5, -4.0), c + vec2(4.5, 4.0), stroke);
        }
        Glyph::Plane => {
            let points: [Pos2; 5] =
                [c + vec2(-4.0, -4.0), c + vec2(8.0, -4.0), c + vec2(4.0, 4.0), c + vec2(-8.0, 4.0), c + vec2(-4.0, -4.0)];
            painter.add(Shape::convex_polygon(points[..4].to_vec(), soft, stroke));
        }
        Glyph::Solid => {
            square(painter, c + vec2(0.0, -1.5), 14.0, 10.0, 1.5, stroke);
            segment(painter, c + vec2(-8.0, 6.0), c + vec2(8.0, 6.0), Stroke::new(2.2, color));
        }
        Glyph::Mover => {
            ring(painter, c + vec2(0.0, -4.5), 3.0, stroke);
            line(painter, &[c + vec2(-5.0, 7.0), c + vec2(-4.0, 0.5), c + vec2(4.0, 0.5), c + vec2(5.0, 7.0)], stroke);
        }
        Glyph::Physical => {
            ring(painter, c + vec2(2.0, 2.0), 5.0, stroke);
            segment(painter, c + vec2(-8.0, -6.0), c + vec2(-3.0, -2.0), stroke);
            segment(painter, c + vec2(-8.0, -1.0), c + vec2(-5.0, 1.0), stroke);
        }
        Glyph::Zone => {
            for index in 0..8 {
                let angle: f32 = TAU * index as f32 / 8.0;
                let from: Pos2 = c + vec2(angle.cos(), angle.sin()) * 7.5;
                let to: Pos2 = c + vec2((angle + 0.4).cos(), (angle + 0.4).sin()) * 7.5;
                segment(painter, from, to, stroke);
            }
            painter.circle_filled(c, 2.0, color);
        }
        Glyph::Shape => {
            painter.rect_stroke(Rect::from_center_size(c, vec2(14.0, 14.0)), 1.0, Stroke::new(1.4, color), StrokeKind::Middle);
            segment(painter, c + vec2(-7.0, 7.0), c + vec2(7.0, -7.0), Stroke::new(1.0, color.gamma_multiply(0.7)));
        }
        Glyph::Lamp => {
            painter.circle_filled(c, 3.4, soft);
            ring(painter, c, 3.4, stroke);
            rays(painter, c, 5.6, 8.0, 8, stroke);
        }
        Glyph::Sun => {
            painter.circle_filled(c, 4.4, soft);
            ring(painter, c, 4.4, stroke);
            rays(painter, c, 6.4, 9.0, 8, stroke);
        }
        Glyph::Spot => {
            painter.add(Shape::convex_polygon(vec![c + vec2(0.0, -7.0), c + vec2(7.5, 7.0), c + vec2(-7.5, 7.0)], soft, stroke));
            painter.circle_filled(c + vec2(0.0, -7.0), 1.8, color);
        }
        Glyph::Camera => {
            square(painter, c + vec2(-2.0, 0.0), 11.0, 9.0, 1.5, stroke);
            line(painter, &[c + vec2(3.5, -1.0), c + vec2(8.0, -4.0), c + vec2(8.0, 4.0), c + vec2(3.5, 1.0)], stroke);
        }
        Glyph::Sprite | Glyph::Generic2D => {
            square(painter, c, 15.0, 13.0, 1.5, stroke);
            line(painter, &[c + vec2(-6.0, 4.5), c + vec2(-2.0, -1.0), c + vec2(1.0, 2.5), c + vec2(3.0, 0.0), c + vec2(6.0, 4.5)], stroke);
            painter.circle_filled(c + vec2(3.5, -3.0), 1.3, color);
        }
        Glyph::Animator => {
            ring(painter, c, 7.5, stroke);
            painter.add(Shape::convex_polygon(vec![c + vec2(-2.0, -3.5), c + vec2(3.8, 0.0), c + vec2(-2.0, 3.5)], color, Stroke::NONE));
        }
        Glyph::Text => {
            segment(painter, c + vec2(-6.0, -5.5), c + vec2(6.0, -5.5), Stroke::new(1.8, color));
            segment(painter, c + vec2(0.0, -5.5), c + vec2(0.0, 6.5), Stroke::new(1.8, color));
        }
        Glyph::Button => {
            square(painter, c, 16.0, 9.0, 4.0, stroke);
            segment(painter, c + vec2(-3.5, 0.0), c + vec2(3.5, 0.0), Stroke::new(1.2, color));
        }
        Glyph::Panel | Glyph::GenericScreen => {
            square(painter, c, 15.0, 12.0, 2.0, stroke);
            segment(painter, c + vec2(-7.5, -3.0), c + vec2(7.5, -3.0), stroke);
        }
        Glyph::Row => {
            square(painter, c, 16.0, 11.0, 1.5, stroke);
            segment(painter, c + vec2(-2.6, -5.5), c + vec2(-2.6, 5.5), Stroke::new(1.0, color));
            segment(painter, c + vec2(2.6, -5.5), c + vec2(2.6, 5.5), Stroke::new(1.0, color));
        }
        Glyph::Sound => {
            painter.add(Shape::convex_polygon(
                vec![
                    c + vec2(-7.0, -2.5),
                    c + vec2(-3.5, -2.5),
                    c + vec2(0.5, -6.0),
                    c + vec2(0.5, 6.0),
                    c + vec2(-3.5, 2.5),
                    c + vec2(-7.0, 2.5),
                ],
                soft,
                stroke,
            ));
            line(painter, &[c + vec2(3.0, -3.0), c + vec2(5.0, 0.0), c + vec2(3.0, 3.0)], stroke);
            line(painter, &[c + vec2(5.0, -5.5), c + vec2(8.0, 0.0), c + vec2(5.0, 5.5)], stroke);
        }
        Glyph::Marker => {
            segment(painter, c + vec2(-7.0, 0.0), c + vec2(7.0, 0.0), stroke);
            segment(painter, c + vec2(0.0, -7.0), c + vec2(0.0, 7.0), stroke);
            painter.circle_filled(c, 2.0, color);
        }
        Glyph::Path => {
            let curve: Vec<Pos2> = (0..=12)
                .map(|step| {
                    let t: f32 = step as f32 / 12.0;
                    c + vec2(-7.0 + 14.0 * t, (t * TAU).sin() * -4.5)
                })
                .collect();
            line(painter, &curve, stroke);
            painter.circle_filled(c + vec2(-7.0, 0.0), 1.8, color);
            painter.circle_filled(c + vec2(7.0, 0.0), 1.8, color);
        }
        Glyph::Particles => {
            for (offset, radius) in
                [(vec2(-5.0, 4.0), 1.2_f32), (vec2(-1.0, 0.0), 1.8), (vec2(4.0, -3.0), 2.4), (vec2(3.0, 5.0), 1.0), (vec2(-4.0, -5.0), 1.0)]
            {
                painter.circle_filled(c + offset, radius, color);
            }
        }
        Glyph::Timer => {
            ring(painter, c + vec2(0.0, 1.0), 6.5, stroke);
            segment(painter, c + vec2(0.0, 1.0), c + vec2(0.0, -3.0), stroke);
            segment(painter, c + vec2(0.0, 1.0), c + vec2(3.0, 2.5), stroke);
            segment(painter, c + vec2(-2.0, -7.5), c + vec2(2.0, -7.5), stroke);
        }
        Glyph::Tiles => {
            for (dx, dy) in [(-4.0_f32, -4.0_f32), (4.0, -4.0), (-4.0, 4.0), (4.0, 4.0)] {
                square(painter, c + vec2(dx, dy), 6.5, 6.5, 1.0, stroke);
            }
        }
        Glyph::Sky => {
            ring(painter, c + vec2(-3.0, 0.0), 4.0, stroke);
            ring(painter, c + vec2(3.0, -1.0), 5.0, stroke);
            segment(painter, c + vec2(-8.0, 6.0), c + vec2(8.0, 6.0), stroke);
        }
        Glyph::Generic => {
            painter.circle_filled(c, 3.0, soft);
            ring(painter, c, 3.0, stroke);
        }
        Glyph::Scene => {
            square(painter, c + vec2(2.0, -2.0), 11.0, 9.0, 1.5, Stroke::new(1.0, color.gamma_multiply(0.6)));
            painter.rect_filled(Rect::from_center_size(c + vec2(-1.0, 1.0), vec2(11.0, 9.0)), 1.5, soft);
            square(painter, c + vec2(-1.0, 1.0), 11.0, 9.0, 1.5, stroke);
        }
        Glyph::Script => {
            line(painter, &[c + vec2(-3.0, -5.0), c + vec2(-8.0, 0.0), c + vec2(-3.0, 5.0)], stroke);
            line(painter, &[c + vec2(3.0, -5.0), c + vec2(8.0, 0.0), c + vec2(3.0, 5.0)], stroke);
        }
        Glyph::Folder => {
            line(
                painter,
                &[
                    c + vec2(-8.0, 5.0),
                    c + vec2(-8.0, -5.0),
                    c + vec2(-2.0, -5.0),
                    c + vec2(0.0, -3.0),
                    c + vec2(8.0, -3.0),
                    c + vec2(8.0, 5.0),
                    c + vec2(-8.0, 5.0),
                ],
                stroke,
            );
        }
        Glyph::Document => {
            square(painter, c, 12.0, 15.0, 1.5, stroke);
            for offset in [-3.5_f32, 0.0, 3.5] {
                segment(painter, c + vec2(-3.0, offset), c + vec2(3.0, offset), Stroke::new(1.0, color));
            }
        }
    }
}

pub fn lock(painter: &Painter, c: Pos2, locked: bool, color: Color32) {
    let stroke: Stroke = Stroke::new(1.4, color);
    painter.rect_filled(Rect::from_center_size(c + vec2(0.0, 2.5), vec2(10.0, 7.0)), 1.5, color.gamma_multiply(0.35));
    square(painter, c + vec2(0.0, 2.5), 10.0, 7.0, 1.5, stroke);
    let shackle: Vec<Pos2> = (0..=10)
        .map(|step| {
            let angle: f32 = std::f32::consts::PI * step as f32 / 10.0;
            let lift: f32 = if locked { 0.0 } else { -3.0 };
            c + vec2(-3.2 + 3.2 * (1.0 - angle.cos()), -1.0 - angle.sin() * 4.0 + lift * 0.0)
        })
        .collect();
    if locked {
        line(painter, &shackle, stroke);
    } else {
        let shifted: Vec<Pos2> = shackle.iter().map(|point| *point + vec2(3.0, -1.5)).collect();
        line(painter, &shifted, stroke);
    }
}

pub fn eye(painter: &Painter, c: Pos2, visible: bool, color: Color32) {
    let stroke: Stroke = Stroke::new(1.3, color);
    let outline: Vec<Pos2> = (0..=16)
        .map(|step| {
            let t: f32 = step as f32 / 16.0;
            c + vec2(-6.5 + 13.0 * t, (t * std::f32::consts::PI).sin() * -3.6)
        })
        .collect();
    let lower: Vec<Pos2> = outline.iter().map(|point| pos2(point.x, c.y + (c.y - point.y))).collect();
    line(painter, &outline, stroke);
    line(painter, &lower, stroke);
    if visible {
        painter.circle_filled(c, 1.9, color);
    } else {
        segment(painter, c + vec2(-6.0, 5.0), c + vec2(6.0, -5.0), Stroke::new(1.5, color));
    }
}

pub fn script_mark(painter: &Painter, c: Pos2, color: Color32) {
    let stroke: Stroke = Stroke::new(1.4, color);
    line(painter, &[c + vec2(-2.5, -4.0), c + vec2(-6.0, 0.0), c + vec2(-2.5, 4.0)], stroke);
    line(painter, &[c + vec2(2.5, -4.0), c + vec2(6.0, 0.0), c + vec2(2.5, 4.0)], stroke);
}

pub fn signal_mark(painter: &Painter, c: Pos2, color: Color32) {
    let stroke: Stroke = Stroke::new(1.3, color);
    painter.circle_filled(c, 1.7, color);
    for (reach, spread) in [(3.6_f32, 0.8_f32), (6.2, 0.75)] {
        for side in [0.0_f32, std::f32::consts::PI] {
            let points: Vec<Pos2> = (0..=8)
                .map(|k| {
                    let a = side - spread + spread * 2.0 * k as f32 / 8.0;
                    c + vec2(a.cos() * reach, a.sin() * reach)
                })
                .collect();
            line(painter, &points, stroke);
        }
    }
}

pub fn group_mark(painter: &Painter, c: Pos2, color: Color32) {
    let stroke: Stroke = Stroke::new(1.3, color);
    painter.circle_stroke(c + vec2(-2.0, -2.2), 2.4, stroke);
    line(painter, &[c + vec2(-6.0, 5.0), c + vec2(-4.8, 2.4), c + vec2(-2.0, 1.6), c + vec2(0.8, 2.4), c + vec2(2.0, 5.0)], stroke);
    painter.circle_stroke(c + vec2(3.8, -2.6), 1.9, stroke);
    line(painter, &[c + vec2(3.4, 1.0), c + vec2(5.6, 2.0), c + vec2(6.4, 4.4)], stroke);
}
