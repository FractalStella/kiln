use super::nav::{self, Cam3};
use crate::theme;
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Stroke, pos2, vec2};
use glam::Vec3;

pub enum Click {
    Axis(Vec3),
    ToggleOrtho,
}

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

fn balls(cam: &Cam3, center: Pos2, radius: f32) -> Vec<Ball> {
    let axes: [(Vec3, char, Color32); 3] = [(Vec3::X, 'X', theme::AXIS_X), (Vec3::Y, 'Y', theme::AXIS_Y), (Vec3::Z, 'Z', theme::AXIS_Z)];
    let mut out: Vec<Ball> = Vec::new();
    for (axis, letter, color) in axes {
        for sign in [1.0_f32, -1.0_f32] {
            let signed: Vec3 = axis * sign;
            let (sx, sy, depth) = nav::project_axis(cam, signed);
            out.push(Ball { depth, at: center + vec2(sx, sy) * radius, axis: signed, letter, color, positive: sign > 0.0 });
        }
    }
    out.sort_by(|a, b| b.depth.partial_cmp(&a.depth).unwrap_or(std::cmp::Ordering::Equal));
    out
}

pub fn draw(ui: &mut egui::Ui, area: Rect, cam: &Cam3, ortho: bool) -> Option<Click> {
    let painter: egui::Painter = ui.painter().clone();
    let center: Pos2 = pos2(area.center().x, area.top() + 50.0);
    painter.circle_filled(center, 46.0, theme::BACKGROUND.gamma_multiply(0.72));
    painter.circle_stroke(center, 46.0, Stroke::new(1.0, theme::CONTROL));
    let list: Vec<Ball> = balls(cam, center, 32.0);
    for ball in list.iter().filter(|b| b.positive) {
        painter.line_segment([center, ball.at], Stroke::new(1.6, ball.color.gamma_multiply(0.7)));
    }
    let mut clicked: Option<Click> = None;
    for (index, ball) in list.iter().enumerate() {
        let radius: f32 = if ball.positive { 9.0 } else { 6.5 };
        let hit: Rect = Rect::from_center_size(ball.at, vec2(radius * 2.0 + 4.0, radius * 2.0 + 4.0));
        let response: egui::Response =
            crate::theme::kit::name(ui, ui.interact(hit, egui::Id::unique(("viewcube", index)), egui::Sense::click()), "View cube");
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
            clicked = Some(Click::Axis(ball.axis));
        }
    }
    let pill: Rect = Rect::from_center_size(pos2(center.x, center.y + 62.0), vec2(64.0, 20.0));
    let pill_response: egui::Response = crate::theme::kit::name(
        ui,
        ui.interact(pill, egui::Id::unique("viewcube_projection"), egui::Sense::click()),
        "Switch between perspective and orthographic",
    );
    let fill: Color32 = if pill_response.hovered() { theme::DOCK } else { theme::BACKGROUND.gamma_multiply(0.72) };
    painter.rect_filled(pill, 10.0, fill);
    painter.rect_stroke(pill, 10.0, Stroke::new(1.0, theme::CONTROL), egui::StrokeKind::Inside);
    painter.text(
        pill.center(),
        egui::Align2::CENTER_CENTER,
        if ortho { "Ortho" } else { "Persp" },
        FontId::proportional(crate::theme::text::SMALL),
        theme::TEXT_SECONDARY,
    );
    if pill_response.on_hover_text("Switch between perspective and orthographic  5").clicked() {
        clicked = Some(Click::ToggleOrtho);
    }
    clicked
}
