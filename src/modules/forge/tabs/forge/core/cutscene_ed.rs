use super::data_editors::{Fl, T, edit_fields};
use crate::theme;
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, pos2, vec2};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const EASES: &[&str] = &["", "linear", "in", "out", "in_out", "step"];
const BUSES: &[&str] = &["", "Music", "SFX", "Voice", "Master"];
pub(super) const TYPES: &[&str] = &["property", "animation", "line", "audio", "event", "call", "camera", "pose"];

const fn fl(key: &'static str, label: &'static str, ty: T) -> Fl {
    Fl { key, label, ty }
}

fn track_fields(kind: &str) -> &'static [Fl] {
    const NODE: &[Fl] = &[fl("node", "Node", T::Text)];
    const PROPERTY: &[Fl] = &[fl("node", "Node", T::Text), fl("prop", "Property", T::Text), fl("ease", "Easing", T::Pick(EASES))];
    const POSE: &[Fl] = &[fl("node", "Skeleton3D", T::Text), fl("ease", "Easing", T::Pick(EASES))];
    match kind {
        "property" => PROPERTY,
        "animation" | "call" => NODE,
        "pose" => POSE,
        _ => &[],
    }
}

fn key_fields(kind: &str) -> &'static [Fl] {
    const PROPERTY: &[Fl] = &[fl("t", "Time (s)", T::Real), fl("value", "Value", T::Json), fl("ease", "Easing to here", T::Pick(EASES))];
    const ANIMATION: &[Fl] = &[fl("t", "Time (s)", T::Real), fl("name", "Animation", T::Text), fl("blend", "Blend (s)", T::Real)];
    const LINE: &[Fl] = &[
        fl("t", "Time (s)", T::Real),
        fl("who", "Who", T::Text),
        fl("text", "Text", T::Multi),
        fl("voice", "Voice", T::Path),
        fl("hold", "Shown for (s)", T::Real),
    ];
    const AUDIO: &[Fl] =
        &[fl("t", "Time (s)", T::Real), fl("path", "Sound", T::Path), fl("bus", "Bus", T::Pick(BUSES)), fl("loop", "Loop", T::Bool)];
    const EVENT: &[Fl] = &[fl("t", "Time (s)", T::Real), fl("commands", "Commands", T::Cmds)];
    const CALL: &[Fl] = &[fl("t", "Time (s)", T::Real), fl("method", "Method", T::Text), fl("args", "Arguments (JSON list)", T::Json)];
    const CAMERA: &[Fl] = &[
        fl("t", "Time (s)", T::Real),
        fl("cut", "Cut to camera", T::Text),
        fl("shake", "Shake strength", T::Real),
        fl("time", "Shake length (s)", T::Real),
    ];
    const POSE: &[Fl] = &[fl("t", "Time (s)", T::Real), fl("name", "Pose", T::Text), fl("ease", "Easing to here", T::Pick(EASES))];
    match kind {
        "property" => PROPERTY,
        "animation" => ANIMATION,
        "line" => LINE,
        "audio" => AUDIO,
        "event" => EVENT,
        "call" => CALL,
        "camera" => CAMERA,
        _ => POSE,
    }
}

fn colour(kind: &str) -> Color32 {
    match kind {
        "property" => Color32::from_rgb(110, 180, 255),
        "animation" => Color32::from_rgb(120, 200, 160),
        "line" => Color32::from_rgb(255, 196, 90),
        "audio" => Color32::from_rgb(196, 140, 255),
        "event" => Color32::from_rgb(255, 122, 46),
        "call" => Color32::from_rgb(230, 110, 140),
        "camera" => Color32::from_rgb(200, 200, 200),
        _ => Color32::from_rgb(150, 220, 230),
    }
}

pub(super) fn ease(f: f64, kind: &str) -> f64 {
    match kind {
        "in" => f * f,
        "out" => 1.0 - (1.0 - f) * (1.0 - f),
        "in_out" => f * f * (3.0 - 2.0 * f),
        "step" => 0.0,
        _ => f,
    }
}

fn lerp(a: &Value, b: &Value, f: f64) -> Value {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => json!(x.as_f64().unwrap_or(0.0) * (1.0 - f) + y.as_f64().unwrap_or(0.0) * f),
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => Value::Array(x.iter().zip(y).map(|(p, q)| lerp(p, q, f)).collect()),
        _ => {
            if f < 1.0 {
                a.clone()
            } else {
                b.clone()
            }
        }
    }
}

pub(super) fn value_at(track: &Value, at: f64) -> Option<Value> {
    let keys = track["keys"].as_array()?;
    let first = keys.first()?;
    if at <= first["t"].as_f64().unwrap_or(0.0) {
        return Some(first["value"].clone());
    }
    for pair in keys.windows(2) {
        let (t0, t1) = (pair[0]["t"].as_f64().unwrap_or(0.0), pair[1]["t"].as_f64().unwrap_or(0.0));
        if at <= t1 {
            let f = if t1 <= t0 { 0.0 } else { (at - t0) / (t1 - t0) };
            let kind = pair[1]["ease"].as_str().or_else(|| track["ease"].as_str()).unwrap_or("linear");
            return Some(lerp(&pair[0]["value"], &pair[1]["value"], ease(f, kind)));
        }
    }
    keys.last().map(|k| k["value"].clone())
}

pub(super) fn line_at(data: &Value, at: f64) -> Option<String> {
    for track in data["tracks"].as_array().into_iter().flatten().filter(|t| t["type"] == "line") {
        for key in track["keys"].as_array().into_iter().flatten() {
            let t = key["t"].as_f64().unwrap_or(0.0);
            if at >= t && at < t + key["hold"].as_f64().unwrap_or(2.0) {
                let who = key["who"].as_str().unwrap_or("");
                let text = key["text"].as_str().unwrap_or("");
                return Some(if who.is_empty() { text.to_string() } else { format!("{who}: {text}") });
            }
        }
    }
    None
}

pub(super) fn sort_keys(track: &mut Value) {
    if let Some(keys) = track["keys"].as_array_mut() {
        keys.sort_by(|a, b| a["t"].as_f64().unwrap_or(0.0).total_cmp(&b["t"].as_f64().unwrap_or(0.0)));
    }
}

pub(super) fn pose_bones(pose: &[[f32; 3]]) -> Value {
    let mut bones = serde_json::Map::new();
    for (name, rotation) in crate::gfx::gfx3d::humanoid::BONES.iter().zip(pose) {
        bones.insert(name.to_string(), json!([rotation[0], rotation[1], rotation[2]]));
    }
    Value::Object(bones)
}

#[derive(Default)]
pub(super) struct CutsceneEditor {
    project: PathBuf,
    files: Vec<String>,
    current: String,
    data: Value,
    dirty: bool,
    playhead: f64,
    selected: Option<(usize, usize)>,
    track_sel: Option<usize>,
    new_name: String,
    new_type: usize,
    drag: Option<(usize, usize)>,
    playing: Option<std::time::Instant>,
}

impl CutsceneEditor {
    fn dir(project: &Path) -> PathBuf {
        project.join("kiln/cutscenes")
    }

    fn refresh_files(&mut self, project: &Path) {
        let mut names: Vec<String> = std::fs::read_dir(Self::dir(project))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                (p.extension().is_some_and(|x| x == "json")).then(|| p.file_stem().map(|s| s.to_string_lossy().into_owned())).flatten()
            })
            .collect();
        names.sort();
        self.files = names;
    }

    fn open(&mut self, project: &Path, name: &str) {
        self.current = name.to_string();
        self.data = std::fs::read_to_string(Self::dir(project).join(format!("{name}.json")))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_else(|| json!({"length": 10.0, "skippable": true, "tracks": []}));
        self.dirty = false;
        self.selected = None;
        self.track_sel = None;
        self.playhead = 0.0;
    }

    fn save(&mut self, project: &Path) {
        if self.current.is_empty() {
            return;
        }
        let text = serde_json::to_string_pretty(&self.data).unwrap_or_default() + "\n";
        match crate::util::files::save_file(Self::dir(project).join(format!("{}.json", self.current)), text.as_bytes()) {
            Ok(()) => self.dirty = false,
            Err(why) => crate::modules::notify(crate::modules::Level::Error, format!("Could not save the cutscene: {why}")),
        }
    }

    fn length(&self) -> f64 {
        self.data["length"].as_f64().unwrap_or(10.0).max(0.1)
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, project: &Path, files: &[String]) {
        if self.project != project {
            *self = CutsceneEditor { project: project.to_path_buf(), ..Default::default() };
            self.refresh_files(project);
        }
        theme::row(ui, |ui| {
            let names = self.files.clone();
            for name in &names {
                if ui.selectable_label(&self.current == name, name).clicked() && &self.current != name {
                    if self.dirty {
                        self.save(project);
                    }
                    self.open(project, name);
                }
            }
            ui.add(egui::TextEdit::singleline(&mut self.new_name).hint_text("new cutscene id").desired_width(140.0));
            let wanted = self.new_name.trim().to_string();
            if ui.add_enabled(!wanted.is_empty() && !self.files.contains(&wanted), egui::Button::new("+ Cutscene")).clicked() {
                self.open(project, &wanted);
                self.save(project);
                self.refresh_files(project);
                self.new_name.clear();
            }
            if ui.add_enabled(self.dirty, egui::Button::new("Save")).on_disabled_hover_text("Nothing changed").clicked() {
                self.save(project);
            }
        });
        if self.current.is_empty() {
            crate::forge_ui::callout(
                ui,
                crate::forge_ui::Tone::Teal,
                "Pick a cutscene or make one. They are saved in kiln/cutscenes and played with the cutscene command.",
            );
            return;
        }
        let before = self.data.clone();
        theme::row(ui, |ui| {
            ui.label("Length (s)");
            let mut length = self.length();
            if ui.add(egui::DragValue::new(&mut length).range(0.5..=600.0).speed(0.1)).changed() {
                self.data["length"] = json!(length);
            }
            let mut skip = self.data["skippable"].as_bool().unwrap_or(true);
            if crate::forge_ui::toggle(ui, &mut skip, "Players can skip it", "") {
                self.data["skippable"] = json!(skip);
            }
            let label = if self.playing.is_some() { "Pause" } else { "Play" };
            if crate::theme::btn_any(ui, label).clicked() {
                self.playing = if self.playing.is_some() { None } else { Some(std::time::Instant::now()) };
            }
            if crate::theme::btn(ui, "To start").clicked() {
                self.playhead = 0.0;
            }
            ui.label(RichText::new(format!("{:.2} s", self.playhead)).monospace());
        });
        if let Some(at) = self.playing {
            let now = std::time::Instant::now();
            self.playhead += now.duration_since(at).as_secs_f64();
            self.playing = Some(now);
            if self.playhead >= self.length() {
                self.playhead = self.length();
                self.playing = None;
            }
            ui.ctx().request_repaint();
        }
        self.timeline(ui);
        theme::row(ui, |ui| {
            egui::ComboBox::from_id_salt("cut_new_type").selected_text(TYPES[self.new_type]).show_ui(ui, |ui| {
                for (i, t) in TYPES.iter().enumerate() {
                    ui.selectable_value(&mut self.new_type, i, *t);
                }
            });
            if crate::theme::btn(ui, "+ Track").clicked() {
                if !self.data["tracks"].is_array() {
                    self.data["tracks"] = json!([]);
                }
                if let Some(tracks) = self.data["tracks"].as_array_mut() {
                    tracks.push(json!({"type": TYPES[self.new_type], "keys": []}));
                    self.track_sel = Some(tracks.len() - 1);
                }
            }
            if let Some(ti) = self.track_sel {
                if crate::theme::btn(ui, "+ Key at the playhead").clicked() {
                    let at = (self.playhead * 100.0).round() / 100.0;
                    if let Some(track) = self.data["tracks"].get_mut(ti) {
                        let mut key = json!({"t": at});
                        if track["type"] == "property" {
                            if let Some(v) = value_at(track, at) {
                                key["value"] = v;
                            }
                        }
                        if !track["keys"].is_array() {
                            track["keys"] = json!([]);
                        }
                        track["keys"].as_array_mut().map(|k| k.push(key));
                        sort_keys(track);
                        let index = track["keys"].as_array().and_then(|k| k.iter().position(|x| x["t"].as_f64() == Some(at))).unwrap_or(0);
                        self.selected = Some((ti, index));
                    }
                }
                if crate::theme::btn_any(ui, RichText::new("Delete track").color(theme::DANGER)).clicked() {
                    self.data["tracks"].as_array_mut().map(|t| t.remove(ti));
                    self.track_sel = None;
                    self.selected = None;
                }
            }
        });
        self.preview(ui);
        self.forms(ui, files);
        if self.data != before {
            self.dirty = true;
        }
    }

    fn timeline(&mut self, ui: &mut egui::Ui) {
        let tracks: Vec<Value> = self.data["tracks"].as_array().cloned().unwrap_or_default();
        let row = 26.0;
        let head = 22.0;
        let label_w = 150.0;
        let width = ui.available_width().max(300.0);
        let (rect, response) = ui.allocate_exact_size(vec2(width, head + row * tracks.len().max(1) as f32 + 6.0), Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 6.0, theme::INK2);
        let lane = Rect::from_min_max(pos2(rect.left() + label_w, rect.top()), rect.right_bottom());
        let length = self.length();
        let x_of = |t: f64| lane.left() + 8.0 + ((t / length) as f32).clamp(0.0, 1.0) * (lane.width() - 16.0);
        let t_of = |x: f32| (((x - lane.left() - 8.0) / (lane.width() - 16.0)).clamp(0.0, 1.0) as f64) * length;
        let step = if length > 60.0 {
            10.0
        } else if length > 20.0 {
            5.0
        } else {
            1.0
        };
        let mut s = 0.0;
        while s <= length + 1e-6 {
            let x = x_of(s);
            painter.line_segment([pos2(x, rect.top() + 2.0), pos2(x, rect.top() + 8.0)], Stroke::new(1.0, theme::BONE3));
            painter.text(
                pos2(x + 2.0, rect.top() + 12.0),
                egui::Align2::LEFT_CENTER,
                format!("{s:.0}"),
                egui::FontId::proportional(crate::theme::text::SMALL),
                theme::BONE3,
            );
            s += step;
        }
        let pointer: Option<Pos2> = response.interact_pointer_pos();
        let mut hit_key: Option<(usize, usize)> = None;
        for (ti, track) in tracks.iter().enumerate() {
            let y = rect.top() + head + row * ti as f32;
            let kind = track["type"].as_str().unwrap_or("");
            let lit = self.track_sel == Some(ti);
            let label_rect = Rect::from_min_size(pos2(rect.left(), y), vec2(label_w, row));
            if lit {
                painter.rect_filled(Rect::from_min_max(pos2(rect.left(), y), pos2(rect.right(), y + row)), 0.0, theme::INK3);
            }
            let name = match kind {
                "property" => format!("{} · {}", track["node"].as_str().unwrap_or("?"), track["prop"].as_str().unwrap_or("?")),
                "animation" | "call" | "pose" => format!("{kind} · {}", track["node"].as_str().unwrap_or("?")),
                other => other.to_string(),
            };
            painter.text(
                label_rect.left_center() + vec2(8.0, 0.0),
                egui::Align2::LEFT_CENTER,
                name,
                egui::FontId::proportional(crate::theme::text::SMALL),
                colour(kind),
            );
            painter
                .line_segment([pos2(lane.left(), y + row), pos2(lane.right(), y + row)], Stroke::new(0.5, Color32::from_white_alpha(20)));
            for (ki, key) in track["keys"].as_array().into_iter().flatten().enumerate() {
                let t = key["t"].as_f64().unwrap_or(0.0);
                let centre = pos2(x_of(t), y + row / 2.0);
                if kind == "line" {
                    let end = x_of(t + key["hold"].as_f64().unwrap_or(2.0));
                    painter.rect_filled(
                        Rect::from_min_max(centre - vec2(0.0, 4.0), pos2(end, centre.y + 4.0)),
                        2.0,
                        colour(kind).gamma_multiply(0.35),
                    );
                }
                let chosen = self.selected == Some((ti, ki));
                let r = if chosen { 6.5 } else { 5.0 };
                painter.add(egui::Shape::convex_polygon(
                    vec![centre + vec2(0.0, -r), centre + vec2(r, 0.0), centre + vec2(0.0, r), centre + vec2(-r, 0.0)],
                    colour(kind),
                    Stroke::new(if chosen { 2.0 } else { 0.0 }, Color32::WHITE),
                ));
                if pointer.is_some_and(|p| p.distance(centre) < 8.0) {
                    hit_key = Some((ti, ki));
                }
            }
            if response.clicked() && pointer.is_some_and(|p| label_rect.contains(p)) {
                self.track_sel = Some(ti);
            }
        }
        let ph = x_of(self.playhead);
        painter.line_segment([pos2(ph, rect.top()), pos2(ph, rect.bottom())], Stroke::new(1.6, theme::EMBER));
        if response.drag_started() {
            self.drag = hit_key;
            if let Some(k) = hit_key {
                self.selected = Some(k);
                self.track_sel = Some(k.0);
            }
        }
        if response.clicked() {
            if let Some(k) = hit_key {
                self.selected = Some(k);
                self.track_sel = Some(k.0);
            } else if let Some(p) = pointer.filter(|p| p.x > lane.left()) {
                self.playhead = t_of(p.x);
            }
        }
        if response.dragged() {
            if let Some(p) = pointer {
                match self.drag {
                    Some((ti, ki)) => {
                        let t = (t_of(p.x) * 20.0).round() / 20.0;
                        if let Some(key) = self.data["tracks"][ti]["keys"].get_mut(ki) {
                            key["t"] = json!(t);
                        }
                    }
                    None if p.x > lane.left() => self.playhead = t_of(p.x),
                    None => {}
                }
            }
        }
        if response.drag_stopped() {
            if let Some((ti, ki)) = self.drag.take() {
                let t = self.data["tracks"][ti]["keys"][ki]["t"].as_f64();
                if let Some(track) = self.data["tracks"].get_mut(ti) {
                    sort_keys(track);
                    let index = track["keys"].as_array().and_then(|k| k.iter().position(|x| x["t"].as_f64() == t)).unwrap_or(ki);
                    self.selected = Some((ti, index));
                }
            }
        }
    }

    fn preview(&self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new(format!("At {:.2} s", self.playhead)).default_open(true).show(ui, |ui| {
            for track in self.data["tracks"].as_array().into_iter().flatten().filter(|t| t["type"] == "property") {
                if let Some(v) = value_at(track, self.playhead) {
                    ui.label(
                        RichText::new(format!(
                            "{}.{} = {}",
                            track["node"].as_str().unwrap_or("?"),
                            track["prop"].as_str().unwrap_or("?"),
                            round_value(&v)
                        ))
                        .monospace()
                        .size(crate::theme::text::SMALL),
                    );
                }
            }
            if let Some(line) = line_at(&self.data, self.playhead) {
                ui.label(RichText::new(line).italics().color(theme::BONE));
            }
        });
    }

    fn forms(&mut self, ui: &mut egui::Ui, files: &[String]) {
        if let Some(ti) = self.track_sel {
            let Some(track) = self.data["tracks"].get_mut(ti) else { return };
            let kind = track["type"].as_str().unwrap_or("").to_string();
            let fields = track_fields(&kind);
            if !fields.is_empty() {
                ui.push_id(("cut_track", ti), |ui| edit_fields(ui, track, fields, files));
            }
        }
        let Some((ti, ki)) = self.selected else { return };
        let kind = self.data["tracks"][ti]["type"].as_str().unwrap_or("").to_string();
        let Some(key) = self.data["tracks"][ti]["keys"].get_mut(ki) else { return };
        ui.separator();
        ui.label(RichText::new(format!("{kind} key")).color(colour(&kind)));
        ui.push_id(("cut_key", ti, ki), |ui| edit_fields(ui, key, key_fields(&kind), files));
        if kind == "pose" {
            let (poses, _) = crate::gfx::gfx3d::humanoid::clips::load_all();
            ui.menu_button("Use a saved pose…", |ui| {
                if poses.is_empty() {
                    ui.label("No saved poses yet: save some in Pose.");
                }
                for (name, pose) in &poses {
                    if crate::theme::btn_any(ui, name).clicked() {
                        key["name"] = json!(name);
                        key["bones"] = pose_bones(pose);
                        ui.close();
                    }
                }
            });
        }
        if crate::theme::btn_any(ui, RichText::new("Delete key").color(theme::DANGER)).clicked() {
            self.data["tracks"][ti]["keys"].as_array_mut().map(|k| k.remove(ki));
            self.selected = None;
        }
    }
}

fn round_value(v: &Value) -> String {
    match v {
        Value::Number(n) => format!("{:.2}", n.as_f64().unwrap_or(0.0)),
        Value::Array(a) => format!("[{}]", a.iter().map(round_value).collect::<Vec<_>>().join(", ")),
        other => other.to_string(),
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/cutscene_ed/tests.rs"]
mod tests;
