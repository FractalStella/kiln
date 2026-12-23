use crate::theme;
use eframe::egui::{self, RichText};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct SceneDefs {
    project: PathBuf,
    path: String,
    loaded: String,
    document: Value,
    new_bank: String,
    new_overlay: String,
    dirty: bool,
}

pub(super) fn lines_of(text: &str) -> Vec<Value> {
    text.lines().map(str::trim).filter(|l| !l.is_empty()).map(|l| json!(l)).collect()
}

pub(super) fn text_of(lines: &Value) -> String {
    lines.as_array().map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("\n")).unwrap_or_default()
}

pub(super) fn blank_scene() -> Value {
    json!({"player": "AnimationPlayer", "stages": [{"name": "Start", "animation": "", "speed": [1.0, 1.0], "loop": true}]})
}

fn words(ui: &mut egui::Ui, label: &str, holder: &mut Value, key: &str, hint: &str) {
    theme::row(ui, |ui| {
        ui.label(label);
        let mut text = holder[key].as_str().unwrap_or("").to_string();
        if ui.add(crate::theme::kit::TextEdit::singleline(&mut text).hint_text(hint).desired_width(240.0)).changed() {
            holder[key] = json!(text);
        }
    });
}

fn array<'a>(holder: &'a mut Value, key: &str) -> &'a mut Vec<Value> {
    if !holder[key].is_array() {
        holder[key] = json!([]);
    }
    holder[key].as_array_mut().expect("just made an array")
}

fn stage_ui(ui: &mut egui::Ui, stage: &mut Value, banks: &[String]) {
    words(ui, "Name", stage, "name", "");
    words(ui, "Animation", stage, "animation", "name in the AnimationPlayer");
    theme::row(ui, |ui| {
        ui.label("Speed from calm to intense");
        let mut low = stage["speed"][0].as_f64().unwrap_or(1.0);
        let mut high = stage["speed"][1].as_f64().unwrap_or(1.0);
        let a = ui.add(crate::theme::kit::DragValue::new(&mut low).range(0.05..=8.0).speed(0.02));
        let b = ui.add(crate::theme::kit::DragValue::new(&mut high).range(0.05..=8.0).speed(0.02));
        if a.changed() || b.changed() {
            stage["speed"] = json!([low, high]);
        }
        let mut again = stage["loop"].as_bool().unwrap_or(true);
        if crate::forge_ui::toggle(ui, &mut again, "Loop", "") {
            stage["loop"] = json!(again);
        }
    });
    theme::row(ui, |ui| {
        ui.label("Voice bank");
        let current = stage["voice"].as_str().unwrap_or("").to_string();
        if crate::theme::kit::selectable_label(ui, current.is_empty(), "none").clicked() {
            stage["voice"] = json!("");
        }
        for bank in banks {
            if crate::theme::kit::selectable_label(ui, &current == bank, bank).clicked() {
                stage["voice"] = json!(bank);
            }
        }
    });
    ui.label(RichText::new("Sounds on a timeline").color(theme::TEXT_SECONDARY).size(crate::theme::text::BODY));
    let sounds = array(stage, "sfx");
    let mut gone = None;
    for (i, sound) in sounds.iter_mut().enumerate() {
        theme::row(ui, |ui| {
            let mut at = sound["t"].as_f64().unwrap_or(0.0);
            if ui.add(crate::theme::kit::DragValue::new(&mut at).range(0.0..=600.0).speed(0.05).suffix(" s")).changed() {
                sound["t"] = json!(at);
            }
            let mut path = sound["path"].as_str().unwrap_or("").to_string();
            if ui.add(crate::theme::kit::TextEdit::singleline(&mut path).hint_text("res://sound.ogg").desired_width(240.0)).changed() {
                sound["path"] = json!(path);
            }
            if crate::theme::icon_btn(ui, "delete", "Remove this sound").clicked() {
                gone = Some(i);
            }
        });
    }
    if let Some(i) = gone {
        sounds.remove(i);
    }
    if theme::sbtn(ui, "+ Sound").clicked() {
        sounds.push(json!({"t": 0.0, "path": ""}));
    }
}

impl SceneDefs {
    pub fn ui(&mut self, ui: &mut egui::Ui, project: &Path) {
        if self.project != project {
            *self = SceneDefs { project: project.to_path_buf(), ..Default::default() };
        }
        theme::row(ui, |ui| {
            ui.label("Scene file");
            ui.add(crate::theme::kit::TextEdit::singleline(&mut self.path).hint_text("res://scenes/touch.json").desired_width(320.0));
        });
        let file = self.project.join(self.path.trim().trim_start_matches("res://"));
        if !self.path.trim().ends_with(".json") {
            ui.label(RichText::new("Type the path of a .json scene file, or a new one").color(theme::TEXT_MUTED));
            return;
        }
        if self.loaded != self.path && !self.dirty {
            self.document = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
            self.loaded = self.path.clone();
        }
        if !self.document.is_object() {
            if file.is_file() {
                ui.label(RichText::new("That file is not a scene file").color(theme::DANGER));
            } else if crate::theme::btn(ui, "Make this scene file").clicked() {
                self.document = blank_scene();
                self.dirty = true;
            }
            return;
        }
        let before = self.document.clone();
        words(ui, "AnimationPlayer node", &mut self.document, "player", "AnimationPlayer");
        words(ui, "Node that breathes when idle", &mut self.document, "idle_breath", "");
        let banks: Vec<String> = self.document["voice_banks"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
        let stages = array(&mut self.document, "stages");
        let count = stages.len();
        let mut gone = None;
        for (i, stage) in stages.iter_mut().enumerate() {
            let title = format!("Stage {i}: {}", stage["name"].as_str().unwrap_or(""));
            crate::theme::kit::Fold::new(title).id_salt(("stage", i)).default_open(i == 0).show(ui, |ui| {
                stage_ui(ui, stage, &banks);
                if count > 1 && theme::sbtn(ui, "Remove stage").clicked() {
                    gone = Some(i);
                }
            });
        }
        if let Some(i) = gone {
            stages.remove(i);
        }
        if crate::theme::btn(ui, "+ Stage").clicked() {
            stages.push(json!({"name": format!("Stage {}", count + 1), "animation": "", "speed": [1.0, 1.0], "loop": true}));
        }
        theme::section(ui, "Voice banks");
        for bank in &banks {
            crate::theme::kit::Fold::new(format!("Bank {bank}")).id_salt(("bank", bank)).show(ui, |ui| {
                let tiers = array(&mut self.document["voice_banks"], bank);
                for (i, tier) in tiers.iter_mut().enumerate() {
                    ui.label(
                        RichText::new(format!("Level {i}: one file per line")).size(crate::theme::text::BODY).color(theme::TEXT_MUTED),
                    );
                    let mut text = text_of(tier);
                    if ui.add(crate::theme::kit::TextEdit::multiline(&mut text).desired_rows(2).desired_width(360.0)).changed() {
                        *tier = Value::Array(lines_of(&text));
                    }
                }
                if theme::sbtn(ui, "+ Level").clicked() {
                    tiers.push(json!([]));
                }
            });
        }
        theme::row(ui, |ui| {
            ui.add(crate::theme::kit::TextEdit::singleline(&mut self.new_bank).hint_text("New bank name").desired_width(160.0));
            let name = self.new_bank.trim().to_string();
            let free = !name.is_empty() && !banks.contains(&name);
            if crate::theme::btn_if(ui, free, "+ Bank").on_disabled_hover_text("Type a name that is not used yet").clicked() {
                if !self.document["voice_banks"].is_object() {
                    self.document["voice_banks"] = json!({});
                }
                self.document["voice_banks"][&name] = json!([[]]);
                self.new_bank.clear();
            }
        });
        theme::section(ui, "Overlays");
        if let Some(overlays) = self.document["overlays"].as_object_mut() {
            let mut gone = None;
            for (name, node) in overlays.iter_mut() {
                theme::row(ui, |ui| {
                    ui.label(name);
                    let mut text = node.as_str().unwrap_or("").to_string();
                    if ui.add(crate::theme::kit::TextEdit::singleline(&mut text).hint_text("Node path").desired_width(240.0)).changed() {
                        *node = json!(text);
                    }
                    if crate::theme::icon_btn(ui, "delete", "Remove this overlay").clicked() {
                        gone = Some(name.clone());
                    }
                });
            }
            if let Some(name) = gone {
                overlays.remove(&name);
            }
        }
        theme::row(ui, |ui| {
            ui.add(crate::theme::kit::TextEdit::singleline(&mut self.new_overlay).hint_text("New overlay name").desired_width(160.0));
            let name = self.new_overlay.trim().to_string();
            if crate::theme::btn_if(ui, !name.is_empty(), "+ Overlay").on_disabled_hover_text("Type a name first").clicked() {
                if !self.document["overlays"].is_object() {
                    self.document["overlays"] = json!({});
                }
                self.document["overlays"][&name] = json!("");
                self.new_overlay.clear();
            }
        });
        theme::section(ui, "Click zones");
        let zones = array(&mut self.document, "zones");
        let mut gone = None;
        for (i, zone) in zones.iter_mut().enumerate() {
            ui.push_id(("zone", i), |ui| {
                words(ui, "Area2D node", zone, "area", "Zones/Head");
                words(ui, "What it does", zone, "action", "intensity+0.15, next, stage:1, voice");
                if theme::sbtn(ui, "Remove zone").clicked() {
                    gone = Some(i);
                }
            });
        }
        if let Some(i) = gone {
            zones.remove(i);
        }
        if theme::sbtn(ui, "+ Zone").clicked() {
            zones.push(json!({"area": "", "action": "next"}));
        }
        if self.document != before {
            self.dirty = true;
        }
        if crate::theme::btn_if(ui, self.dirty, "Save scene file").on_disabled_hover_text("Nothing changed").clicked() {
            let text = serde_json::to_string_pretty(&self.document).unwrap_or_default();
            if let Some(folder) = file.parent() {
                let _ = std::fs::create_dir_all(folder);
            }
            match crate::util::files::save_file(&file, text.as_bytes()) {
                Ok(()) => self.dirty = false,
                Err(why) => crate::modules::notify(crate::modules::Level::Error, format!("Could not save the scene: {why}")),
            }
        }
    }

    #[cfg(test)]
    pub fn open_for_test(&mut self, project: &Path, path: &str) {
        self.project = project.to_path_buf();
        self.path = path.to_string();
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/scene_def/tests.rs"]
mod tests;
