use crate::theme;
use eframe::egui::{self, Color32, FontId, Rect, Shape, Stroke, pos2, vec2};

// not a role: picture (the loading kiln)
const MOUTH: Color32 = Color32::from_rgb(20, 8, 4);
// not a role: picture
const MOUTH_EDGE: Color32 = Color32::from_rgb(96, 52, 36);
// not a role: picture
const FLAME_OUTER: Color32 = Color32::from_rgb(226, 84, 40);
// not a role: picture
const FLAME_INNER: Color32 = Color32::from_rgb(255, 214, 130);
// not a role: picture
const SPARK: Color32 = Color32::from_rgb(255, 170, 80);

fn flame(painter: &egui::Painter, base: egui::Pos2, height: f32, width: f32, phase: f32, colour: Color32) {
    let mut left = vec![];
    let mut right = vec![];
    for step in 0..=10 {
        let t = step as f32 / 10.0;
        let sway = (phase * 3.1 + t * 4.2).sin() * 3.0 * t + (phase * 5.7 + t * 7.0).sin() * 1.4 * t;
        let half = width * 0.5 * ((1.0 - t).powf(0.75)) * (0.55 + 0.45 * (t * std::f32::consts::PI * 1.2).sin().abs() + 0.25 * (1.0 - t));
        left.push(pos2(base.x - half + sway, base.y - height * t));
        right.push(pos2(base.x + half + sway, base.y - height * t));
    }
    let mut mesh = egui::Mesh::default();
    for k in 0..left.len() {
        mesh.colored_vertex(left[k], colour);
        mesh.colored_vertex(right[k], colour);
    }
    for k in 0..(left.len() as u32 - 1) {
        let a = k * 2;
        mesh.add_triangle(a, a + 1, a + 2);
        mesh.add_triangle(a + 1, a + 3, a + 2);
    }
    painter.add(Shape::mesh(mesh));
}

pub fn kiln(painter: &egui::Painter, centre: egui::Pos2, time: f64) {
    let t = time as f32;
    let (width, height) = (96.0f32, 78.0f32);
    let body = Rect::from_center_size(centre, vec2(width, height));
    let mouth = Rect::from_min_max(pos2(centre.x - 24.0, body.bottom() - 46.0), pos2(centre.x + 24.0, body.bottom() - 6.0));
    for (row, y) in (0..6).map(|r| (r, body.top() + r as f32 * 13.0)) {
        let inset = match row {
            0 => 22.0,
            1 => 9.0,
            _ => 0.0,
        };
        let shift = if row % 2 == 0 { 0.0 } else { 12.0 };
        let mut x = body.left() + inset - shift;
        while x < body.right() - inset - 2.0 {
            let brick = Rect::from_min_max(pos2(x.max(body.left() + inset), y), pos2((x + 23.0).min(body.right() - inset), y + 11.0));
            if brick.width() > 3.0 && !mouth.expand(2.0).intersects(brick) {
                let glow = 0.5 + 0.5 * (t * 1.7 + brick.center().x * 0.05 - brick.center().y * 0.08).sin();
                let near = (1.0 - (brick.center().distance(mouth.center()) / 70.0)).clamp(0.0, 1.0);
                let heat = near * (0.6 + 0.4 * glow);
                painter.rect_filled(
                    brick,
                    2.0,
                    Color32::from_rgb((58.0 + 110.0 * heat) as u8, (34.0 + 34.0 * heat) as u8, (28.0 + 8.0 * heat) as u8),
                );
            }
            x += 25.0;
        }
    }
    painter.rect_filled(mouth, egui::CornerRadius { nw: 22, ne: 22, sw: 3, se: 3 }, MOUTH);
    let inside = painter.with_clip_rect(mouth.shrink(2.0).intersect(painter.clip_rect()));
    let floor = pos2(mouth.center().x, mouth.bottom() - 1.0);
    flame(&inside, floor, 34.0 + 3.0 * (t * 6.3).sin(), 36.0, t, FLAME_OUTER);
    flame(&inside, floor, 25.0 + 3.0 * (t * 7.9 + 1.0).sin(), 25.0, t + 1.3, theme::ACCENT);
    flame(&inside, floor, 15.0 + 2.0 * (t * 9.1 + 2.0).sin(), 13.0, t + 2.6, FLAME_INNER);
    painter.rect_stroke(
        mouth,
        egui::CornerRadius { nw: 22, ne: 22, sw: 3, se: 3 },
        Stroke::new(1.5, MOUTH_EDGE),
        egui::StrokeKind::Outside,
    );
    for k in 0..7 {
        let life = (t * (0.32 + k as f32 * 0.021) + k as f32 * 0.173).fract();
        let x = centre.x + ((k as f32 * 2.39).sin() * 15.0) + (t * 2.0 + k as f32).sin() * 5.0 * life;
        let y = body.top() + 4.0 - life * 44.0;
        painter.circle_filled(pos2(x, y), 1.8 * (1.0 - life) + 0.4, theme::a(SPARK, (220.0 * (1.0 - life)) as u8));
    }
}

pub fn stripe(time: f64, width: f32) -> (f32, f32) {
    let t = (time as f32 * 0.65).fract();
    let size = width * 0.34;
    let from = -size + (width + size) * t;
    (from.max(0.0), (from + size).min(width))
}

pub fn paint(ui: &egui::Ui, rect: Rect, title: &str, detail: &str) {
    let ctx = ui.ctx().clone();
    let time = ctx.input(|i| i.time);
    ctx.request_repaint_after(std::time::Duration::from_millis(33));
    let painter = ui.painter_at(rect);
    let room = (rect.width() - 24.0).max(40.0);
    let drawn = rect.height() >= 230.0;
    let centre = rect.center();
    if drawn {
        kiln(&painter, centre - vec2(0.0, 40.0), time);
    }
    let title_at = centre + vec2(0.0, if drawn { 24.0 } else { -14.0 });
    painter.text(
        title_at,
        egui::Align2::CENTER_CENTER,
        theme::elide(&painter, title, &FontId::new(crate::theme::text::HEADING, theme::semibold()), room, false),
        FontId::new(crate::theme::text::HEADING, theme::semibold()),
        theme::TEXT,
    );
    let wide = room.min(240.0);
    let track = Rect::from_center_size(title_at + vec2(0.0, 24.0), vec2(wide, 4.0));
    painter.rect_filled(track, 2.0, theme::SURFACE_RAISED);
    let (from, to) = stripe(time, wide);
    if to > from {
        painter.rect_filled(
            Rect::from_min_max(pos2(track.left() + from, track.top()), pos2(track.left() + to, track.bottom())),
            2.0,
            theme::ACCENT,
        );
    }
    if !detail.is_empty() {
        painter.text(
            title_at + vec2(0.0, 46.0),
            egui::Align2::CENTER_CENTER,
            theme::elide(&painter, detail, &FontId::proportional(crate::theme::text::BODY), room, false),
            FontId::proportional(crate::theme::text::BODY),
            theme::TEXT_MUTED,
        );
    }
}

#[cfg(test)]
#[path = "../../tests/unit/app/loader/tests.rs"]
mod tests;
