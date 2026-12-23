//! How the ruler, the playhead and a key look, the same in every module.
use super::Axis;
use crate::theme::{self, look, size};
use eframe::egui::{Align2, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};

pub const RULER_H: f32 = size::ROW;
const DOT: f32 = 1.0;
/// Half the width of a key.
const KEY: f32 = 5.0;
const PLAYHEAD_LINE: f32 = 1.5;
const PLAYHEAD_H: f32 = 18.0;

/// How the value moves on from a key: straight or eased, held until the next key, or along a curve with handles.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Shape {
    #[default]
    Diamond,
    Square,
    Round,
}

/// Numbers with dots between them, in `strip`. `label` writes a time ("9" for a frame, "0:03" for a video).
pub fn ruler(p: &Painter, strip: Rect, axis: &Axis, label: &dyn Fn(f32) -> String) {
    let p = p.with_clip_rect(strip.intersect(p.clip_rect()));
    let (every, dot) = axis.steps();
    let time = |frame: i64| frame as f32 / axis.fps;
    let mut frame = axis.frame(axis.start.max(0.0)) / every * every;
    while time(frame) <= axis.length + 1e-4 && axis.x(time(frame)) <= axis.right + KEY {
        let at = pos2(axis.x(time(frame)), strip.center().y);
        if frame % every == 0 {
            p.text(at, Align2::CENTER_CENTER, label(time(frame)), FontId::proportional(theme::text::SMALL), theme::TEXT_MUTED);
        } else {
            p.circle_filled(at, DOT, theme::SEPARATOR);
        }
        frame += dot;
    }
}

/// Thin upright lines at the ruler's numbers, for a graph.
pub fn grid(p: &Painter, plot: Rect, axis: &Axis) {
    let (every, _) = axis.steps();
    let mut frame = axis.frame(axis.start.max(0.0)) / every * every;
    while frame as f32 / axis.fps <= axis.length + 1e-4 && axis.x(frame as f32 / axis.fps) <= plot.right() {
        let x = axis.x(frame as f32 / axis.fps);
        if x >= plot.left() {
            p.line_segment([pos2(x, plot.top()), pos2(x, plot.bottom())], Stroke::new(theme::BORDER_WIDTH, theme::CONTROL));
        }
        frame += every;
    }
}

/// A faint line down the lanes, for a marker.
pub fn guide(p: &Painter, axis: &Axis, top: f32, bottom: f32, time: f32) {
    const FAINT: u8 = 60;
    let x = axis.x(time);
    if axis.shows(x, 1.0) {
        p.line_segment([pos2(x, top), pos2(x, bottom)], Stroke::new(theme::BORDER_WIDTH, theme::a(theme::DECORATION, FAINT)));
    }
}

/// The playhead's line. Drawn before the keys, so a key under it stays readable.
pub fn playhead_line(p: &Painter, axis: &Axis, top: f32, bottom: f32, time: f32) {
    let x = axis.x(time);
    if axis.shows(x, 1.0) {
        p.line_segment([pos2(x, top), pos2(x, bottom)], Stroke::new(PLAYHEAD_LINE, theme::ACCENT));
    }
}

/// The playhead's head on the ruler `strip`, with `text` (the frame or the time) in it.
pub fn playhead(p: &Painter, strip: Rect, axis: &Axis, time: f32, text: &str) {
    let x = axis.x(time);
    if !axis.shows(x, 1.0) {
        return;
    }
    let galley = p.layout_no_wrap(text.to_string(), FontId::new(theme::text::SMALL, theme::semibold()), theme::BACKGROUND);
    let width = (galley.size().x + 2.0 * size::GAP_S).max(PLAYHEAD_H);
    let head = Rect::from_center_size(pos2(x, strip.center().y), vec2(width, PLAYHEAD_H));
    p.rect_filled(head, look::ROUND, theme::ACCENT);
    p.galley(head.center() - galley.size() / 2.0, galley, theme::BACKGROUND);
}

/// A key. `bright` for one in the chosen row; `picked` for a selected one, `partly` when it stands for several keys of
/// which some are selected.
pub fn key(p: &Painter, at: Pos2, shape: Shape, bright: bool, picked: bool, partly: bool) {
    let fill = if bright || picked { theme::TEXT } else { theme::SELECTED_EDGE };
    let edge = if picked || partly { Stroke::new(PLAYHEAD_LINE, theme::ACCENT) } else { Stroke::NONE };
    let r = if picked { KEY + 1.0 } else { KEY };
    match shape {
        Shape::Diamond => {
            let points = vec![at - vec2(0.0, r), at + vec2(r, 0.0), at + vec2(0.0, r), at - vec2(r, 0.0)];
            p.add(eframe::egui::Shape::convex_polygon(points, fill, edge));
        }
        Shape::Square => {
            p.rect(Rect::from_center_size(at, vec2(2.0 * r - 1.0, 2.0 * r - 1.0)), 0.0, fill, edge, StrokeKind::Middle);
        }
        Shape::Round => {
            p.circle(at, r - 0.5, fill, edge);
        }
    }
}

/// The rectangle dragged over keys to select them.
pub fn box_select(p: &Painter, from: Pos2, to: Pos2) {
    const FILL: u8 = 28;
    p.rect(
        Rect::from_two_pos(from, to),
        0.0,
        theme::a(theme::ACCENT, FILL),
        Stroke::new(theme::BORDER_WIDTH, theme::ACCENT),
        StrokeKind::Inside,
    );
}
