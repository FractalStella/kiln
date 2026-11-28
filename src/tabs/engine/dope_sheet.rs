use super::*;
use eframe::egui::{pos2, vec2, Align2, Color32, FontId, Rect, RichText, Stroke};

pub const EASES: [(&str, f32); 6] = [("Step (hold the value)", 0.0), ("Linear", 1.0), ("Ease in", 2.0), ("Ease out", 0.5), ("Ease in and out", -2.0), ("Ease out and in", -0.5)];

pub fn ease_curve(t: f32, curve: f32) -> f32 {
    let x: f32 = t.clamp(0.0, 1.0);
    if curve == 0.0 {
        return 0.0;
    }
    if curve > 0.0 {
        if curve < 1.0 {
            1.0 - (1.0 - x).powf(1.0 / curve)
        } else {
            x.powf(curve)
        }
    } else if x < 0.5 {
        (x * 2.0).powf(-curve) * 0.5
    } else {
        (1.0 - (1.0 - (x - 0.5) * 2.0).powf(-curve)) * 0.5 + 0.5
    }
}

pub fn nice_step(pixels_per_second: f32) -> f32 {
    for step in [0.05_f32, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0] {
        if step * pixels_per_second >= 54.0 {
            return step;
        }
    }
    60.0
}

pub struct Dope {
    pub sel: Option<(usize, usize)>,
    pub drag: Option<(usize, usize, f32)>,
    pub curves: bool,
    pub record: bool,
    pub zoom: f32,
    pub scroll: f32,
}

impl Default for Dope {
    fn default() -> Self {
        Dope { sel: None, drag: None, curves: false, record: false, zoom: 1.0, scroll: 0.0 }
    }
}

fn pretty_track(path: &str) -> String {
    path.replace(':', "  ·  ").replace('/', " / ")
}

impl Engine {
    pub(super) fn record_keys(&mut self) {
        if !self.xf.x.dope.record || self.anim_for.is_empty() || self.anim_cur.is_empty() {
            return;
        }
        let property: &str = match self.xf.tool {
            2 => "rotation",
            3 => "scale",
            _ => "position",
        };
        let player: String = self.anim_for.clone();
        let animation: String = self.anim_cur.clone();
        let time: f32 = self.anim_time;
        for target in self.selected_paths() {
            if target == self.anim_for {
                continue;
            }
            self.call("anim_key", json!([player.clone(), animation.clone(), target, property, time]), Rk::Quiet);
        }
        self.call("anims", json!([player]), Rk::Anims);
    }

    pub(super) fn dope_sheet(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>, anim: Option<&Value>, length: f32, player: &str, name: &str) {
        let tracks: Vec<Value> = anim.and_then(|value| value["tracks"].as_array().cloned()).unwrap_or_default();
        ui.horizontal(|ui| {
            let record_label: RichText = RichText::new(if self.xf.x.dope.record { "● Recording" } else { "○ Record" }).color(if self.xf.x.dope.record { Color32::from_rgb(230, 90, 80) } else { theme::BONE2 });
            if ui.selectable_label(self.xf.x.dope.record, record_label).on_hover_text("While on, moving, turning or scaling a node in the view keys it at the playhead").clicked() {
                self.xf.x.dope.record = !self.xf.x.dope.record;
            }
            ui.selectable_value(&mut self.xf.x.dope.curves, true, "Curves").on_hover_text("Draw the values as lines");
            if self.xf.x.dope.curves && ui.button("Keys only").clicked() {
                self.xf.x.dope.curves = false;
            }
            ui.label(RichText::new(format!("{} track(s)   Ctrl+scroll zooms   Del removes the picked key   right-click a key for its easing", tracks.len())).color(theme::BONE3).size(11.0));
        });
        let label_width: f32 = 170.0;
        let row_height: f32 = if self.xf.x.dope.curves { 44.0 } else { 22.0 };
        let timeline_width: f32 = (ui.available_width() - label_width - 12.0).max(120.0);
        let zoom: f32 = self.xf.x.dope.zoom.clamp(1.0, 24.0);
        let span: f32 = (length / zoom).max(0.05);
        let pixels_per_second: f32 = timeline_width / span;
        let start: f32 = self.xf.x.dope.scroll.clamp(0.0, (length - span).max(0.0));
        let hovering: bool = ui.rect_contains_pointer(ui.max_rect());
        if hovering {
            let (scroll_y, scroll_x, command): (f32, f32, bool) = ui.input(|input| (input.smooth_scroll_delta.y, input.smooth_scroll_delta.x, input.modifiers.command));
            if command && scroll_y != 0.0 {
                self.xf.x.dope.zoom = (zoom * (1.0 + scroll_y * 0.004)).clamp(1.0, 24.0);
            } else if scroll_x != 0.0 {
                self.xf.x.dope.scroll = (start - scroll_x / pixels_per_second).clamp(0.0, (length - span).max(0.0));
            }
        }
        let to_x = |time: f32, left: f32| -> f32 { left + (time - start) * pixels_per_second };
        let mut seek: Option<f32> = None;
        ui.horizontal(|ui| {
            ui.add_space(label_width);
            let (ruler, response): (Rect, egui::Response) = ui.allocate_exact_size(vec2(timeline_width, 18.0), egui::Sense::click_and_drag());
            let painter: egui::Painter = ui.painter().clone();
            painter.rect_filled(ruler, 3.0, theme::INK0);
            let step: f32 = nice_step(pixels_per_second);
            let mut tick: f32 = (start / step).floor() * step;
            while tick <= start + span + step {
                let x: f32 = to_x(tick, ruler.left());
                if x >= ruler.left() && x <= ruler.right() {
                    painter.line_segment([pos2(x, ruler.bottom() - 6.0), pos2(x, ruler.bottom())], Stroke::new(1.0, theme::BONE3));
                    painter.text(pos2(x + 3.0, ruler.top() + 1.0), Align2::LEFT_TOP, format!("{tick:.2}").trim_end_matches('0').trim_end_matches('.').to_string(), FontId::monospace(9.0), theme::BONE3);
                }
                tick += step;
            }
            if response.dragged() || response.clicked() {
                if let Some(point) = response.interact_pointer_pos() {
                    seek = Some((start + (point.x - ruler.left()) / pixels_per_second).clamp(0.0, length));
                }
            }
        });
        let mut commit_move: Option<(usize, usize, f32)> = None;
        let mut delete_key: Option<(usize, usize)> = None;
        let mut ease_key: Option<(usize, usize, f32)> = None;
        let playhead: f32 = self.anim_time;
        let delete_pressed: bool = ui.input(|input| input.key_pressed(egui::Key::Delete));
        egui::ScrollArea::vertical().id_salt("eng_tracks").auto_shrink([false, false]).show(ui, |ui| {
            for (track_index, track) in tracks.iter().enumerate() {
                ui.horizontal(|ui| {
                    self.track_label(ui, acts, track, track_index, vec2(label_width, row_height), player, name, pretty_track(track["p"].as_str().unwrap_or("")));
                    let (rect, response): (Rect, egui::Response) = ui.allocate_exact_size(vec2(timeline_width, row_height), egui::Sense::click_and_drag());
                    let painter: egui::Painter = ui.painter().with_clip_rect(rect);
                    painter.rect_filled(rect, 3.0, theme::INK1);
                    let times: Vec<f32> = track["k"].as_array().map(|list| list.iter().map(|time| time.as_f64().unwrap_or(0.0) as f32).collect()).unwrap_or_default();
                    let values: Vec<Option<f32>> = track["kv"].as_array().map(|list| list.iter().map(|value| value.as_f64().map(|number| number as f32)).collect()).unwrap_or_default();
                    let curves: Vec<f32> = track["kt"].as_array().map(|list| list.iter().map(|value| value.as_f64().unwrap_or(1.0) as f32).collect()).unwrap_or_default();
                    let numeric: bool = !values.is_empty() && values.iter().all(|value| value.is_some());
                    if self.xf.x.dope.curves && numeric && times.len() > 1 {
                        let numbers: Vec<f32> = values.iter().map(|value| value.unwrap_or(0.0)).collect();
                        let (low, high): (f32, f32) = numbers.iter().fold((f32::MAX, f32::MIN), |acc, value| (acc.0.min(*value), acc.1.max(*value)));
                        let scale: f32 = if (high - low).abs() < 1e-6 { 1.0 } else { high - low };
                        let y_of = |value: f32| -> f32 { rect.bottom() - 5.0 - (value - low) / scale * (rect.height() - 10.0) };
                        for pair in 0..times.len() - 1 {
                            let mut previous: Pos2Opt = None;
                            for step in 0..=14 {
                                let t: f32 = step as f32 / 14.0;
                                let time: f32 = times[pair] + (times[pair + 1] - times[pair]) * t;
                                let value: f32 = numbers[pair] + (numbers[pair + 1] - numbers[pair]) * ease_curve(t, *curves.get(pair).unwrap_or(&1.0));
                                let point: egui::Pos2 = pos2(to_x(time, rect.left()), y_of(value));
                                if let Some(last) = previous {
                                    painter.line_segment([last, point], Stroke::new(1.3, theme::EMBER_DIM));
                                }
                                previous = Some(point);
                            }
                        }
                    }
                    for (key_index, time) in times.iter().enumerate() {
                        let mut shown: f32 = *time;
                        if let Some((track_drag, key_drag, live)) = self.xf.x.dope.drag {
                            if track_drag == track_index && key_drag == key_index {
                                shown = live;
                            }
                        }
                        let x: f32 = to_x(shown, rect.left());
                        let y: f32 = if self.xf.x.dope.curves && numeric { let numbers: Vec<f32> = values.iter().map(|value| value.unwrap_or(0.0)).collect(); let (low, high) = numbers.iter().fold((f32::MAX, f32::MIN), |acc, value| (acc.0.min(*value), acc.1.max(*value))); let scale = if (high - low).abs() < 1e-6 { 1.0 } else { high - low }; rect.bottom() - 5.0 - (numbers[key_index] - low) / scale * (rect.height() - 10.0) } else { rect.center().y };
                        let chosen: bool = self.xf.x.dope.sel == Some((track_index, key_index));
                        let color: Color32 = if chosen { theme::EMBER_HI } else { theme::EMBER };
                        painter.add(egui::Shape::convex_polygon(vec![pos2(x, y - 5.5), pos2(x + 5.5, y), pos2(x, y + 5.5), pos2(x - 5.5, y)], color, Stroke::new(1.0, theme::INK0)));
                    }
                    if self.xf.x.dope.curves && numeric && track["t"].as_i64() == Some(6) {
                        let numbers: Vec<f32> = values.iter().map(|value| value.unwrap_or(0.0)).collect();
                        let (low, high): (f32, f32) = numbers.iter().fold((f32::MAX, f32::MIN), |acc, value| (acc.0.min(*value), acc.1.max(*value)));
                        let scale: f32 = if (high - low).abs() < 1e-6 { 1.0 } else { high - low };
                        let per_value: f32 = (rect.height() - 10.0) / scale;
                        let left: f32 = rect.left();
                        let bottom: f32 = rect.bottom();
                        self.bezier_handles(ui, acts, track, track_index, &|time: f32, value: f32| pos2(left + (time - start) * pixels_per_second, bottom - 5.0 - (value - low) * per_value), (pixels_per_second, per_value), player, name);
                    }
                    let playhead_x: f32 = to_x(playhead, rect.left());
                    painter.line_segment([pos2(playhead_x, rect.top()), pos2(playhead_x, rect.bottom())], Stroke::new(1.2, theme::BONE));
                    let pick = |point: egui::Pos2| -> Option<usize> { times.iter().enumerate().find(|(_, time)| (to_x(**time, rect.left()) - point.x).abs() < 7.0).map(|entry| entry.0) };
                    if response.drag_started() || response.secondary_clicked() {
                        if let Some(point) = response.interact_pointer_pos() {
                            if let Some(found) = pick(point) {
                                self.xf.x.dope.sel = Some((track_index, found));
                                if response.drag_started() {
                                    self.xf.x.dope.drag = Some((track_index, found, times[found]));
                                }
                            } else if response.drag_started() {
                                seek = Some((start + (point.x - rect.left()) / pixels_per_second).clamp(0.0, length));
                            }
                        }
                    }
                    if response.dragged() {
                        if let (Some((track_drag, key_drag, _)), Some(point)) = (self.xf.x.dope.drag, response.interact_pointer_pos()) {
                            if track_drag == track_index {
                                self.xf.x.dope.drag = Some((track_drag, key_drag, (start + (point.x - rect.left()) / pixels_per_second).clamp(0.0, length)));
                            }
                        } else if let Some(point) = response.interact_pointer_pos() {
                            seek = Some((start + (point.x - rect.left()) / pixels_per_second).clamp(0.0, length));
                        }
                    }
                    if response.drag_stopped() {
                        if let Some((track_drag, key_drag, live)) = self.xf.x.dope.drag.take() {
                            if track_drag == track_index && (live - times.get(key_drag).copied().unwrap_or(live)).abs() > 1e-4 {
                                commit_move = Some((track_drag, key_drag, live));
                            }
                        }
                    }
                    if response.clicked() {
                        if let Some(point) = response.interact_pointer_pos() {
                            match pick(point) {
                                Some(found) => self.xf.x.dope.sel = Some((track_index, found)),
                                None => {
                                    self.xf.x.dope.sel = None;
                                    seek = Some((start + (point.x - rect.left()) / pixels_per_second).clamp(0.0, length));
                                }
                            }
                        }
                    }
                    response.context_menu(|ui| {
                        if let Some((track_sel, key_sel)) = self.xf.x.dope.sel {
                            if track_sel == track_index {
                                ui.label(RichText::new("Easing of this key").color(theme::BONE3).size(11.0));
                                for (label, value) in EASES {
                                    if ui.button(label).clicked() {
                                        ease_key = Some((track_sel, key_sel, value));
                                        ui.close();
                                    }
                                }
                                if ui.button("Remove this key").clicked() {
                                    delete_key = Some((track_sel, key_sel));
                                    ui.close();
                                }
                            }
                        }
                    });
                });
            }
        });
        if delete_pressed {
            if let Some(selected) = self.xf.x.dope.sel {
                delete_key = Some(selected);
            }
        }
        let refresh: bool = commit_move.is_some() || delete_key.is_some() || ease_key.is_some();
        let grid: f32 = anim.and_then(|value| value["step"].as_f64()).unwrap_or(0.1) as f32;
        let snapping: bool = self.xf.x.anim.snap;
        let commit_move = commit_move.map(|(track, key, time)| (track, key, super::anim_ed::snapped(time, grid, snapping)));
        let seek = seek.map(|time| super::anim_ed::snapped(time, grid, snapping));
        if let Some((track, key, time)) = commit_move {
            acts.push(Act::Call("anim_key_move", json!([player, name, track, key, time]), Rk::Quiet));
        }
        if let Some((track, key)) = delete_key {
            acts.push(Act::Call("anim_key_del", json!([player, name, track, key]), Rk::Quiet));
            self.xf.x.dope.sel = None;
        }
        if let Some((track, key, value)) = ease_key {
            acts.push(Act::Call("anim_key_ease", json!([player, name, track, key, value]), Rk::Quiet));
        }
        if refresh {
            acts.push(Act::Call("anims", json!([player]), Rk::Anims));
        }
        if let Some(time) = seek {
            self.anim_time = time;
            self.anim_play = false;
            acts.push(Act::Call("anim_seek", json!([player, name, time]), Rk::Quiet));
        }
    }
}

type Pos2Opt = Option<egui::Pos2>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_matches_the_standard_shapes() {
        assert_eq!(ease_curve(0.5, 1.0), 0.5);
        assert!(ease_curve(0.5, 2.0) < 0.5);
        assert!(ease_curve(0.5, 0.5) > 0.5);
        assert_eq!(ease_curve(0.3, 0.0), 0.0);
        assert!((ease_curve(0.5, -2.0) - 0.5).abs() < 1e-5);
        assert!(ease_curve(0.25, -2.0) < 0.25);
        assert_eq!(ease_curve(1.0, 2.0), 1.0);
        assert_eq!(ease_curve(0.0, 3.0), 0.0);
    }

    #[test]
    fn ruler_steps_keep_labels_apart() {
        assert_eq!(nice_step(1000.0), 0.1);
        assert_eq!(nice_step(100.0), 1.0);
        assert_eq!(nice_step(20.0), 5.0);
        assert!(nice_step(0.1) >= 30.0);
    }

    #[test]
    fn track_names_are_readable() {
        assert_eq!(pretty_track("Cube:position"), "Cube  ·  position");
    }
}
