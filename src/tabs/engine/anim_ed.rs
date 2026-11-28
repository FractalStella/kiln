use super::*;
use eframe::egui::{pos2, vec2, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind};

pub const TRACK_KINDS: [(i64, &str, &str); 9] = [
    (0, "Property", "property, e.g. modulate or position:x"),
    (1, "3D position", "bone name (leave empty for the node)"),
    (2, "3D rotation", "bone name (leave empty for the node)"),
    (3, "3D size", "bone name (leave empty for the node)"),
    (4, "Blend shape", "blend shape name"),
    (5, "Call a method", ""),
    (6, "Bezier curve", "number property, e.g. position:x"),
    (7, "Sound", ""),
    (8, "Play another animation", ""),
];
const LOOPS: [&str; 3] = ["Once", "Loop", "Ping-pong"];
const INTERPOLATIONS: [&str; 3] = ["Nearest", "Linear", "Cubic"];
const UPDATES: [&str; 3] = ["Continuous", "Discrete", "Capture"];

#[derive(Default)]
pub struct AnimEd {
    pub kind: i64,
    pub node: String,
    pub extra: String,
    pub snap: bool,
    pub onion: bool,
    pub onion_count: i64,
    pub onion_sent: String,
    pub libraries_open: bool,
    pub libraries: Value,
    pub autoplay: String,
    pub root_motion: String,
    pub new_library: String,
    pub library_file: String,
    pub rename: Option<(String, String, String)>,
    pub key_text: String,
    pub key_for: String,
    pub insert_text: String,
    pub tree: Value,
    pub link: Option<(String, String)>,
    pub link_info: Value,
    pub point_anim: String,
    pub graph_drag: Option<(String, egui::Vec2)>,
    pub wire_from: Option<String>,
}

pub(super) fn snapped(time: f32, step: f32, on: bool) -> f32 {
    if on && step > 0.0001 {
        (time / step).round() * step
    } else {
        time
    }
}

fn walk_nodes(node: &Value, out: &mut Vec<String>) {
    if let Some(path) = node["p"].as_str() {
        out.push(path.to_string());
    }
    for child in node["k"].as_array().into_iter().flatten() {
        walk_nodes(child, out);
    }
}

impl Engine {
    pub(super) fn anim_reload(&self, acts: &mut Vec<Act>) {
        acts.push(Act::Call("anims", json!([self.sel.clone()]), Rk::Anims));
    }

    pub(super) fn anim_extra_bar(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>, animation: Option<&Value>, name: &str) {
        let player: String = self.sel.clone();
        let loop_mode: usize = animation.and_then(|a| a["loop_mode"].as_u64()).unwrap_or(0) as usize;
        let step: f64 = animation.and_then(|a| a["step"].as_f64()).unwrap_or(0.1);
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("anim_loop").selected_text(LOOPS[loop_mode.min(2)]).width(90.0).show_ui(ui, |ui| {
                for (index, label) in LOOPS.iter().enumerate() {
                    if ui.selectable_label(loop_mode == index, *label).clicked() {
                        acts.push(Act::Call("anim_settings", json!([player, name, "loop", index]), Rk::Quiet));
                        self.anim_reload(acts);
                    }
                }
            });
            ui.checkbox(&mut self.xf.x.anim.snap, "Snap");
            let mut wanted: f64 = step;
            let drag = ui.add(egui::DragValue::new(&mut wanted).range(0.001..=10.0).speed(0.005).suffix(" s"));
            if (drag.drag_stopped() || drag.lost_focus()) && (wanted - step).abs() > 1e-6 {
                acts.push(Act::Call("anim_settings", json!([player, name, "step", wanted]), Rk::Quiet));
                self.anim_reload(acts);
            }
            let mut starts: bool = self.xf.x.anim.autoplay == name;
            if ui.checkbox(&mut starts, "Plays on start").changed() {
                let value: &str = if starts { name } else { "" };
                acts.push(Act::Call("anim_settings", json!([player, name, "autoplay", value]), Rk::Quiet));
                self.anim_reload(acts);
            }
            ui.separator();
            ui.checkbox(&mut self.xf.x.anim.onion, "Onion skin").on_hover_text("Faint pictures of the frames before (red) and after (blue)");
            if self.xf.x.anim.onion {
                if self.xf.x.anim.onion_count < 1 {
                    self.xf.x.anim.onion_count = 2;
                }
                ui.add(egui::DragValue::new(&mut self.xf.x.anim.onion_count).range(1..=4).suffix(" frames"));
            }
            ui.separator();
            let tracks: Vec<String> = animation.and_then(|a| a["tracks"].as_array()).map(|list| list.iter().filter_map(|t| t["p"].as_str().map(String::from)).collect()).unwrap_or_default();
            let root: String = self.xf.x.anim.root_motion.clone();
            egui::ComboBox::from_id_salt("anim_root_motion").selected_text(if root.is_empty() { "Root motion: off".to_string() } else { format!("Root motion: {root}") }).width(150.0).show_ui(ui, |ui| {
                if ui.selectable_label(root.is_empty(), "Off").clicked() {
                    acts.push(Act::Call("anim_settings", json!([player, name, "root_motion", ""]), Rk::Quiet));
                    self.anim_reload(acts);
                }
                for track in &tracks {
                    if ui.selectable_label(root == *track, track).clicked() {
                        acts.push(Act::Call("anim_settings", json!([player, name, "root_motion", track]), Rk::Quiet));
                        self.anim_reload(acts);
                    }
                }
            });
            if ui.button("Libraries…").clicked() {
                self.xf.x.anim.libraries_open = true;
            }
        });
        ui.horizontal_wrapped(|ui| {
            let current: i64 = self.xf.x.anim.kind;
            let kind: (i64, &str, &str) = TRACK_KINDS.iter().find(|entry| entry.0 == current).copied().unwrap_or(TRACK_KINDS[0]);
            egui::ComboBox::from_id_salt("anim_track_kind").selected_text(kind.1).width(130.0).show_ui(ui, |ui| {
                for (value, label, _) in TRACK_KINDS {
                    ui.selectable_value(&mut self.xf.x.anim.kind, value, label);
                }
            });
            let mut nodes: Vec<String> = vec![];
            if let Some(scene) = &self.scene {
                walk_nodes(&scene.tree, &mut nodes);
            }
            if self.xf.x.anim.node.is_empty() {
                self.xf.x.anim.node = if self.anim_target.is_empty() { ".".into() } else { self.anim_target.clone() };
            }
            egui::ComboBox::from_id_salt("anim_track_node").selected_text(if self.xf.x.anim.node == "." { "scene root".to_string() } else { self.xf.x.anim.node.clone() }).width(130.0).show_ui(ui, |ui| {
                for path in &nodes {
                    ui.selectable_value(&mut self.xf.x.anim.node, path.clone(), if path == "." { "scene root" } else { path.as_str() });
                }
            });
            if !kind.2.is_empty() {
                ui.add(egui::TextEdit::singleline(&mut self.xf.x.anim.extra).hint_text(kind.2).desired_width(170.0));
            }
            if ui.button("Add track").clicked() {
                acts.push(Act::Call("anim_add_track", json!([player, name, self.xf.x.anim.kind, self.xf.x.anim.node, self.xf.x.anim.extra]), Rk::Toast));
                self.anim_reload(acts);
            }
        });
        let wanted: String = if self.xf.x.anim.onion && !self.anim_play { format!("{player}|{name}|{:.3}|{}", self.anim_time, self.xf.x.anim.onion_count) } else { String::new() };
        if wanted != self.xf.x.anim.onion_sent {
            self.xf.x.anim.onion_sent = wanted.clone();
            acts.push(Act::Call("onion", json!([player, name, !wanted.is_empty(), self.anim_time, step.max(0.05), self.xf.x.anim.onion_count]), Rk::Quiet));
        }
        self.selected_key_bar(ui, acts, animation, name);
        self.library_window(ui.ctx(), acts);
    }

    fn selected_key_bar(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>, animation: Option<&Value>, name: &str) {
        let Some((track_at, key_at)) = self.xf.x.dope.sel else { return };
        let Some(track) = animation.and_then(|a| a["tracks"].get(track_at)) else { return };
        let Some(text) = track["s"][key_at].as_str() else { return };
        let identity: String = format!("{name}|{track_at}|{key_at}|{text}");
        if self.xf.x.anim.key_for != identity {
            self.xf.x.anim.key_for = identity;
            self.xf.x.anim.key_text = text.to_string();
        }
        let player: String = self.sel.clone();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Picked key").color(theme::BONE3));
            let field = ui.add(egui::TextEdit::singleline(&mut self.xf.x.anim.key_text).desired_width((ui.available_width() - 90.0).clamp(120.0, 420.0)));
            if ui.button("Set value").clicked() || (field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                acts.push(Act::Call("anim_key_value", json!([player, name, track_at, key_at, self.xf.x.anim.key_text]), Rk::Toast));
                self.anim_reload(acts);
            }
        });
    }

    pub(super) fn track_label(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>, track: &Value, index: usize, size: egui::Vec2, player: &str, name: &str, shown: String) {
        let kind: i64 = track["t"].as_i64().unwrap_or(0);
        let on: bool = track["on"].as_bool() != Some(false);
        ui.allocate_ui_with_layout(size, egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_width(size.x);
            if ui.add_sized([20.0, 18.0], egui::Button::new(RichText::new("◆").size(10.0).color(theme::EMBER))).on_hover_text("Add a key at the playhead. For sounds, methods and animations, type the value in the box above the timeline first.").clicked() {
                let value: String = self.xf.x.anim.insert_text.clone();
                acts.push(Act::Call("anim_insert", json!([player, name, index, self.anim_time, value]), Rk::Toast));
                self.anim_reload(acts);
            }
            let label = ui.add_sized([(size.x - 28.0).max(40.0), size.y], egui::Label::new(RichText::new(shown).size(11.5).color(if on { theme::BONE2 } else { theme::BONE3 })).truncate().sense(Sense::click()));
            let type_name: &str = TRACK_KINDS.iter().find(|entry| entry.0 == kind).map(|entry| entry.1).unwrap_or("Track");
            label.on_hover_text(format!("{type_name}. Right-click for options.")).context_menu(|ui| {
                let mut send = |acts: &mut Vec<Act>, action: &str, value: Value| {
                    acts.push(Act::Call("anim_track", json!([player, name, index, action, value]), Rk::Quiet));
                };
                let mut changed: bool = false;
                if ui.button(if on { "Switch off" } else { "Switch on" }).clicked() {
                    send(acts, "enabled", json!(!on));
                    changed = true;
                }
                let interp: i64 = track["interp"].as_i64().unwrap_or(1);
                ui.menu_button("Blending between keys", |ui| {
                    for (value, label) in INTERPOLATIONS.iter().enumerate() {
                        if ui.radio(interp == value as i64, *label).clicked() {
                            send(acts, "interp", json!(value));
                            changed = true;
                        }
                    }
                });
                if kind == 0 {
                    let update: i64 = track["update"].as_i64().unwrap_or(0);
                    ui.menu_button("Update mode", |ui| {
                        for (value, label) in UPDATES.iter().enumerate() {
                            if ui.radio(update == value as i64, *label).clicked() {
                                send(acts, "update", json!(value));
                                changed = true;
                            }
                        }
                    });
                }
                for (label, action) in [("Move up", "up"), ("Move down", "down"), ("Remove track", "remove")] {
                    if ui.button(label).clicked() {
                        send(acts, action, Value::Null);
                        changed = true;
                    }
                }
                if changed {
                    self.xf.x.dope.sel = None;
                    self.anim_reload(acts);
                    ui.close();
                }
            });
        });
    }

    pub(super) fn bezier_handles(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>, track: &Value, index: usize, to_screen: &dyn Fn(f32, f32) -> Pos2, pixels: (f32, f32), player: &str, name: &str) {
        let Some((track_at, key_at)) = self.xf.x.dope.sel else { return };
        if track_at != index || track["t"].as_i64() != Some(6) {
            return;
        }
        let (Some(time), Some(value), Some(handles)) = (track["k"][key_at].as_f64(), track["kv"][key_at].as_f64(), track["h"][key_at].as_array()) else { return };
        let centre: Pos2 = to_screen(time as f32, value as f32);
        for (side, first) in [("in", 0usize), ("out", 2usize)] {
            let dt: f32 = handles.get(first).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let dv: f32 = handles.get(first + 1).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let at: Pos2 = to_screen(time as f32 + dt, value as f32 + dv);
            let hit = ui.interact(Rect::from_center_size(at, vec2(11.0, 11.0)), egui::Id::new(("bezier", index, key_at, side)), Sense::drag());
            ui.painter().line_segment([centre, at], Stroke::new(1.0, theme::BONE3));
            ui.painter().circle_filled(at, 3.5, if hit.hovered() || hit.dragged() { theme::EMBER_HI } else { theme::BONE });
            if hit.dragged() {
                let moved: egui::Vec2 = hit.drag_delta();
                let next_t: f32 = dt + moved.x / pixels.0.max(0.001);
                let next_v: f32 = dv - moved.y / pixels.1.max(0.001);
                acts.push(Act::Call("anim_handle", json!([player, name, index, key_at, side, next_t, next_v]), Rk::Quiet));
                self.anim_reload(acts);
            }
        }
    }

    fn library_window(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        if !self.xf.x.anim.libraries_open {
            return;
        }
        let player: String = self.sel.clone();
        let project: PathBuf = self.project().unwrap_or_default();
        let libraries: Vec<Value> = self.xf.x.anim.libraries.as_array().cloned().unwrap_or_default();
        let names: Vec<String> = libraries.iter().filter_map(|l| l["name"].as_str().map(String::from)).collect();
        let mut open: bool = true;
        let mut calls: Vec<Value> = vec![];
        egui::Window::new("Animation libraries").open(&mut open).default_width(520.0).show(ctx, |ui| { theme::dialog_look(ui);
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for library in &libraries {
                    let title: String = library["name"].as_str().unwrap_or("").to_string();
                    let file: &str = library["path"].as_str().unwrap_or("");
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(if title.is_empty() { "(unnamed library)".to_string() } else { title.clone() }).strong().color(theme::EMBER_HI));
                        if !file.is_empty() && !file.contains("::") {
                            ui.label(RichText::new(file).size(11.0).color(theme::BONE3));
                        }
                        if ui.small_button("Save to a file").on_hover_text("Writes res://<name>_library.res").clicked() {
                            let stem: &str = if title.is_empty() { "animation" } else { &title };
                            calls.push(json!([player, "save", title, "", format!("res://{stem}_library.tres")]));
                        }
                        if ui.small_button("Remove").clicked() {
                            calls.push(json!([player, "remove", title, "", ""]));
                        }
                    });
                    for item in library["anims"].as_array().into_iter().flatten().filter_map(|v| v.as_str()) {
                        ui.horizontal_wrapped(|ui| {
                            ui.add_space(16.0);
                            let renaming: bool = self.xf.x.anim.rename.as_ref().is_some_and(|r| r.0 == title && r.1 == item);
                            if renaming {
                                if let Some(state) = self.xf.x.anim.rename.as_mut() {
                                    let field = ui.add(egui::TextEdit::singleline(&mut state.2).desired_width(140.0));
                                    if field.lost_focus() {
                                        calls.push(json!([player, "rename", title, item, state.2]));
                                        self.xf.x.anim.rename = None;
                                    } else {
                                        field.request_focus();
                                    }
                                }
                            } else {
                                ui.label(item);
                                if ui.small_button("Rename").clicked() {
                                    self.xf.x.anim.rename = Some((title.clone(), item.to_string(), item.to_string()));
                                }
                            }
                            if ui.small_button("Duplicate").clicked() {
                                calls.push(json!([player, "duplicate", title, item, ""]));
                            }
                            if names.len() > 1 {
                                ui.menu_button("Move to", |ui| {
                                    for other in names.iter().filter(|n| **n != title) {
                                        if ui.button(if other.is_empty() { "(unnamed)" } else { other.as_str() }).clicked() {
                                            calls.push(json!([player, "move", title, item, other]));
                                            ui.close();
                                        }
                                    }
                                });
                            }
                            if ui.small_button("Delete").clicked() {
                                calls.push(json!([player, "delete", title, item, ""]));
                            }
                        });
                    }
                    ui.add_space(4.0);
                }
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.xf.x.anim.new_library).hint_text("library name").desired_width(130.0));
                if ui.button("Add empty library").clicked() {
                    calls.push(json!([player, "add", self.xf.x.anim.new_library.trim(), "", ""]));
                }
                ui.menu_button("Load a library file ▾", |ui| {
                    for file in super::scene_ops::project_files(&project, &["tres", "res"]) {
                        let text: bool = std::fs::read_to_string(project.join(file.trim_start_matches("res://"))).map(|t| t.lines().next().is_some_and(|l| l.contains("AnimationLibrary"))).unwrap_or(true);
                        if text && ui.button(&file).clicked() {
                            calls.push(json!([player, "load", self.xf.x.anim.new_library.trim(), "", file]));
                            ui.close();
                        }
                    }
                });
            });
        });
        self.xf.x.anim.libraries_open = open;
        if !calls.is_empty() {
            for call in calls {
                acts.push(Act::Call("anim_library", call, Rk::Toast));
            }
            self.anim_reload(acts);
        }
    }

    pub(super) fn tree_panel(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) -> bool {
        if self.sel_class() != "AnimationTree" {
            return false;
        }
        let tree: Value = self.xf.x.anim.tree.clone();
        let kind: &str = tree["kind"].as_str().unwrap_or("");
        if kind == "AnimationNodeStateMachine" {
            self.transition_bar(ui, acts);
            return false;
        }
        let selected: String = self.sel.clone();
        let mut calls: Vec<Value> = vec![];
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Tree root").color(theme::BONE3));
            for (class, label) in [("AnimationNodeStateMachine", "State machine"), ("AnimationNodeBlendSpace1D", "Blend line (1D)"), ("AnimationNodeBlendSpace2D", "Blend area (2D)"), ("AnimationNodeBlendTree", "Blend tree")] {
                if ui.selectable_label(kind == class, label).clicked() && kind != class {
                    calls.push(json!([selected, "root", class]));
                }
            }
        });
        match kind {
            "AnimationNodeBlendSpace1D" => self.blend_space(ui, &tree, false, &mut calls),
            "AnimationNodeBlendSpace2D" => self.blend_space(ui, &tree, true, &mut calls),
            "AnimationNodeBlendTree" => self.blend_tree(ui, &tree, &mut calls),
            _ => {
                ui.label(RichText::new("Pick what the tree should be made of.").color(theme::BONE3));
            }
        }
        if !calls.is_empty() {
            for call in calls {
                acts.push(Act::Call("tree_edit", call, Rk::Mut));
            }
            acts.push(Act::Call("tree_info", json!([selected]), Rk::TreeInfo));
        }
        true
    }

    fn blend_space(&mut self, ui: &mut egui::Ui, tree: &Value, flat: bool, calls: &mut Vec<Value>) {
        let selected: String = self.sel.clone();
        let number = |v: &Value, i: usize| v[i].as_f64().unwrap_or(0.0) as f32;
        let low: (f32, f32) = (number(&tree["min"], 0), number(&tree["min"], 1));
        let high: (f32, f32) = (number(&tree["max"], 0), number(&tree["max"], 1));
        let blend: (f32, f32) = (number(&tree["blend"], 0), number(&tree["blend"], 1));
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("blend_anim").selected_text(if self.xf.x.anim.point_anim.is_empty() { "animation for new points" } else { self.xf.x.anim.point_anim.as_str() }).show_ui(ui, |ui| {
                for name in tree["anims"].as_array().into_iter().flatten().filter_map(|v| v.as_str()) {
                    ui.selectable_value(&mut self.xf.x.anim.point_anim, name.to_string(), name);
                }
            });
            let mut at: [f32; 2] = [blend.0, blend.1];
            ui.label("Blend position");
            let mut moved: bool = ui.add(egui::DragValue::new(&mut at[0]).speed(0.01)).changed();
            if flat {
                moved |= ui.add(egui::DragValue::new(&mut at[1]).speed(0.01)).changed();
            }
            if moved {
                calls.push(json!([selected, "blend", at[0], at[1]]));
            }
            ui.label(RichText::new("Double-click adds a point. Drag moves it. Right-click removes. Alt+drag sets the blend position.").size(11.0).color(theme::BONE3));
        });
        let height: f32 = if flat { ui.available_height().clamp(120.0, 320.0) } else { 70.0 };
        let width: f32 = if flat { (height * 1.6).min(ui.available_width()) } else { ui.available_width() };
        let (board, response) = ui.allocate_exact_size(vec2(width, height), Sense::click_and_drag());
        ui.painter().rect_filled(board, 4.0, theme::INK0);
        let inner: Rect = board.shrink(16.0);
        let span: (f32, f32) = ((high.0 - low.0).max(0.001), (high.1 - low.1).max(0.001));
        let place = |p: (f32, f32)| pos2(inner.left() + (p.0 - low.0) / span.0 * inner.width(), if flat { inner.bottom() - (p.1 - low.1) / span.1 * inner.height() } else { inner.center().y });
        let value_at = |p: Pos2| -> (f32, f32) { (low.0 + ((p.x - inner.left()) / inner.width()).clamp(0.0, 1.0) * span.0, if flat { low.1 + ((inner.bottom() - p.y) / inner.height()).clamp(0.0, 1.0) * span.1 } else { 0.0 }) };
        ui.painter().rect_stroke(inner, 2.0, Stroke::new(1.0, theme::LINE), StrokeKind::Inside);
        let mut near: Option<usize> = None;
        for (index, point) in tree["points"].as_array().into_iter().flatten().enumerate() {
            let at: Pos2 = place((point["x"].as_f64().unwrap_or(0.0) as f32, point["y"].as_f64().unwrap_or(0.0) as f32));
            let hit = ui.interact(Rect::from_center_size(at, vec2(14.0, 14.0)), egui::Id::new(("blend_point", index)), Sense::click_and_drag()).on_hover_text(point["anim"].as_str().unwrap_or(""));
            if hit.hovered() {
                near = Some(index);
            }
            ui.painter().circle_filled(at, 5.5, if hit.hovered() { theme::EMBER_HI } else { theme::EMBER });
            theme::text_fit(ui.painter(), at + vec2(0.0, -12.0), Align2::CENTER_CENTER, point["anim"].as_str().unwrap_or(""), FontId::proportional(10.5), theme::BONE2, 90.0, true);
            if hit.drag_stopped() {
                if let Some(pointer) = hit.interact_pointer_pos() {
                    let next: (f32, f32) = value_at(pointer);
                    calls.push(json!([selected, "point_move", index, next.0, next.1]));
                }
            }
            if hit.secondary_clicked() {
                calls.push(json!([selected, "point_remove", index]));
            }
        }
        let marker: Pos2 = place(blend);
        ui.painter().circle_stroke(marker, 7.0, Stroke::new(2.0, Color32::from_rgb(120, 220, 255)));
        if let Some(pointer) = response.interact_pointer_pos() {
            let next: (f32, f32) = value_at(pointer);
            if response.double_clicked() && near.is_none() && !self.xf.x.anim.point_anim.is_empty() {
                calls.push(json!([selected, "point_add", self.xf.x.anim.point_anim, next.0, next.1]));
            }
            if response.dragged() && ui.input(|i| i.modifiers.alt) {
                calls.push(json!([selected, "blend", next.0, next.1]));
            }
        }
    }

    fn blend_tree(&mut self, ui: &mut egui::Ui, tree: &Value, calls: &mut Vec<Value>) {
        let selected: String = self.sel.clone();
        ui.horizontal_wrapped(|ui| {
            ui.menu_button("+ Node", |ui| {
                for class in ["AnimationNodeAnimation", "AnimationNodeBlend2", "AnimationNodeBlend3", "AnimationNodeAdd2", "AnimationNodeAdd3", "AnimationNodeOneShot", "AnimationNodeTimeScale", "AnimationNodeTimeSeek", "AnimationNodeTransition", "AnimationNodeSub2", "AnimationNodeStateMachine", "AnimationNodeBlendSpace1D", "AnimationNodeBlendSpace2D"] {
                    if ui.button(class.trim_start_matches("AnimationNode")).clicked() {
                        calls.push(json!([selected, "node_add", class, 40.0, 40.0]));
                        ui.close();
                    }
                }
            });
            ui.label(RichText::new("Drag from the dot on a node's right edge to an input. Right-click an input to cut it, or a title to delete the node.").size(11.0).color(theme::BONE3));
        });
        let (board, response) = ui.allocate_exact_size(vec2(ui.available_width(), ui.available_height().max(150.0)), Sense::click_and_drag());
        let painter: egui::Painter = ui.painter().with_clip_rect(board);
        painter.rect_filled(board, 4.0, theme::INK0);
        let nodes: Vec<Value> = tree["nodes"].as_array().cloned().unwrap_or_default();
        const WIDE: f32 = 150.0;
        let height_of = |node: &Value| 24.0 + 17.0 * (node["inputs"].as_array().map_or(0, |a| a.len()) + node["amounts"].as_array().map_or(0, |a| a.len()) + usize::from(node["anim"].is_string())) as f32 + 6.0;
        let drag: Option<(String, egui::Vec2)> = self.xf.x.anim.graph_drag.clone();
        let origin = |node: &Value| -> Pos2 {
            let name: &str = node["name"].as_str().unwrap_or("");
            let base: egui::Vec2 = match &drag {
                Some((moving, at)) if moving == name => *at,
                _ => vec2(node["x"].as_f64().unwrap_or(0.0) as f32, node["y"].as_f64().unwrap_or(0.0) as f32),
            };
            board.min + vec2(20.0, 10.0) + base
        };
        let find = |name: &str| nodes.iter().find(|node| node["name"].as_str() == Some(name));
        for link in tree["links"].as_array().into_iter().flatten() {
            let (Some(into), Some(from)) = (link["input_node"].as_str().and_then(find), link["output_node"].as_str().and_then(find)) else { continue };
            let index: f32 = link["input_index"].as_f64().unwrap_or(0.0) as f32;
            let a: Pos2 = origin(from) + vec2(WIDE, 12.0);
            let b: Pos2 = origin(into) + vec2(0.0, 24.0 + index * 17.0 + 8.0);
            painter.line_segment([a, b], Stroke::new(2.0, theme::EMBER_DIM));
        }
        let pointer: Option<Pos2> = ui.input(|i| i.pointer.latest_pos());
        let mut dropped: Option<(String, usize)> = None;
        for node in &nodes {
            let name: String = node["name"].as_str().unwrap_or("").to_string();
            let at: Pos2 = origin(node);
            let rect: Rect = Rect::from_min_size(at, vec2(WIDE, height_of(node)));
            painter.rect_filled(rect, 5.0, theme::INK2);
            painter.rect_stroke(rect, 5.0, Stroke::new(1.0, theme::LINE), StrokeKind::Inside);
            let head: Rect = Rect::from_min_size(at, vec2(WIDE - 14.0, 22.0));
            let title = ui.interact(head.intersect(board), egui::Id::new(("tree_node", &name)), Sense::click_and_drag());
            theme::text_fit(&painter, at + vec2(8.0, 12.0), Align2::LEFT_CENTER, &name, FontId::proportional(12.0), theme::BONE, WIDE - 24.0, true);
            if title.drag_started() {
                self.xf.x.anim.graph_drag = Some((name.clone(), at - board.min - vec2(20.0, 10.0)));
            }
            if title.dragged() {
                if let Some((moving, offset)) = self.xf.x.anim.graph_drag.as_mut() {
                    if *moving == name {
                        *offset += title.drag_delta();
                    }
                }
            }
            if title.drag_stopped() {
                if let Some((moving, offset)) = self.xf.x.anim.graph_drag.take() {
                    calls.push(json!([selected, "node_move", moving, offset.x, offset.y]));
                }
            }
            if name != "output" {
                title.context_menu(|ui| {
                    if ui.button("Delete this node").clicked() {
                        calls.push(json!([selected, "node_remove", name]));
                        ui.close();
                    }
                });
                let out: Pos2 = at + vec2(WIDE, 12.0);
                let spot = ui.interact(Rect::from_center_size(out, vec2(14.0, 14.0)), egui::Id::new(("tree_out", &name)), Sense::drag());
                painter.circle_filled(out, 4.5, theme::EMBER_HI);
                if spot.drag_started() {
                    self.xf.x.anim.wire_from = Some(name.clone());
                }
            }
            let mut y: f32 = at.y + 24.0;
            for (index, input) in node["inputs"].as_array().into_iter().flatten().enumerate() {
                let dot: Pos2 = pos2(at.x, y + 8.0);
                painter.circle_filled(dot, 4.0, theme::BONE2);
                theme::text_fit(&painter, pos2(at.x + 9.0, y + 8.0), Align2::LEFT_CENTER, input.as_str().unwrap_or("in"), FontId::proportional(11.0), theme::BONE2, WIDE - 18.0, false);
                let spot = ui.interact(Rect::from_center_size(dot, vec2(14.0, 14.0)), egui::Id::new(("tree_in", &name, index)), Sense::click());
                if spot.secondary_clicked() {
                    calls.push(json!([selected, "disconnect", name, index]));
                }
                if pointer.is_some_and(|p| p.distance(dot) < 10.0) {
                    dropped = Some((name.clone(), index));
                }
                y += 17.0;
            }
            if let Some(current) = node["anim"].as_str() {
                let area: Rect = Rect::from_min_size(pos2(at.x + 6.0, y), vec2(WIDE - 12.0, 16.0));
                let mut child: egui::Ui = ui.new_child(egui::UiBuilder::new().max_rect(area));
                child.menu_button(RichText::new(if current.is_empty() { "pick animation ▾".to_string() } else { format!("{current} ▾") }).size(11.0), |ui| {
                    for clip in tree["anims"].as_array().into_iter().flatten().filter_map(|v| v.as_str()) {
                        if ui.button(clip).clicked() {
                            calls.push(json!([selected, "node_anim", name, clip]));
                            ui.close();
                        }
                    }
                });
                y += 17.0;
            }
            for amount in node["amounts"].as_array().into_iter().flatten() {
                let key: &str = amount["key"].as_str().unwrap_or("");
                let mut value: f64 = amount["value"].as_f64().unwrap_or(0.0);
                let area: Rect = Rect::from_min_size(pos2(at.x + 6.0, y), vec2(WIDE - 12.0, 16.0));
                let mut child: egui::Ui = ui.new_child(egui::UiBuilder::new().max_rect(area));
                if child.add(egui::DragValue::new(&mut value).speed(0.01).prefix(format!("{} ", key.rsplit('/').next().unwrap_or("")))).changed() {
                    calls.push(json!([selected, "amount", key, value]));
                }
                y += 17.0;
            }
        }
        if let Some(from) = self.xf.x.anim.wire_from.clone() {
            if let (Some(node), Some(to)) = (find(&from), pointer) {
                painter.line_segment([origin(node) + vec2(WIDE, 12.0), to], Stroke::new(1.5, theme::EMBER_HI));
            }
            if ui.input(|i| i.pointer.any_released()) {
                if let Some((into, index)) = dropped {
                    if into != from {
                        calls.push(json!([selected, "connect", into, index, from]));
                    }
                }
                self.xf.x.anim.wire_from = None;
            }
        }
        let _ = response;
    }

    fn transition_bar(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let Some((from, to)) = self.xf.x.anim.link.clone() else { return };
        let info: Value = self.xf.x.anim.link_info.clone();
        let selected: String = self.sel.clone();
        let mut change: Option<(&str, Value)> = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("Link {from} → {to}")).color(theme::EMBER_HI));
            let mut fade: f64 = info["xfade_time"].as_f64().unwrap_or(0.0);
            ui.label("Cross-fade");
            if ui.add(egui::DragValue::new(&mut fade).range(0.0..=60.0).speed(0.01).suffix(" s")).changed() {
                change = Some(("xfade_time", json!(fade)));
            }
            for (key, options) in [("switch_mode", &["Immediate", "Sync", "At the end"][..]), ("advance_mode", &["Off", "When asked", "Automatic"][..])] {
                let now: usize = info[key].as_u64().unwrap_or(0) as usize;
                egui::ComboBox::from_id_salt(("link", key)).selected_text(options.get(now).copied().unwrap_or("?")).show_ui(ui, |ui| {
                    for (index, label) in options.iter().enumerate() {
                        if ui.selectable_label(now == index, *label).clicked() {
                            change = Some((key, json!(index)));
                        }
                    }
                });
            }
            for (key, hint) in [("advance_condition", "condition name"), ("advance_expression", "expression")] {
                let current: String = info[key].as_str().unwrap_or("").to_string();
                let id: egui::Id = egui::Id::new(("link_text", key));
                let mut text: String = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| current.clone());
                let field = ui.add(egui::TextEdit::singleline(&mut text).hint_text(hint).desired_width(130.0));
                if !field.has_focus() && !field.lost_focus() {
                    text = current.clone();
                }
                if field.lost_focus() && text != current {
                    change = Some((key, json!(text)));
                }
                ui.data_mut(|d| d.insert_temp(id, text));
            }
            if ui.button("Unlink").clicked() {
                acts.push(Act::Call("sm_disconnect", json!([selected, from, to]), Rk::Quiet));
                acts.push(Act::PickLink(None));
            }
        });
        if let Some((key, value)) = change {
            acts.push(Act::Call("sm_transition", json!([selected, from, to, key, value]), Rk::LinkInfo));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_snap_to_the_step() {
        assert!((snapped(0.234, 0.1, true) - 0.2).abs() < 1e-5);
        assert_eq!(snapped(0.234, 0.1, false), 0.234);
    }
}
