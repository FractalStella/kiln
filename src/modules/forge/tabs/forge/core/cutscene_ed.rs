use super::data_editors::{Fl, T, edit_fields};
use crate::theme::{self, size};
use crate::ui::timeline::{self, Act, Key, On, Row, Setup, Shape, Timeline};
use eframe::egui::{self, Color32, Rect, RichText, vec2};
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
    use theme::Track;
    match kind {
        "animation" => Track::Animation,
        "line" => Track::Line,
        "audio" => Track::Sound,
        "event" => Track::Event,
        "call" => Track::Call,
        "camera" => Track::Camera,
        _ => Track::Value,
    }
    .colour()
}

fn track_name(track: &Value) -> String {
    let text = |key: &str| track[key].as_str().unwrap_or("?");
    match text("type") {
        "property" => format!("{} · {}", text("node"), text("prop")),
        kind @ ("animation" | "call" | "pose") => format!("{kind} · {}", text("node")),
        other => other.to_string(),
    }
}

/// The time of each key of a track, and how long it shows when it is a line.
fn key_times(track: &Value) -> impl Iterator<Item = (f32, Option<f32>)> + '_ {
    let line = track["type"] == "line";
    track["keys"].as_array().into_iter().flatten().map(move |key| {
        let hold = line.then(|| key["hold"].as_f64().unwrap_or(LINE_HOLD) as f32);
        (key["t"].as_f64().unwrap_or(0.0) as f32, hold)
    })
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

/// Keys and the playhead stop on twentieths of a second.
const FPS: f32 = 20.0;
/// How many rows the timeline has room for at least, and shows before it scrolls.
const ROWS: std::ops::RangeInclusive<usize> = 3..=12;
/// How long a line shows when it does not say.
const LINE_HOLD: f64 = 2.0;
const MARK_R: f32 = 4.0;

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
    timeline: Timeline,
    playing: Option<std::time::Instant>,
}

impl Default for CutsceneEditor {
    fn default() -> Self {
        CutsceneEditor {
            project: PathBuf::new(),
            files: vec![],
            current: String::new(),
            data: Value::Null,
            dirty: false,
            playhead: 0.0,
            selected: None,
            track_sel: None,
            new_name: String::new(),
            new_type: 0,
            timeline: Timeline::new("cutscene_timeline"),
            playing: None,
        }
    }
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
        match crate::project::save_game_json(&Self::dir(project).join(format!("{}.json", self.current)), &text) {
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
                if crate::theme::kit::selectable_label(ui, &self.current == name, name).clicked() && &self.current != name {
                    if self.dirty {
                        self.save(project);
                    }
                    self.open(project, name);
                }
            }
            ui.add(crate::theme::kit::TextEdit::singleline(&mut self.new_name).hint_text("New cutscene id").desired_width(140.0));
            let wanted = self.new_name.trim().to_string();
            if crate::theme::btn_if(ui, !wanted.is_empty() && !self.files.contains(&wanted), "+ Cutscene").clicked() {
                self.open(project, &wanted);
                self.save(project);
                self.refresh_files(project);
                self.new_name.clear();
            }
            if crate::theme::btn_if(ui, self.dirty, "Save").on_disabled_hover_text("Nothing changed").clicked() {
                self.save(project);
            }
        });
        if self.current.is_empty() {
            crate::theme::note(
                ui,
                crate::theme::Tone::Teal,
                "Pick a cutscene or make one. They are saved in kiln/cutscenes and played with the cutscene command.",
            );
            return;
        }
        let before = self.data.clone();
        theme::row(ui, |ui| {
            ui.label("Length (s)");
            let mut length = self.length();
            if ui.add(crate::theme::kit::DragValue::new(&mut length).range(0.5..=600.0).speed(0.1)).changed() {
                self.data["length"] = json!(length);
            }
            let mut skip = self.data["skippable"].as_bool().unwrap_or(true);
            if crate::forge_ui::toggle(ui, &mut skip, "Players can skip it", "") {
                self.data["skippable"] = json!(skip);
            }
            self.play_bar(ui);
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
            crate::theme::kit::ComboBox::from_id_salt("cut_new_type").selected_text(TYPES[self.new_type]).show_ui(ui, |ui| {
                for (i, t) in TYPES.iter().enumerate() {
                    crate::theme::kit::selectable_value(ui, &mut self.new_type, i, *t);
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

    fn play_bar(&mut self, ui: &mut egui::Ui) {
        let mut times: Vec<f32> = self.tracks().iter().flat_map(|track| key_times(track)).map(|(t, _)| t).collect();
        times.sort_by(f32::total_cmp);
        let mut time = self.playhead as f32;
        let length = self.length() as f32;
        let playing = self.playing.is_some();
        let moved = timeline::play_buttons(ui, &mut time, playing, (length, FPS), Some(&times), &timeline::Hints::default());
        if moved.time {
            self.playhead = time.min(length) as f64;
            self.playing = None;
        }
        if moved.play {
            self.playing = (!playing).then(std::time::Instant::now);
            if !playing && time >= length {
                self.playhead = 0.0;
            }
        }
        theme::fact(ui, "time", format!("{:.2} s", self.playhead));
    }

    fn tracks(&self) -> &[Value] {
        self.data["tracks"].as_array().map_or(&[], |tracks| tracks.as_slice())
    }

    fn timeline(&mut self, ui: &mut egui::Ui) {
        let (mut rows, mut keys) = (vec![], vec![]);
        for (row, track) in self.tracks().iter().enumerate() {
            rows.push(Row { name: track_name(track), selected: self.track_sel == Some(row), mark: true, ..Default::default() });
            keys.extend(key_times(track).enumerate().map(|(index, (time, _))| Key {
                row,
                time,
                id: (row, index),
                shape: Shape::Diamond,
                on: if self.selected == Some((row, index)) { On::All } else { On::No },
                note: String::new(),
            }));
        }
        let setup = Setup { length: self.length() as f32, fps: FPS, time: self.playhead as f32, pinned: 0, foot: 0.0, locked: None };
        let height = timeline::RULER_H + (rows.len().clamp(*ROWS.start(), *ROWS.end()) + 1) as f32 * size::ROW;
        let shown = ui.allocate_ui(vec2(ui.available_width(), height), |ui| self.timeline.show(ui, &setup, &rows, &keys));
        let out = shown.inner;
        for (row, at) in &out.marks {
            let track = &self.tracks()[*row];
            let ink = colour(track["type"].as_str().unwrap_or(""));
            ui.painter().circle_filled(*at, MARK_R, ink);
            // How long each line shows, along the foot of the row: clear of the keys.
            let foot = at.y + size::ROW / 2.0;
            for (time, hold) in key_times(track).filter_map(|(time, hold)| Some((time, hold?))) {
                let bar = Rect::from_x_y_ranges(out.axis.x(time)..=out.axis.x(time + hold), foot - theme::SPACE_XS..=foot);
                ui.painter_at(out.lanes).rect_filled(bar, 0.0, theme::a(ink, 90));
            }
        }
        for act in out.acts {
            self.did(act);
        }
    }

    fn select(&mut self, key: Option<(usize, usize)>) {
        self.selected = key;
        self.track_sel = key.map(|key| key.0).or(self.track_sel);
    }

    /// Carries out what was done on the timeline. One key is selected at a time: its fields are under it.
    fn did(&mut self, act: Act<(usize, usize)>) {
        let length = self.length();
        match act {
            Act::Time(time) => {
                self.playhead = time as f64;
                self.playing = None;
            }
            Act::Click { key, .. } | Act::Grab { key, .. } | Act::Menu(key) => self.select(Some(key)),
            Act::Box { keys, .. } => self.select(keys.first().copied()),
            Act::Empty { .. } => self.selected = None,
            Act::Row { row, .. } => {
                self.track_sel = Some(row);
                self.selected = self.selected.filter(|key| key.0 == row);
            }
            Act::Move(by) => {
                let Some(key) = self.selected.and_then(|(track, key)| self.data["tracks"][track]["keys"].get_mut(key)) else { return };
                let was = key["t"].as_f64().unwrap_or(0.0);
                let now = (((was + by as f64) * FPS as f64).round() / FPS as f64).clamp(0.0, length);
                key["t"] = json!(now);
                self.timeline.moved((now - was) as f32);
            }
            Act::Drop => {
                // A key that passed others gets their place in the list.
                let Some((track, key)) = self.selected else { return };
                let Some(track_data) = self.data["tracks"].get_mut(track) else { return };
                let moved = track_data["keys"][key].clone();
                sort_keys(track_data);
                let place = track_data["keys"].as_array().and_then(|keys| keys.iter().position(|key| *key == moved));
                self.selected = place.map(|place| (track, place));
            }
            Act::Length(to) => {
                self.data["length"] = json!((to as f64 * FPS as f64).round() / FPS as f64);
                self.playhead = self.playhead.min(self.length());
            }
            Act::LengthDone | Act::Fold(_) | Act::Locked => {}
        }
    }

    fn preview(&self, ui: &mut egui::Ui) {
        crate::theme::kit::Fold::new(format!("At {:.2} s", self.playhead)).default_open(true).show(ui, |ui| {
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
                ui.label(RichText::new(line).italics().color(theme::TEXT));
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
            let poses = crate::gfx::gfx3d::humanoid::poses::saved();
            ui.add_enabled_ui(!poses.is_empty(), |ui| {
                crate::theme::kit::menu_button(ui, "Use a saved pose…", |ui| {
                    for (name, pose) in &poses {
                        if crate::ui::menu::item(ui, "", &name).clicked() {
                            key["name"] = json!(name);
                            key["bones"] = pose_bones(pose);
                            ui.close();
                        }
                    }
                })
                .response
                .on_disabled_hover_text("This project has no saved poses. Kiln can't make new ones for now");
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
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/cutscene_ed/tests.rs"]
mod tests;
