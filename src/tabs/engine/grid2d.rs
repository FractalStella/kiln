use super::nav::{Guide, Mapper};
use crate::theme;
use eframe::egui::{pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Stroke};

pub const RULER_HEIGHT: f32 = 18.0;
pub const RULER_WIDTH: f32 = 36.0;
const MAX_LINES: i64 = 600;
const MAJOR_EVERY: i64 = 5;

pub fn step_for(pixels_per_unit: f32) -> f32 {
    let wanted: f32 = 36.0 / pixels_per_unit.max(1e-6);
    let base: f32 = 10.0_f32.powf(wanted.log10().floor());
    for multiple in [1.0_f32, 2.0, 5.0, 10.0] {
        if base * multiple >= wanted {
            return base * multiple;
        }
    }
    base * 10.0
}

fn label(value: f32) -> String {
    if (value - value.round()).abs() < 1e-3 {
        format!("{}", value.round() as i64)
    } else {
        format!("{value:.2}")
    }
}

fn world_bounds(area: Rect, mapper: &Mapper) -> (f32, f32, f32, f32) {
    let (x0, y0) = mapper.to_world(area.left(), area.top());
    let (x1, y1) = mapper.to_world(area.right(), area.bottom());
    (x0, y0, x1, y1)
}

pub fn draw_grid(painter: &Painter, area: Rect, mapper: &Mapper) {
    let step: f32 = step_for(mapper.zoom * mapper.k);
    let (x0, y0, x1, y1) = world_bounds(area, mapper);
    let (first_x, last_x): (i64, i64) = ((x0 / step).floor() as i64, (x1 / step).ceil() as i64);
    let (first_y, last_y): (i64, i64) = ((y0 / step).floor() as i64, (y1 / step).ceil() as i64);
    if last_x - first_x > MAX_LINES || last_y - first_y > MAX_LINES {
        return;
    }
    let minor: Color32 = Color32::from_white_alpha(14);
    let major: Color32 = Color32::from_white_alpha(34);
    for index in first_x..=last_x {
        let (sx, _) = mapper.to_screen(index as f32 * step, 0.0);
        let color: Color32 = if index == 0 { Color32::from_rgba_unmultiplied(90, 200, 90, 150) } else if index % MAJOR_EVERY == 0 { major } else { minor };
        painter.line_segment([pos2(sx, area.top()), pos2(sx, area.bottom())], Stroke::new(1.0, color));
    }
    for index in first_y..=last_y {
        let (_, sy) = mapper.to_screen(0.0, index as f32 * step);
        let color: Color32 = if index == 0 { Color32::from_rgba_unmultiplied(230, 80, 80, 150) } else if index % MAJOR_EVERY == 0 { major } else { minor };
        painter.line_segment([pos2(area.left(), sy), pos2(area.right(), sy)], Stroke::new(1.0, color));
    }
}

pub fn ruler_rects(area: Rect) -> (Rect, Rect) {
    let top: Rect = Rect::from_min_size(area.left_top(), vec2(area.width(), RULER_HEIGHT));
    let left: Rect = Rect::from_min_size(area.left_top() + vec2(0.0, RULER_HEIGHT), vec2(RULER_WIDTH, area.height() - RULER_HEIGHT));
    (top, left)
}

pub fn draw_rulers(painter: &Painter, area: Rect, mapper: &Mapper) {
    let (top, left) = ruler_rects(area);
    let fill: Color32 = theme::INK0.gamma_multiply(0.9);
    painter.rect_filled(top, 0.0, fill);
    painter.rect_filled(left, 0.0, fill);
    painter.line_segment([top.left_bottom(), top.right_bottom()], Stroke::new(1.0, theme::INK3));
    painter.line_segment([left.right_top(), left.right_bottom()], Stroke::new(1.0, theme::INK3));
    let step: f32 = step_for(mapper.zoom * mapper.k);
    let (x0, y0, x1, y1) = world_bounds(area, mapper);
    let (first_x, last_x): (i64, i64) = ((x0 / step).floor() as i64, (x1 / step).ceil() as i64);
    let (first_y, last_y): (i64, i64) = ((y0 / step).floor() as i64, (y1 / step).ceil() as i64);
    if last_x - first_x > MAX_LINES || last_y - first_y > MAX_LINES {
        return;
    }
    let font: FontId = FontId::monospace(10.0);
    for index in first_x..=last_x {
        let (sx, _) = mapper.to_screen(index as f32 * step, 0.0);
        if sx < left.right() || sx > top.right() {
            continue;
        }
        let tall: bool = index % MAJOR_EVERY == 0;
        let tick: f32 = if tall { RULER_HEIGHT } else { 5.0 };
        painter.line_segment([pos2(sx, top.bottom() - tick), pos2(sx, top.bottom())], Stroke::new(1.0, theme::BONE3));
        if tall {
            painter.text(pos2(sx + 3.0, top.top() + 2.0), Align2::LEFT_TOP, label(index as f32 * step), font.clone(), theme::BONE3);
        }
    }
    for index in first_y..=last_y {
        let (_, sy) = mapper.to_screen(0.0, index as f32 * step);
        if sy < top.bottom() || sy > left.bottom() {
            continue;
        }
        let tall: bool = index % MAJOR_EVERY == 0;
        let tick: f32 = if tall { RULER_WIDTH } else { 5.0 };
        painter.line_segment([pos2(left.right() - tick, sy), pos2(left.right(), sy)], Stroke::new(1.0, theme::BONE3));
        if tall {
            painter.text(pos2(left.left() + 2.0, sy - 1.0), Align2::LEFT_BOTTOM, label(index as f32 * step), font.clone(), theme::BONE3);
        }
    }
}

pub fn draw_guides(painter: &Painter, area: Rect, mapper: &Mapper, guides: &[Guide]) {
    let color: Color32 = Color32::from_rgba_unmultiplied(90, 200, 235, 210);
    for guide in guides {
        if guide.vertical {
            let (sx, _) = mapper.to_screen(guide.at, 0.0);
            painter.line_segment([pos2(sx, area.top()), pos2(sx, area.bottom())], Stroke::new(1.0, color));
        } else {
            let (_, sy) = mapper.to_screen(0.0, guide.at);
            painter.line_segment([pos2(area.left(), sy), pos2(area.right(), sy)], Stroke::new(1.0, color));
        }
    }
}

pub fn ruler_under(area: Rect, point: Pos2) -> Option<bool> {
    let (top, left) = ruler_rects(area);
    if top.contains(point) {
        Some(false)
    } else if left.contains(point) {
        Some(true)
    } else {
        None
    }
}

pub fn guide_hit(mapper: &Mapper, guides: &[Guide], point: Pos2, slop: f32) -> Option<usize> {
    let mut best: Option<(usize, f32)> = None;
    for (index, guide) in guides.iter().enumerate() {
        let distance: f32 = if guide.vertical { (mapper.to_screen(guide.at, 0.0).0 - point.x).abs() } else { (mapper.to_screen(0.0, guide.at).1 - point.y).abs() };
        if distance <= slop && best.is_none_or(|(_, nearest)| distance < nearest) {
            best = Some((index, distance));
        }
    }
    best.map(|(index, _)| index)
}

pub fn guide_at(mapper: &Mapper, vertical: bool, point: Pos2) -> Guide {
    let (wx, wy) = mapper.to_world(point.x, point.y);
    Guide { vertical, at: if vertical { wx } else { wy } }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_follow_the_zoom() {
        assert_eq!(step_for(1.0), 50.0);
        assert_eq!(step_for(4.0), 10.0);
        assert_eq!(step_for(0.1), 500.0);
        assert!(step_for(100.0) * 100.0 >= 36.0);
    }

    #[test]
    fn rulers_hit_test() {
        let area: Rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(400.0, 300.0));
        assert_eq!(ruler_under(area, pos2(100.0, 15.0)), Some(false));
        assert_eq!(ruler_under(area, pos2(15.0, 100.0)), Some(true));
        assert_eq!(ruler_under(area, pos2(200.0, 150.0)), None);
    }

    #[test]
    fn nearest_guide_within_reach_is_grabbed() {
        let mapper: Mapper = Mapper { origin_x: 0.0, origin_y: 0.0, k: 1.0, zoom: 1.0, offset_x: 0.0, offset_y: 0.0 };
        let guides: Vec<Guide> = vec![Guide { vertical: true, at: 100.0 }, Guide { vertical: false, at: 100.0 }, Guide { vertical: true, at: 104.0 }];
        assert_eq!(guide_hit(&mapper, &guides, pos2(103.0, 500.0), 6.0), Some(2));
        assert_eq!(guide_hit(&mapper, &guides, pos2(500.0, 98.0), 6.0), Some(1));
        assert_eq!(guide_hit(&mapper, &guides, pos2(300.0, 300.0), 6.0), None);
        assert_eq!(guide_hit(&mapper, &[], pos2(100.0, 100.0), 6.0), None);
    }

    #[test]
    fn guides_land_in_world_units() {
        let mapper: Mapper = Mapper { origin_x: 0.0, origin_y: 0.0, k: 1.0, zoom: 2.0, offset_x: 100.0, offset_y: 0.0 };
        let guide: Guide = guide_at(&mapper, true, pos2(300.0, 40.0));
        assert!(guide.vertical && (guide.at - 100.0).abs() < 1e-4);
    }
}
