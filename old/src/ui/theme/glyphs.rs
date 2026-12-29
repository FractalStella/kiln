// Icon buttons, the eye and the lock are in crates/controls/src/button.rs; `scaled` is Icon::draw_sized. What is left:
// collider_toggle, radio_eye and switch_icon go with Rig.
// The drawings of the icons are in crates/look/src/icon.rs, with their names; what is left here goes to controls/.
use super::*;

pub fn collider_toggle(ui: &mut egui::Ui, role: u8, tip: &str) -> egui::Response {
    icon_button(ui, tip, |p, c, hot| {
        let green = GROUP_4;
        let col = match role {
            0 => {
                if hot {
                    TEXT_SECONDARY
                } else {
                    SEPARATOR
                }
            }
            _ => green,
        };
        let st = Stroke::new(1.3, col);
        let r = Rect::from_center_size(c, vec2(10.0, 10.0));
        p.rect_stroke(r, 1.0, st, StrokeKind::Inside);
        if role == 1 {
            p.rect_filled(r.shrink(2.5), 0.5, col);
        }
        if role == 2 {
            p.line_segment([r.left_top(), r.right_bottom()], Stroke::new(1.0, col));
            p.line_segment([r.right_top(), r.left_bottom()], Stroke::new(1.0, col));
        }
    })
}

pub fn radio_eye(ui: &mut egui::Ui, on: bool) -> egui::Response {
    icon_button(ui, "show this option", |p, c, hot| {
        let col = if on {
            ACCENT
        } else if hot {
            TEXT_SECONDARY
        } else {
            TEXT_MUTED
        };
        p.circle_stroke(c, 5.5, Stroke::new(1.3, col));
        if on {
            p.circle_filled(c, 3.0, col);
        }
    })
}

pub fn switch_icon(ui: &mut egui::Ui, col: Color32) {
    let (rect, resp) = ui.allocate_exact_size(vec2(18.0, 16.0), egui::Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    let st = Stroke::new(1.3, col);
    let pt = |x: f32, y: f32| pos2(c.x + x, c.y + y);
    p.add(Shape::closed_line(vec![pt(-8.0, 6.0), pt(-8.0, -5.0), pt(-3.0, -5.0), pt(-1.5, -3.0), pt(8.0, -3.0), pt(8.0, 6.0)], st));
    for (i, x) in [-4.5f32, 0.0, 4.5].iter().enumerate() {
        if i == 1 {
            p.circle_filled(pt(*x, 1.5), 1.9, col);
        } else {
            p.circle_stroke(pt(*x, 1.5), 1.6, Stroke::new(1.0, a(col, 150)));
        }
    }
    resp.on_hover_text("Swap set: exactly one option is shown");
}

