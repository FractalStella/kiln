//! The Audio tab: the game's audio buses as the rows of the shared mixer (`ui::mixer`). What is changed is kept in the
//! project at once, in its bus layout file.
use super::*;
use crate::ui::{dialog, menu, mixer};
use eframe::egui::RichText;

const EFFECTS: [&str; 10] =
    ["Reverb", "Delay", "Chorus", "Compressor", "Limiter", "Distortion", "LowPassFilter", "HighPassFilter", "Amplify", "PitchShift"];
/// The width of an effect's settings.
const SETTINGS_W: f32 = 300.0;

#[derive(Default)]
pub struct Mixer {
    /// Something was changed that is not in the project's file yet: it goes there once the pointer is let go.
    pub unsaved: bool,
    new_bus: String,
    /// The bus being renamed, and its new name.
    renaming: Option<(usize, String)>,
}

/// An effect's class as words: "LowPassFilter" is "Low pass filter".
fn effect_name(class: &str) -> String {
    let shorthand = |word: &str| word.chars().filter(|c| c.is_uppercase()).count() > 1;
    let words = super::kinds::class_words(class.trim_start_matches("AudioEffect"));
    let as_text = |(at, word): (usize, String)| if at == 0 || shorthand(&word) { word } else { word.to_lowercase() };
    words.into_iter().enumerate().map(as_text).collect::<Vec<_>>().join(" ")
}

impl Engine {
    /// The engine's list of buses came. While one is being changed the panel's own values are newer.
    pub(super) fn buses_came(&mut self, buses: Value) {
        if !self.xf.x.mixer.unsaved {
            self.xf.ainfo = buses;
        }
    }

    fn bus_change(&mut self, args: Value, acts: &mut Vec<Act>) {
        acts.push(Act::Call("bus_set", args, Rk::Toast));
        self.xf.x.mixer.unsaved = true;
    }

    pub(super) fn audio_panel(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let buses: Vec<Value> = self.xf.ainfo["buses"].as_array().cloned().unwrap_or_default();
        let names: Vec<String> = buses.iter().map(|bus| bus["n"].as_str().unwrap_or("").to_string()).collect();
        egui::ScrollArea::vertical().id_salt("eng_audio").auto_shrink([false, false]).show(ui, |ui| {
            for (index, bus) in buses.iter().enumerate() {
                self.bus_row(ui, index, bus, &names, acts);
            }
            ui.horizontal(|ui| {
                let field = theme::kit::TextEdit::singleline(&mut self.xf.x.mixer.new_bus).hint_text("Music, Voice, Effects…");
                ui.add(field.desired_width(160.0));
                if theme::btn(ui, "Add bus").clicked() && !self.xf.x.mixer.new_bus.trim().is_empty() {
                    let name = std::mem::take(&mut self.xf.x.mixer.new_bus);
                    acts.push(Act::Call("bus_add", json!([name.trim()]), Rk::Toast));
                    self.xf.x.mixer.unsaved = true;
                }
            });
        });
        self.ask_bus_name(ui.ctx(), acts);
        if self.xf.x.mixer.unsaved && !ui.input(|i| i.pointer.any_down()) {
            self.xf.x.mixer.unsaved = false;
            acts.push(Act::Call("bus_save", Value::Null, Rk::Toast));
        }
    }

    fn bus_row(&mut self, ui: &mut egui::Ui, index: usize, bus: &Value, names: &[String], acts: &mut Vec<Act>) {
        let mut volume = bus["db"].as_f64().unwrap_or(0.0) as f32;
        let mut mute = bus["mute"].as_bool().unwrap_or(false);
        let mut solo = bus["solo"].as_bool().unwrap_or(false);
        let mut into = bus["send"].as_str().unwrap_or("").to_string();
        // A bus plays into one before it; the first is the game's output.
        let strip = mixer::Strip {
            name: &names[index],
            volume: &mut volume,
            mute: &mut mute,
            solo: &mut solo,
            into: (index > 0).then_some((&mut into, &names[..index])),
        };
        let (name, change) = mixer::row(ui, strip, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (slot, effect) in bus["fx"].as_array().into_iter().flatten().enumerate() {
                    self.effect_button(ui, index, slot, effect, acts);
                }
                menu::icon(ui, "plus", "Add an effect", |ui| {
                    for effect in EFFECTS {
                        if menu::item(ui, "", &effect_name(effect)).clicked() {
                            self.bus_change(json!([index, "fx_add", format!("AudioEffect{effect}")]), acts);
                            ui.close();
                        }
                    }
                });
            });
        });
        if let Some(change) = change {
            let (key, value) = match change {
                mixer::Change::Volume => ("db", json!(volume)),
                mixer::Change::Mute => ("mute", json!(mute)),
                mixer::Change::Solo => ("solo", json!(solo)),
                mixer::Change::Into => ("send", json!(into)),
            };
            // Shown at once: the engine's own list comes a moment later.
            self.xf.ainfo["buses"][index][key] = value.clone();
            self.bus_change(json!([index, key, value]), acts);
        }
        if index == 0 {
            name.on_hover_text("Everything the game plays goes through this bus");
            return;
        }
        let name = theme::kit::name(ui, name.interact(egui::Sense::click()), &format!("{} bus", names[index]));
        let name = name.on_hover_text("Right-click to rename or delete");
        menu::right_click(&name, |ui| {
            if menu::item(ui, "rename", "Rename…").clicked() {
                self.xf.x.mixer.renaming = Some((index, names[index].clone()));
            }
            if menu::item(ui, "delete", "Delete").clicked() {
                self.bus_change(json!([index, "remove", 0]), acts);
            }
        });
    }

    fn ask_bus_name(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        let Some((index, mut name)) = self.xf.x.mixer.renaming.take() else { return };
        let answer = dialog::ask_text(ctx, "Rename bus", &mut name, "Music, Voice, Effects…", "Rename");
        if answer.waiting() {
            self.xf.x.mixer.renaming = Some((index, name));
        } else if answer == dialog::Answer::Main {
            self.bus_change(json!([index, "name", name.trim()]), acts);
        }
    }

    /// An effect of a bus, with its settings in its menu.
    fn effect_button(&mut self, ui: &mut egui::Ui, bus: usize, slot: usize, effect: &Value, acts: &mut Vec<Act>) {
        let enabled = effect["on"].as_bool().unwrap_or(true);
        let name = effect_name(effect["c"].as_str().unwrap_or(""));
        let title = if enabled { format!("{name}  ▾") } else { format!("{name} (off)  ▾") };
        theme::kit::MenuButton::new(title).stays_open().ui(ui, |ui| {
            ui.set_min_width(SETTINGS_W);
            let mut on = enabled;
            if menu::check(ui, &mut on, "On").changed() {
                self.xf.ainfo["buses"][bus]["fx"][slot]["on"] = json!(on);
                self.bus_change(json!([bus, "fx_on", slot, on]), acts);
            }
            for (at, setting) in effect["p"].as_array().into_iter().flatten().enumerate() {
                let key = setting["n"].as_str().unwrap_or("");
                if let Some(value) = effect_setting(ui, (bus, slot, at), key, setting) {
                    self.xf.ainfo["buses"][bus]["fx"][slot]["p"][at]["v"] = value.clone();
                    self.bus_change(json!([bus, "fx_set", slot, key, value]), acts);
                }
            }
            if menu::item(ui, "delete", "Remove effect").clicked() {
                self.bus_change(json!([bus, "fx_remove", slot]), acts);
                ui.close();
            }
        });
    }
}

/// One setting of an effect; returns its new value when it was changed.
fn effect_setting(ui: &mut egui::Ui, salt: (usize, usize, usize), key: &str, setting: &Value) -> Option<Value> {
    /// Godot's `TYPE_BOOL`.
    const BOOL: i64 = 1;
    let label = key.replace(['_', '/'], " ");
    theme::kit::prop_row(ui, &label, "", |ui| {
        if setting["t"].as_i64() == Some(BOOL) {
            let mut flag = setting["v"].as_bool().unwrap_or(false);
            return theme::kit::checkbox(ui, &mut flag, "").changed().then(|| json!(flag));
        }
        if let Some(names) = setting["names"].as_array() {
            let now = setting["v"].as_f64().unwrap_or(0.0) as usize;
            let text = |i: usize| names.get(i).and_then(|n| n.as_str()).map_or("?", |n| n.split(':').next().unwrap_or(n));
            let list = theme::kit::ComboBox::from_id_salt(("fx_enum", salt)).selected_text(RichText::new(text(now)));
            let picked =
                list.show_ui(ui, |ui| {
                    (0..names.len()).fold(None, |picked, i| {
                        if theme::kit::selectable_label(ui, i == now, text(i)).clicked() { Some(i) } else { picked }
                    })
                });
            return picked.inner.flatten().map(|i| json!(i));
        }
        let mut number = setting["v"].as_f64().unwrap_or(0.0);
        let resp = match (setting["min"].as_f64(), setting["max"].as_f64()) {
            (Some(low), Some(high)) => ui.add(theme::kit::Slider::new(&mut number, low..=high)),
            _ => ui.add(theme::kit::DragValue::new(&mut number).speed(0.01)),
        };
        resp.changed().then(|| json!(number))
    })
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/audio_panel/tests.rs"]
mod tests;
