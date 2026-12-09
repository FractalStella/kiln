use super::View2D;
use eframe::egui::{Color32, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2, pos2, vec2};

pub fn checker(p: &Painter, area: Rect, cell: f32) {
    checker_with(p, area, cell, crate::theme::SURFACE_SELECTED, crate::theme::SURFACE_SELECTED);
}

pub fn checker_with(p: &Painter, area: Rect, cell: f32, a: Color32, b: Color32) {
    let cs = cell.max(2.0);
    let mut y = area.top();
    let mut row = 0;
    while y < area.bottom() {
        let mut x = area.left();
        let mut col = row;
        while x < area.right() {
            let r = Rect::from_min_max(pos2(x, y), pos2((x + cs).min(area.right()), (y + cs).min(area.bottom())));
            p.rect_filled(r, 0.0, if col % 2 == 0 { a } else { b });
            x += cs;
            col += 1;
        }
        y += cs;
        row += 1;
    }
}

pub fn unit_grid(p: &Painter, area: Rect, cols: u32, rows: u32, step: f32, stroke: Stroke) {
    for x in 0..=cols {
        let px = area.left() + x as f32 * step;
        p.line_segment([pos2(px, area.top()), pos2(px, area.bottom())], stroke);
    }
    for y in 0..=rows {
        let py = area.top() + y as f32 * step;
        p.line_segment([pos2(area.left(), py), pos2(area.right(), py)], stroke);
    }
}

pub fn pixel_grid(p: &Painter, area: Rect, view: &View2D, w: u32, h: u32, min_zoom: f32, stroke: Stroke) {
    if view.zoom < min_zoom {
        return;
    }
    for x in 1..w {
        let px = area.left() + x as f32 * view.zoom;
        p.line_segment([pos2(px, area.top()), pos2(px, area.bottom())], stroke);
    }
    for y in 1..h {
        let py = area.top() + y as f32 * view.zoom;
        p.line_segment([pos2(area.left(), py), pos2(area.right(), py)], stroke);
    }
}

pub fn marquee(p: &Painter, a: Pos2, b: Pos2, color: Color32) {
    let r = Rect::from_two_pos(a, b);
    p.rect_filled(r, 0.0, color.gamma_multiply(0.12));
    p.rect_stroke(r, 0.0, Stroke::new(1.0, color), StrokeKind::Inside);
}

pub fn ruler_h(p: &Painter, strip: Rect, view: &View2D, content: Rect, color: Color32) {
    p.rect_filled(strip, 0.0, crate::theme::a(crate::theme::BACKGROUND, 120));
    let step = nice_step(view.zoom);
    let first = ((strip.left() - content.left()) / view.zoom / step).floor() as i32;
    let last = ((strip.right() - content.left()) / view.zoom / step).ceil() as i32;
    for i in first..=last {
        let x = content.left() + i as f32 * step * view.zoom;
        if x < strip.left() || x > strip.right() {
            continue;
        }
        p.line_segment([pos2(x, strip.bottom() - 6.0), pos2(x, strip.bottom())], Stroke::new(1.0, color));
        p.text(
            pos2(x + 2.0, strip.top() + 1.0),
            eframe::egui::Align2::LEFT_TOP,
            format!("{}", (i as f32 * step) as i32),
            eframe::egui::FontId::monospace(crate::theme::text::SMALL),
            color,
        );
    }
}

pub fn ruler_v(p: &Painter, strip: Rect, view: &View2D, content: Rect, color: Color32) {
    p.rect_filled(strip, 0.0, crate::theme::a(crate::theme::BACKGROUND, 120));
    let step = nice_step(view.zoom);
    let first = ((strip.top() - content.top()) / view.zoom / step).floor() as i32;
    let last = ((strip.bottom() - content.top()) / view.zoom / step).ceil() as i32;
    for i in first..=last {
        let y = content.top() + i as f32 * step * view.zoom;
        if y < strip.top() || y > strip.bottom() {
            continue;
        }
        p.line_segment([pos2(strip.right() - 6.0, y), pos2(strip.right(), y)], Stroke::new(1.0, color));
        p.text(
            pos2(strip.left() + 1.0, y + 1.0),
            eframe::egui::Align2::LEFT_TOP,
            format!("{}", (i as f32 * step) as i32),
            eframe::egui::FontId::monospace(crate::theme::text::SMALL),
            color,
        );
    }
}

pub fn nice_step(zoom: f32) -> f32 {
    let want = 64.0 / zoom.max(0.0001);
    let mut decade = 1.0f32;
    loop {
        for m in [1.0, 2.0, 5.0] {
            if decade * m >= want || decade > 1.0e9 {
                return decade * m;
            }
        }
        decade *= 10.0;
    }
}

pub fn guides(p: &Painter, rect: Rect, view: &View2D, size: Vec2, vertical: &[f32], horizontal: &[f32], color: Color32) {
    let o = view.origin(rect, size);
    let s = Stroke::new(1.0, color);
    for &x in vertical {
        let sx = o.x + x * view.zoom;
        p.line_segment([pos2(sx, rect.top()), pos2(sx, rect.bottom())], s);
    }
    for &y in horizontal {
        let sy = o.y + y * view.zoom;
        p.line_segment([pos2(rect.left(), sy), pos2(rect.right(), sy)], s);
    }
}

pub fn guide_pos(view: &View2D, rect: Rect, size: Vec2, screen: Pos2) -> Vec2 {
    let v = view.to_image(rect, size, screen);
    vec2(v.x.round(), v.y.round())
}
