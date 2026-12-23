//! The small picture drawn for each tool and pinned brush (tool column, tool bar and cursor).
use super::*;
use crate::gfx::brush::settings::key;
use crate::gfx::brush::{engine, live::Paints, model::Brush};

/// A tool's picture, or the picture of what a brush does (the brushes that were tools before card 225 among them).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Icon {
    Tool(Tool),
    Smudge,
    Blur,
    Spray,
    Dither,
    Clone,
    Heal,
}

impl Icon {
    /// The picture a brush wears, read from what it does, so a saved copy of a brush wears the same: dithering,
    /// copying, healing, blurring (a blur, or a smear that softens), smearing (a smear, or wet with no paint of its own),
    /// spraying, else the paintbrush.
    pub fn of_brush(b: &Brush) -> Icon {
        match Paints::of(b) {
            Paints::Dither => Icon::Dither,
            Paints::Clone => Icon::Clone,
            Paints::Heal => Icon::Heal,
            Paints::Filter => Icon::Blur,
            Paints::Colour if engine::blur_radius(b).is_some() => Icon::Blur,
            Paints::Colour if b.num(key::SMEAR) > 0.0 && b.num(key::WET_BLUR) > 0.0 => Icon::Blur,
            Paints::Colour if engine::carries_no_paint(b) => Icon::Smudge,
            Paints::Colour if b.on(key::SPRAY_ON) => Icon::Spray,
            Paints::Colour => Icon::Tool(Tool::Brush),
        }
    }
}

pub(super) fn tool_icon(p: &egui::Painter, t: Tool, c: Pos2, col: Color32) {
    paint_icon(p, Icon::Tool(t), c, col);
}

pub(super) fn paint_icon(p: &egui::Painter, icon: Icon, c: Pos2, col: Color32) {
    let s = EStroke::new(1.6, col);
    let sq = |x: f32, y: f32, w: f32| ERect::from_min_size(c + vec2(x, y), vec2(w, w));
    match icon {
        Icon::Tool(Tool::Brush) => {
            // A paintbrush: handle, metal band and a fat tip (QA-0142).
            p.line_segment([c + vec2(6.5, -6.5), c + vec2(0.5, -0.5)], EStroke::new(1.8, col));
            p.line_segment([c + vec2(0.5, -0.5), c + vec2(-1.5, 1.5)], EStroke::new(3.4, col.gamma_multiply(0.6)));
            p.line_segment([c + vec2(-1.5, 1.5), c + vec2(-4.5, 4.5)], EStroke::new(4.0, col));
        }
        Icon::Tool(Tool::Pencil) => crate::theme::glyph(p, "pen", c, col),
        Icon::Tool(Tool::Move) => crate::theme::glyph(p, "move", c, col),
        Icon::Tool(Tool::Crop) => {
            // Two corner pieces that cross: the usual crop frame.
            let mark = |pts: [(f32, f32); 3]| egui::Shape::line(pts.map(|(x, y)| c + vec2(x, y)).to_vec(), s);
            p.add(mark([(-4.0, -7.0), (-4.0, 4.0), (7.0, 4.0)]));
            p.add(mark([(-7.0, -4.0), (4.0, -4.0), (4.0, 7.0)]));
        }
        Icon::Tool(Tool::Rotate) => crate::theme::glyph(p, "rotate", c, col),
        // Dots spread over the canvas: one colour picked wherever it is (QA-0259).
        Icon::Tool(Tool::ColourRange) => crate::theme::glyph(p, "scatter", c, col),
        Icon::Tool(Tool::Wand) => {
            // A wand with a sparkle at its tip (QA-0142).
            p.line_segment([c + vec2(-6.5, 6.5), c + vec2(1.0, -1.0)], EStroke::new(2.4, col));
            let tip = c + vec2(3.5, -3.5);
            p.line_segment([tip + vec2(-3.5, 0.0), tip + vec2(3.5, 0.0)], EStroke::new(1.4, col));
            p.line_segment([tip + vec2(0.0, -3.5), tip + vec2(0.0, 3.5)], EStroke::new(1.4, col));
            p.circle_filled(c + vec2(-1.0, -5.5), 1.0, col);
        }
        Icon::Smudge => {
            // A finger drag: a solid blob pulling a fading smear behind it (QA-0142).
            p.circle_filled(c + vec2(3.5, 0.0), 3.4, col);
            for (k, y) in [-3.5, 0.0, 3.5].into_iter().enumerate() {
                let fade = 0.7 - k as f32 * 0.2;
                p.line_segment([c + vec2(-6.5, y), c + vec2(1.0, y)], EStroke::new(1.8, col.gamma_multiply(fade)));
            }
        }
        Icon::Blur => {
            // A water drop (QA-0142).
            let centre = c + vec2(0.0, 2.0);
            let mut pts = vec![c + vec2(0.0, -6.5)];
            let (from, to) = (58.0_f32.to_radians(), 302.0_f32.to_radians());
            for i in 0..=16 {
                let a = from + (to - from) * i as f32 / 16.0;
                pts.push(centre + vec2(a.sin(), -a.cos()) * 4.6);
            }
            p.add(egui::Shape::convex_polygon(pts, col.gamma_multiply(0.45), s));
        }
        Icon::Clone => {
            // A rubber stamp: knob, neck and a broad base over the ink line (QA-0188).
            p.circle_filled(c + vec2(0.0, -5.0), 2.6, col);
            p.line_segment([c + vec2(0.0, -3.0), c + vec2(0.0, 0.5)], EStroke::new(2.4, col));
            p.rect_filled(ERect::from_center_size(c + vec2(0.0, 2.5), vec2(12.0, 4.0)), 1.0, col);
            p.line_segment([c + vec2(-6.0, 6.5), c + vec2(6.0, 6.5)], EStroke::new(1.4, col.gamma_multiply(0.6)));
        }
        Icon::Heal => {
            // A sticking plaster set at a slant, with two dots in its pad (QA-0188).
            let (u, v) = (vec2(0.78, -0.62), vec2(0.62, 0.78));
            let corner = |a: f32, b: f32| c + u * a + v * b;
            p.add(egui::Shape::convex_polygon(
                vec![corner(-7.0, -3.0), corner(7.0, -3.0), corner(7.0, 3.0), corner(-7.0, 3.0)],
                col.gamma_multiply(0.35),
                s,
            ));
            p.rect_filled(ERect::from_center_size(c, vec2(5.0, 5.0)), 0.0, col);
            p.circle_filled(c + vec2(-1.0, -1.0), 0.7, crate::theme::BACKGROUND);
            p.circle_filled(c + vec2(1.0, 1.0), 0.7, crate::theme::BACKGROUND);
        }
        Icon::Tool(Tool::Eraser) => crate::theme::glyph(p, "eraser", c, col),
        Icon::Tool(Tool::Fill) => crate::theme::glyph(p, "bucket", c, col),
        Icon::Dither => {
            for (i, j) in [(0, 0), (2, 0), (1, 1), (0, 2), (2, 2)] {
                p.rect_filled(sq(-6.0 + i as f32 * 4.0, -6.0 + j as f32 * 4.0, 4.0), 0.0, col);
            }
            p.rect_stroke(sq(-6.0, -6.0, 12.0), 0.0, EStroke::new(1.0, col), egui::StrokeKind::Middle);
        }
        Icon::Spray => {
            for (x, y) in
                [(-5.0, -3.0), (-1.0, -6.0), (3.0, -4.0), (-3.0, 1.0), (1.0, -1.0), (5.0, 1.0), (-5.0, 5.0), (0.0, 4.0), (4.0, 6.0)]
            {
                p.circle_filled(c + vec2(x, y), 1.1, col);
            }
        }
        Icon::Tool(Tool::Line) => {
            p.line_segment([c + vec2(-6.0, 6.0), c + vec2(6.0, -6.0)], s);
            p.circle_filled(c + vec2(-6.0, 6.0), 1.8, col);
            p.circle_filled(c + vec2(6.0, -6.0), 1.8, col);
        }
        Icon::Tool(Tool::Shape) => {
            // A square and a circle: the tool draws either.
            p.rect_stroke(sq(-7.0, -2.0, 8.5), 1.0, s, egui::StrokeKind::Middle);
            p.circle_stroke(c + vec2(2.5, -2.5), 4.5, s);
        }
        Icon::Tool(Tool::Gradient) => {
            for i in 0..4 {
                p.rect_filled(
                    ERect::from_min_size(c + vec2(-6.0 + i as f32 * 3.0, -6.0), vec2(3.0, 12.0)),
                    0.0,
                    col.gamma_multiply(1.0 - i as f32 * 0.28),
                );
            }
            p.rect_stroke(sq(-6.0, -6.0, 12.0), 0.0, EStroke::new(1.0, col), egui::StrokeKind::Middle);
        }
        Icon::Tool(Tool::Pick) => {
            // An eyedropper: bulb, collar, glass tube and a drop at the tip (QA-0142).
            p.line_segment([c + vec2(4.0, -4.0), c + vec2(6.0, -6.0)], EStroke::new(3.6, col));
            p.line_segment([c + vec2(1.5, -1.5), c + vec2(4.5, -4.5)], EStroke::new(1.6, col));
            p.line_segment([c + vec2(2.5, -5.5), c + vec2(5.5, -2.5)], EStroke::new(1.6, col));
            p.line_segment([c + vec2(-4.5, 4.5), c + vec2(1.5, -1.5)], EStroke::new(2.4, col.gamma_multiply(0.7)));
            p.circle_filled(c + vec2(-6.0, 6.0), 1.2, col);
        }
        Icon::Tool(Tool::Lasso) => {
            // A rope loop with a trailing end (QA-0142).
            let loop_points: Vec<Pos2> = (0..=20)
                .map(|i| {
                    let a = std::f32::consts::TAU * i as f32 / 20.0;
                    c + vec2(0.0, -1.5) + vec2(a.cos() * 6.5, a.sin() * 4.5)
                })
                .collect();
            p.add(egui::Shape::line(loop_points, EStroke::new(1.4, col)));
            p.add(egui::Shape::line(vec![c + vec2(-2.5, 2.7), c + vec2(-4.5, 5.0), c + vec2(-1.5, 7.0)], EStroke::new(1.4, col)));
        }
        Icon::Tool(Tool::Text) => {
            p.line_segment([c + vec2(-5.0, -5.5), c + vec2(5.0, -5.5)], EStroke::new(2.0, col));
            p.line_segment([c + vec2(0.0, -5.5), c + vec2(0.0, 6.0)], EStroke::new(2.0, col));
        }
        Icon::Tool(Tool::Select) => {
            let r = ERect::from_center_size(c, vec2(13.0, 11.0));
            for (a, b) in [
                (r.left_top(), r.right_top()),
                (r.right_top(), r.right_bottom()),
                (r.right_bottom(), r.left_bottom()),
                (r.left_bottom(), r.left_top()),
            ] {
                let n = 4;
                for k in 0..n {
                    if k % 2 == 0 {
                        let (u, v) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
                        p.line_segment([a + (b - a) * u, a + (b - a) * v], EStroke::new(1.4, col));
                    }
                }
            }
        }
    }
}
