//! The directions of a 3D view, in its corner: turns with the view, and a click looks along that direction.
use crate::theme;
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Stroke, pos2, vec2};
use glam::Vec3;

struct Ball {
    depth: f32,
    at: Pos2,
    axis: Vec3,
    letter: char,
    color: Color32,
    positive: bool,
}

fn axis_name(axis: Vec3) -> &'static str {
    if axis.x > 0.5 {
        "Right"
    } else if axis.x < -0.5 {
        "Left"
    } else if axis.y > 0.5 {
        "Top"
    } else if axis.y < -0.5 {
        "Bottom"
    } else if axis.z > 0.5 {
        "Front"
    } else {
        "Back"
    }
}

/// How far to the right, down and away from the eye a direction of the scene points in the view.
pub type Seen<'a> = &'a dyn Fn(Vec3) -> (f32, f32, f32);

fn balls(seen: Seen, center: Pos2, radius: f32) -> Vec<Ball> {
    let axes: [(Vec3, char, Color32); 3] = [(Vec3::X, 'X', theme::AXIS_X), (Vec3::Y, 'Y', theme::AXIS_Y), (Vec3::Z, 'Z', theme::AXIS_Z)];
    let mut out: Vec<Ball> = Vec::new();
    for (axis, letter, color) in axes {
        for sign in [1.0_f32, -1.0_f32] {
            let signed: Vec3 = axis * sign;
            let (sx, sy, depth) = seen(signed);
            out.push(Ball { depth, at: center + vec2(sx, sy) * radius, axis: signed, letter, color, positive: sign > 0.0 });
        }
    }
    out.sort_by(|a, b| b.depth.partial_cmp(&a.depth).unwrap_or(std::cmp::Ordering::Equal));
    out
}

/// The cube of view directions; returns the one clicked.
pub fn draw(ui: &mut egui::Ui, area: Rect, seen: Seen) -> Option<Vec3> {
    let painter: egui::Painter = ui.painter().clone();
    let center: Pos2 = pos2(area.center().x, area.top() + 50.0);
    painter.circle_filled(center, 46.0, theme::SHADOW.gamma_multiply(0.72));
    painter.circle_stroke(center, 46.0, Stroke::new(1.0, theme::CONTROL));
    let list: Vec<Ball> = balls(seen, center, 32.0);
    for ball in list.iter().filter(|b| b.positive) {
        painter.line_segment([center, ball.at], Stroke::new(1.6, ball.color.gamma_multiply(0.7)));
    }
    let mut clicked: Option<Vec3> = None;
    for (index, ball) in list.iter().enumerate() {
        let radius: f32 = if ball.positive { 9.0 } else { 6.5 };
        let hit: Rect = Rect::from_center_size(ball.at, vec2(radius * 2.0 + 4.0, radius * 2.0 + 4.0));
        let response: egui::Response =
            crate::theme::kit::name(ui, ui.interact(hit, ui.scope_id().with(("viewcube", index)), egui::Sense::click()), "View cube");
        let base: Color32 = if ball.positive { ball.color } else { ball.color.gamma_multiply(0.45) };
        let color: Color32 = if response.hovered() { theme::TEXT } else { base };
        painter.circle_filled(ball.at, radius, color);
        if ball.positive {
            painter.text(
                ball.at,
                egui::Align2::CENTER_CENTER,
                ball.letter.to_string(),
                FontId::proportional(crate::theme::text::SMALL),
                theme::BACKGROUND,
            );
        }
        if response.on_hover_text(format!("{} view", axis_name(ball.axis))).clicked() {
            clicked = Some(ball.axis);
        }
    }
    clicked
}
