use super::View2D;
use eframe::egui::{Color32, CursorIcon, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2, pos2, vec2};

pub fn checker(p: &Painter, area: Rect, cell: f32) {
    checker_with(p, area, cell, crate::theme::SELECTED, crate::theme::SELECTED);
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

/// Where a brush that copies takes its paint from: a ring with a cross.
pub fn source_mark(p: &Painter, centre: Pos2, radius: f32) {
    let r = radius.max(5.0);
    let (across, down) = (vec2(r, 0.0) * 0.5, vec2(0.0, r) * 0.5);
    for (w, c) in [(3.0, crate::theme::BACKGROUND), (1.4, crate::theme::ACCENT)] {
        p.circle_stroke(centre, r, Stroke::new(w, c));
        p.line_segment([centre - across, centre + across], Stroke::new(w, c));
        p.line_segment([centre - down, centre + down], Stroke::new(w, c));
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
/// The pointer over a handle that resizes along `angle`, in radians.
pub fn resize_cursor(angle: f32) -> CursorIcon {
    let eighths = (angle / std::f32::consts::FRAC_PI_4).round() as i32;
    [CursorIcon::ResizeHorizontal, CursorIcon::ResizeNwSe, CursorIcon::ResizeVertical, CursorIcon::ResizeNeSw]
        [eighths.rem_euclid(4) as usize]
}
/// A square handle of a box, centred on `c`.
pub fn handle_box(p: &Painter, c: Pos2) {
    let r = Rect::from_center_size(c, Vec2::splat(14.0));
    p.rect_filled(r, 2.0, crate::theme::TEXT);
    p.rect_stroke(r, 2.0, Stroke::new(2.0, crate::theme::ACCENT), eframe::egui::StrokeKind::Outside);
}

pub fn marquee(p: &Painter, a: Pos2, b: Pos2, color: Color32) {
    let r = Rect::from_two_pos(a, b);
    p.rect_filled(r, 0.0, color.gamma_multiply(0.12));
    p.rect_stroke(r, 0.0, Stroke::new(1.0, color), StrokeKind::Inside);
}

pub fn ruler_h(p: &Painter, strip: Rect, view: &View2D, content: Rect, color: Color32) {
    ruler_h_at(p, strip, content.left(), view.zoom, color);
}

pub fn ruler_v(p: &Painter, strip: Rect, view: &View2D, content: Rect, color: Color32) {
    ruler_v_at(p, strip, content.top(), view.zoom, color);
}

/// The ticks a ruler from screen `lo` to `hi` shows: (screen position, image value). Image 0 is at screen `origin` and one
/// image unit spans `scale` points; a negative scale is a mirrored view, whose numbers grow leftwards.
pub fn ruler_ticks(lo: f32, hi: f32, origin: f32, scale: f32) -> Vec<(f32, i32)> {
    if scale == 0.0 || !scale.is_finite() || hi <= lo {
        return vec![];
    }
    let step = nice_step(scale.abs());
    let (a, b) = ((lo - origin) / scale / step, (hi - origin) / scale / step);
    let (first, last) = (a.min(b).floor() as i64, a.max(b).ceil() as i64);
    (first..=last)
        .filter_map(|i| {
            let v = i as f32 * step;
            let at = origin + v * scale;
            (at >= lo && at <= hi).then_some((at, v as i32))
        })
        .collect()
}

pub fn ruler_h_at(p: &Painter, strip: Rect, origin: f32, scale: f32, color: Color32) {
    p.rect_filled(strip, 0.0, crate::theme::a(crate::theme::SHADOW, 120));
    for (x, v) in ruler_ticks(strip.left(), strip.right(), origin, scale) {
        p.line_segment([pos2(x, strip.bottom() - 6.0), pos2(x, strip.bottom())], Stroke::new(1.0, color));
        p.text(
            pos2(x + 2.0, strip.top() + 1.0),
            eframe::egui::Align2::LEFT_TOP,
            format!("{v}"),
            eframe::egui::FontId::monospace(crate::theme::text::SMALL),
            color,
        );
    }
}

pub fn ruler_v_at(p: &Painter, strip: Rect, origin: f32, scale: f32, color: Color32) {
    p.rect_filled(strip, 0.0, crate::theme::a(crate::theme::SHADOW, 120));
    for (y, v) in ruler_ticks(strip.top(), strip.bottom(), origin, scale) {
        p.line_segment([pos2(strip.right() - 6.0, y), pos2(strip.right(), y)], Stroke::new(1.0, color));
        p.text(
            pos2(strip.left() + 1.0, y + 1.0),
            eframe::egui::Align2::LEFT_TOP,
            format!("{v}"),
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
