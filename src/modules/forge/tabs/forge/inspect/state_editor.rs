use super::*;
use eframe::egui::{Align2, FontId, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};

pub struct States {
    pub sel: String,
    pub drag: Option<(String, (f32, f32))>,
    pub link_from: Option<String>,
    pub new_name: String,
    pub new_anim: String,
    pub polled: Option<std::time::Instant>,
}

impl Default for States {
    fn default() -> Self {
        States { sel: String::new(), drag: None, link_from: None, new_name: String::new(), new_anim: String::new(), polled: None }
    }
}

const BOX: egui::Vec2 = egui::Vec2::new(150.0, 48.0);

pub fn free_spot(taken: &[(f32, f32)], width: f32) -> (f32, f32) {
    let columns = (((width - BOX.x - 40.0) / (BOX.x + 40.0)).floor().max(0.0) as usize) + 1;
    for slot in 0..400 {
        let spot = (40.0 + (slot % columns) as f32 * (BOX.x + 40.0), 30.0 + (slot / columns) as f32 * (BOX.y + 34.0));
        if taken.iter().all(|other| (other.0 - spot.0).abs() >= BOX.x + 12.0 || (other.1 - spot.1).abs() >= BOX.y + 12.0) {
            return spot;
        }
    }
    (40.0, 30.0)
}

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
            crate::forge_ui::empty(ui, "switch", "No state machine selected", "Select an AnimationTree that uses a state machine.");
            return;
        }
        let sel: String = self.sel.clone();
        let anims: Vec<String> = data["anims"]
            .as_array()
            .map(|list| list.iter().filter_map(|name| name.as_str().map(String::from)).collect())
            .unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            ui.add(crate::theme::kit::TextEdit::singleline(&mut self.xf.x.states.new_name).hint_text("state name").desired_width(120.0));
            crate::theme::kit::ComboBox::from_id_salt("sm_anim")
                .selected_text(if self.xf.x.states.new_anim.is_empty() { "animation" } else { self.xf.x.states.new_anim.as_str() })
                .show_ui(ui, |ui| {
                    for name in &anims {
                        crate::theme::kit::selectable_value(ui, &mut self.xf.x.states.new_anim, name.clone(), name);
                    }
                });
            if crate::theme::btn(ui, "+ State").clicked() && !self.xf.x.states.new_name.trim().is_empty() {
                let name: String = self.xf.x.states.new_name.trim().to_string();
                let animation: String = self.xf.x.states.new_anim.clone();
                let taken: Vec<(f32, f32)> = data["states"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|state| (state["x"].as_f64().unwrap_or(0.0) as f32, state["y"].as_f64().unwrap_or(0.0) as f32))
                    .collect();
                let spot = free_spot(&taken, ui.max_rect().width().max(400.0));
                acts.push(Act::Call("sm_add", json!([sel.clone(), name, animation, spot.0, spot.1]), Rk::Quiet));
                self.xf.x.states.new_name.clear();
            }
            if crate::theme::btn_if(ui, !self.xf.x.states.sel.is_empty(), crate::theme::danger("Remove picked"))
                .on_disabled_hover_text("Pick states first")
                .clicked()
            {
                let picked: String = std::mem::take(&mut self.xf.x.states.sel);
                acts.push(Act::Call("sm_remove", json!([sel.clone(), picked]), Rk::Quiet));
            }
            crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Shift+drag between two states to link them.");
        });
        let area: Rect = ui.available_rect_before_wrap();
        let (response, painter): (egui::Response, egui::Painter) = ui.allocate_painter(area.size(), egui::Sense::click_and_drag());
        painter.rect_filled(response.rect, 6.0, theme::BACKGROUND);
        let mut dot_y: f32 = response.rect.top() + 12.0;
        while dot_y < response.rect.bottom() {
            let mut dot_x: f32 = response.rect.left() + 12.0;
            while dot_x < response.rect.right() {
                painter.circle_filled(pos2(dot_x, dot_y), 0.9, theme::SEPARATOR);
                dot_x += 24.0;
            }
            dot_y += 24.0;
        }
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
        let mut rules: Vec<(Pos2, String, f32)> = Vec::new();
        for pair in data["trans"].as_array().cloned().unwrap_or_default() {
            let (from, to): (&str, &str) = (pair[0].as_str().unwrap_or(""), pair[1].as_str().unwrap_or(""));
            if let (Some(a), Some(b)) = (centre_of(from), centre_of(to)) {
                let both_ways: bool = data["trans"]
                    .as_array()
                    .is_some_and(|list| list.iter().any(|other| other[0].as_str() == Some(to) && other[1].as_str() == Some(from)));
                let along: egui::Vec2 = (b - a).normalized();
                let aside: egui::Vec2 = if both_ways { vec2(-along.y, along.x) * 11.0 } else { egui::Vec2::ZERO };
                let (start, end): (Pos2, Pos2) = (edge_point(a, b) + aside, edge_point(b, a) + aside);
                painter.line_segment([start, end], Stroke::new(1.6, theme::TEXT_MUTED));
                painter.add(egui::Shape::convex_polygon(arrow_head(start, end).to_vec(), theme::TEXT_SECONDARY, Stroke::NONE));
                let middle: Pos2 = pos2((start.x + end.x) * 0.5, (start.y + end.y) * 0.5);
                if let Some(rule) = pair[2].as_str().filter(|rule| !rule.is_empty()) {
                    let outward: egui::Vec2 = if both_ways {
                        aside.normalized()
                    } else {
                        let side = vec2(-along.y, along.x);
                        if side.y > 0.0 { -side } else { side }
                    };
                    rules.push((middle + outward * 13.0, rule.to_string(), ((end - start).length() - 8.0).max(60.0)));
                }
                let dot: Rect = Rect::from_center_size(middle, vec2(12.0, 12.0));
                let hit: egui::Response = crate::theme::kit::name(
                    ui,
                    ui.interact(dot, egui::Id::unique(("sm_link", from, to)), egui::Sense::click()),
                    "State link",
                );
                painter.circle_filled(middle, 4.0, if hit.hovered() { theme::ACCENT } else { theme::ACCENT_FILL });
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
            let running: bool = data["now"].as_str() == Some(name.as_str());
            painter.rect_filled(rect, 9.0, if picked { theme::SELECTED } else { theme::DOCK });
            painter.rect_stroke(
                rect,
                9.0,
                Stroke::new(if picked { 2.0 } else { 1.0 }, if picked { theme::ACCENT } else { theme::SEPARATOR }),
                StrokeKind::Inside,
            );
            if running {
                painter.rect_stroke(rect.expand(3.0), 11.0, Stroke::new(2.0, theme::SUCCESS), StrokeKind::Outside);
                painter.add(egui::Shape::convex_polygon(
                    vec![rect.left_top() + vec2(7.0, 5.0), rect.left_top() + vec2(14.0, 9.0), rect.left_top() + vec2(7.0, 13.0)],
                    theme::SUCCESS,
                    Stroke::NONE,
                ));
            }
            theme::text_fit(
                &painter,
                rect.center() + vec2(0.0, -8.0),
                Align2::CENTER_CENTER,
                name,
                FontId::new(crate::theme::text::BODY, theme::semibold()),
                theme::TEXT,
                BOX.x - 14.0,
                true,
            );
            theme::text_fit(
                &painter,
                rect.center() + vec2(0.0, 10.0),
                Align2::CENTER_CENTER,
                if animation.is_empty() { "no animation" } else { animation.as_str() },
                FontId::proportional(crate::theme::text::SMALL),
                theme::TEXT_SECONDARY,
                BOX.x - 14.0,
                true,
            );
        }
        for (at, rule, room) in &rules {
            let font = FontId::proportional(crate::theme::text::SMALL);
            let shown = theme::elide(&painter, rule, &font, *room, false);
            let size = painter.layout_no_wrap(shown.clone(), font.clone(), theme::ACCENT).size();
            painter.rect_filled(Rect::from_center_size(*at, size + vec2(8.0, 2.0)), 4.0, theme::BACKGROUND);
            painter.text(*at, Align2::CENTER_CENTER, shown, font, theme::ACCENT);
        }
        let under = |point: Pos2| -> Option<String> {
            positions.iter().find(|entry| Rect::from_min_size(entry.1, BOX).contains(point)).map(|entry| entry.0.clone())
        };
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
                    painter.line_segment([start, point], Stroke::new(1.6, crate::theme::GROUP_6));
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
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/inspect/state_editor/tests.rs"]
mod tests;
