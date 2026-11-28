use super::*;
use eframe::egui::{pos2, vec2, Align2, Color32, FontId, Pos2, Rect, RichText, Stroke, StrokeKind};

pub struct States {
    pub sel: String,
    pub drag: Option<(String, (f32, f32))>,
    pub link_from: Option<String>,
    pub new_name: String,
    pub new_anim: String,
}

impl Default for States {
    fn default() -> Self {
        States { sel: String::new(), drag: None, link_from: None, new_name: String::new(), new_anim: String::new() }
    }
}

const BOX: egui::Vec2 = egui::Vec2::new(116.0, 32.0);

pub fn arrow_head(from: Pos2, to: Pos2) -> [Pos2; 3] {
    let direction: egui::Vec2 = (to - from).normalized();
    let normal: egui::Vec2 = vec2(-direction.y, direction.x);
    [to, to - direction * 10.0 + normal * 5.0, to - direction * 10.0 - normal * 5.0]
}

pub fn edge_point(center: Pos2, toward: Pos2) -> Pos2 {
    let half: egui::Vec2 = BOX * 0.5;
    let delta: egui::Vec2 = toward - center;
    if delta.length() < 1e-3 {
        return center;
    }
    let scale: f32 = (half.x / delta.x.abs().max(1e-3)).min(half.y / delta.y.abs().max(1e-3));
    center + delta * scale
}

impl Engine {
    pub(super) fn states_panel(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        if self.tree_panel(ui, acts) {
            return;
        }
        let data: Value = self.xf.x.sm.clone();
        if self.sel_class() != "AnimationTree" || data["has"].as_bool() != Some(true) {
            crate::forge_ui::empty(ui, "switch", "No state machine selected", "Select an AnimationTree whose root is a state machine to edit its states here.");
            return;
        }
        let sel: String = self.sel.clone();
        let anims: Vec<String> = data["anims"].as_array().map(|list| list.iter().filter_map(|name| name.as_str().map(String::from)).collect()).unwrap_or_default();
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.xf.x.states.new_name).hint_text("state name").desired_width(120.0));
            egui::ComboBox::from_id_salt("sm_anim").selected_text(if self.xf.x.states.new_anim.is_empty() { "animation" } else { self.xf.x.states.new_anim.as_str() }).show_ui(ui, |ui| {
                for name in &anims {
                    ui.selectable_value(&mut self.xf.x.states.new_anim, name.clone(), name);
                }
            });
            if ui.button("+ State").clicked() && !self.xf.x.states.new_name.trim().is_empty() {
                let name: String = self.xf.x.states.new_name.trim().to_string();
                let animation: String = self.xf.x.states.new_anim.clone();
                acts.push(Act::Call("sm_add", json!([sel.clone(), name, animation, 40.0, 40.0]), Rk::Quiet));
                self.xf.x.states.new_name.clear();
            }
            if ui.add_enabled(!self.xf.x.states.sel.is_empty(), egui::Button::new("Remove picked")).clicked() {
                let picked: String = std::mem::take(&mut self.xf.x.states.sel);
                acts.push(Act::Call("sm_remove", json!([sel.clone(), picked]), Rk::Quiet));
            }
            crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Drag to move. Shift+drag from one state onto another to link them. Click an arrow's dot for its settings, right-click to unlink.");
        });
        let area: Rect = ui.available_rect_before_wrap();
        let (response, painter): (egui::Response, egui::Painter) = ui.allocate_painter(area.size(), egui::Sense::click_and_drag());
        painter.rect_filled(response.rect, 6.0, theme::INK0);
        let origin: Pos2 = response.rect.left_top() + vec2(20.0, 20.0);
        let mut positions: Vec<(String, Pos2, String)> = Vec::new();
        for state in data["states"].as_array().cloned().unwrap_or_default() {
            let name: String = state["n"].as_str().unwrap_or("").to_string();
            let mut at: Pos2 = origin + vec2(state["x"].as_f64().unwrap_or(0.0) as f32, state["y"].as_f64().unwrap_or(0.0) as f32);
            if let Some((dragged, offset)) = &self.xf.x.states.drag {
                if *dragged == name {
                    at = origin + vec2(offset.0, offset.1);
                }
            }
            positions.push((name, at, state["a"].as_str().unwrap_or("").to_string()));
        }
        let centre_of = |name: &str| -> Option<Pos2> { positions.iter().find(|entry| entry.0 == name).map(|entry| entry.1 + BOX * 0.5) };
        let mut unlink: Option<(String, String)> = None;
        for pair in data["trans"].as_array().cloned().unwrap_or_default() {
            let (from, to): (&str, &str) = (pair[0].as_str().unwrap_or(""), pair[1].as_str().unwrap_or(""));
            if let (Some(a), Some(b)) = (centre_of(from), centre_of(to)) {
                let (start, end): (Pos2, Pos2) = (edge_point(a, b), edge_point(b, a));
                painter.line_segment([start, end], Stroke::new(1.6, theme::EMBER_DIM));
                painter.add(egui::Shape::convex_polygon(arrow_head(start, end).to_vec(), theme::EMBER_DIM, Stroke::NONE));
                let middle: Pos2 = pos2((start.x + end.x) * 0.5, (start.y + end.y) * 0.5);
                let dot: Rect = Rect::from_center_size(middle, vec2(12.0, 12.0));
                let hit: egui::Response = ui.interact(dot, egui::Id::new(("sm_link", from, to)), egui::Sense::click());
                painter.circle_filled(middle, 4.0, if hit.hovered() { theme::EMBER_HI } else { theme::EMBER });
                if hit.on_hover_text("Click for this link's settings. Right-click to unlink.").clicked() {
                    acts.push(Act::PickLink(Some((from.to_string(), to.to_string()))));
                }
                if ui.input(|i| i.pointer.secondary_clicked() && i.pointer.latest_pos().is_some_and(|p| dot.contains(p))) {
                    unlink = Some((from.to_string(), to.to_string()));
                }
            }
        }
        if let Some((from, to)) = unlink {
            acts.push(Act::Call("sm_disconnect", json!([sel.clone(), from, to]), Rk::Quiet));
        }
        let shift: bool = ui.input(|input| input.modifiers.shift);
        let pointer: Option<Pos2> = response.interact_pointer_pos().or(response.hover_pos());
        for (name, at, animation) in &positions {
            let rect: Rect = Rect::from_min_size(*at, BOX);
            let picked: bool = self.xf.x.states.sel == *name;
            painter.rect_filled(rect, 8.0, if picked { theme::INK3 } else { theme::INK2 });
            painter.rect_stroke(rect, 8.0, Stroke::new(if picked { 1.6 } else { 1.0 }, if picked { theme::EMBER } else { theme::INK3 }), StrokeKind::Inside);
            painter.text(rect.center() + vec2(0.0, -6.0), Align2::CENTER_CENTER, name, FontId::proportional(12.5), theme::BONE);
            painter.text(rect.center() + vec2(0.0, 8.0), Align2::CENTER_CENTER, if animation.is_empty() { "no animation" } else { animation.as_str() }, FontId::proportional(9.5), theme::BONE3);
        }
        let under = |point: Pos2| -> Option<String> { positions.iter().find(|entry| Rect::from_min_size(entry.1, BOX).contains(point)).map(|entry| entry.0.clone()) };
        if response.drag_started() {
            if let Some(point) = pointer {
                if let Some(name) = under(point) {
                    self.xf.x.states.sel = name.clone();
                    if shift {
                        self.xf.x.states.link_from = Some(name);
                    } else if let Some(entry) = positions.iter().find(|entry| entry.0 == name) {
                        self.xf.x.states.drag = Some((name, (entry.1.x - origin.x, entry.1.y - origin.y)));
                    }
                }
            }
        }
        if response.dragged() {
            if let Some((_, offset)) = self.xf.x.states.drag.as_mut() {
                let delta: egui::Vec2 = response.drag_delta();
                offset.0 += delta.x;
                offset.1 += delta.y;
            }
            if let (Some(from), Some(point)) = (&self.xf.x.states.link_from, pointer) {
                if let Some(start) = centre_of(from) {
                    painter.line_segment([start, point], Stroke::new(1.6, Color32::from_rgb(120, 220, 255)));
                }
            }
        }
        if response.drag_stopped() {
            if let Some((name, offset)) = self.xf.x.states.drag.take() {
                acts.push(Act::Call("sm_move", json!([sel.clone(), name, offset.0.max(0.0), offset.1.max(0.0)]), Rk::Quiet));
            }
            if let Some(from) = self.xf.x.states.link_from.take() {
                if let Some(to) = pointer.and_then(under) {
                    if to != from {
                        acts.push(Act::Call("sm_connect", json!([sel.clone(), from, to]), Rk::Quiet));
                    }
                }
            }
        }
        if response.clicked() {
            if let Some(point) = pointer {
                self.xf.x.states.sel = under(point).unwrap_or_default();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_sit_on_the_box_outline() {
        let centre: Pos2 = pos2(100.0, 100.0);
        let right: Pos2 = edge_point(centre, pos2(300.0, 100.0));
        assert!((right.x - 158.0).abs() < 0.01 && (right.y - 100.0).abs() < 0.01);
        let below: Pos2 = edge_point(centre, pos2(100.0, 300.0));
        assert!((below.y - 116.0).abs() < 0.01);
        assert_eq!(edge_point(centre, centre), centre);
    }

    #[test]
    fn arrow_heads_point_at_the_target() {
        let head: [Pos2; 3] = arrow_head(pos2(0.0, 0.0), pos2(50.0, 0.0));
        assert_eq!(head[0], pos2(50.0, 0.0));
        assert!(head[1].x < 50.0 && head[2].x < 50.0);
    }
}
