use super::refs::{ini_get, ini_set};
use super::*;
use crate::ui::dialog::Dialog;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NavStyle {
    Unity,
    Godot,
    Blender,
}

impl NavStyle {
    pub fn name(self) -> &'static str {
        match self {
            NavStyle::Unity => "unity",
            NavStyle::Godot => "godot",
            NavStyle::Blender => "blender",
        }
    }

    pub fn from_name(name: &str) -> NavStyle {
        match name {
            "godot" => NavStyle::Godot,
            "blender" => NavStyle::Blender,
            _ => NavStyle::Unity,
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            NavStyle::Unity => "Right mouse looks and flies, Alt+left orbits, middle pans",
            NavStyle::Godot => "Middle mouse orbits, Shift+middle pans, right mouse looks and flies",
            NavStyle::Blender => "Middle mouse orbits, Shift+middle pans, Ctrl+middle zooms, right mouse looks and flies",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    pub style: NavStyle,
    pub fly_speed: f32,
    pub inertia: bool,
    pub grid: bool,
    pub max_on_play: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { style: NavStyle::Unity, fly_speed: 1.0, inertia: true, grid: true, max_on_play: false }
    }
}

impl Settings {
    pub fn to_json(&self) -> Value {
        json!({"style": self.style.name(), "fly": self.fly_speed, "inertia": self.inertia, "grid": self.grid, "fill_on_play": self.max_on_play})
    }

    pub fn from_json(value: &Value) -> Settings {
        Settings {
            style: NavStyle::from_name(value["style"].as_str().unwrap_or("unity")),
            fly_speed: value["fly"].as_f64().unwrap_or(1.0).clamp(0.05, 40.0) as f32,
            inertia: value["inertia"].as_bool().unwrap_or(true),
            grid: value["grid"].as_bool().unwrap_or(true),
            // Not the old "max_on_play": that was on for everyone and did nothing, so it is nobody's choice.
            max_on_play: value["fill_on_play"].as_bool().unwrap_or(false),
        }
    }
}

// Test runs get no data folder: they would move the user's own old keys away.
fn file() -> Option<PathBuf> {
    crate::shell::data_dir(cfg!(test)).map(|dir| dir.join("stage_settings.json"))
}

pub fn load() -> Settings {
    let read = file().and_then(|path| std::fs::read_to_string(path).ok());
    let Some(value) = read.and_then(|text| serde_json::from_str::<Value>(&text).ok()) else { return Settings::default() };
    let settings = Settings::from_json(&value);
    if let Some(keys) = value["keys"].as_object() {
        super::keymap::adopt(keys);
        // Saved without them, so they move only once.
        save(&settings);
    }
    settings
}

pub fn save(settings: &Settings) {
    if let Some(path) = file() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = crate::util::files::save_file(path, settings.to_json().to_string());
    }
}

pub const FEATURES: [(&str, &str, &str, &str, &str); 3] = [
    (
        "rendering",
        "textures/streaming/enabled",
        "Stream textures",
        "Loads only the sharpness each picture needs, saving video memory in big worlds",
        "false",
    ),
    (
        "rendering",
        "lights_and_shadows/contact_shadow/enabled",
        "Contact shadows",
        "Small crisp shadows where things touch, on directional lights",
        "false",
    ),
    (
        "rendering",
        "lights_and_shadows/multi_bounce_occlusion/enabled",
        "Softer ambient shadows",
        "Multi-bounce ambient occlusion: less dark corners",
        "false",
    ),
];

impl Engine {
    fn feature_value(&self, section: &str, key: &str, default: &str) -> bool {
        let text: String = self
            .project()
            .and_then(|project| std::fs::read_to_string(project.join(crate::project::godot::GAME_FILE)).ok())
            .unwrap_or_default();
        ini_get(&text, section, key).unwrap_or_else(|| default.to_string()) == "true"
    }

    fn set_feature(&mut self, section: &str, key: &str, on: bool) {
        let Some(project) = self.project() else { return };
        let path: PathBuf = project.join(crate::project::godot::GAME_FILE);
        let text: String = std::fs::read_to_string(&path).unwrap_or_default();
        let updated: String = ini_set(&text, section, key, if on { "true" } else { "false" });
        if updated != text {
            let _ = crate::util::files::save_file(&path, updated);
            notify(Level::Info, "Saved. Restart the engine to use it.");
        }
    }

    pub(super) fn apply_settings_to_stage(&mut self) {
        let settings: Settings = self.xf.x.settings.clone();
        self.xf.nav.fly_speed = settings.fly_speed;
        self.xf.nav.inertia = settings.inertia;
        self.xf.nav.grid = settings.grid;
    }

    pub(super) fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.xf.x.settings_open {
            return;
        }
        let before: Settings = self.xf.x.settings.clone();
        let mut restart: bool = false;
        let mut feature_change: Vec<(String, bool)> = Vec::new();
        let answer = Dialog::new("Scene view settings")
            .id("forge_stage")
            .width(480.0)
            // Fixed, so the tabs stay under the pointer: as tall as the Navigation page.
            .height(theme::size::CARD_H - 2.0 * theme::ROW_H)
            .cancel("Close")
            .show(ctx, |ui, _| {
                theme::segmented(
                    ui,
                    &mut self.xf.x.settings_tab,
                    &[
                        (0u8, "Navigation", "How the camera moves in the scene view"),
                        (1, "Engine features", "Switch engine features on or off"),
                        (2, "Import defaults", "What new pictures and models start with"),
                    ],
                );
                ui.add_space(6.0);
                match self.xf.x.settings_tab {
                    0 => {
                        use crate::forge_ui as f;
                        use crate::theme::kit::Tile;
                        let styles: [NavStyle; 3] = [NavStyle::Unity, NavStyle::Godot, NavStyle::Blender];
                        let items: Vec<Tile> = styles
                            .iter()
                            .map(|st| Tile {
                                title: match st {
                                    NavStyle::Unity => "Unity",
                                    NavStyle::Godot => "Godot",
                                    NavStyle::Blender => "Blender",
                                },
                                about: match st {
                                    NavStyle::Unity => "right mouse flies",
                                    NavStyle::Godot => "middle mouse orbits",
                                    NavStyle::Blender => "middle orbit, ctrl zoom",
                                },
                                icon: match st {
                                    NavStyle::Unity => "camview",
                                    NavStyle::Godot => "camera",
                                    NavStyle::Blender => "rotate",
                                },
                                ink: match st {
                                    NavStyle::Unity => theme::INFO,
                                    NavStyle::Godot => theme::SUCCESS,
                                    NavStyle::Blender => theme::DECORATION,
                                },
                                tip: st.blurb(),
                            })
                            .collect();
                        let current: Option<usize> = styles.iter().position(|st| *st == self.xf.x.settings.style);
                        if let Some(i) = crate::theme::kit::tiles(ui, 200.0, &items, current) {
                            self.xf.x.settings.style = styles[i];
                        }
                        ui.add_space(4.0);
                        crate::theme::note(ui, crate::theme::Tone::Teal, self.xf.x.settings.style.blurb());
                        // Fly speed and smooth fly live in the 3D Camera menu only (user, 2026-12-21).
                        f::toggle(
                            ui,
                            &mut self.xf.x.settings.grid,
                            "Show the grid in new scenes",
                            "New scenes start with the floor grid visible.",
                        );
                        f::toggle(
                            ui,
                            &mut self.xf.x.settings.max_on_play,
                            "Maximise the game view when playing starts",
                            "Press Play and the panels hide, Output too. Press Stop to get them back.",
                        );
                    }
                    // Only this list can outgrow the dialog.
                    2 => {
                        egui::ScrollArea::vertical().max_height(ui.available_height()).show(ui, |ui| self.import_defaults_page(ui));
                    }
                    _ => {
                        crate::theme::note(
                            ui,
                            crate::theme::Tone::Teal,
                            "These are saved in the project and apply the next time the engine starts.",
                        );
                        for (section, key, label, tip, default) in FEATURES {
                            let mut on: bool = self.feature_value(section, key, default);
                            if crate::forge_ui::toggle(ui, &mut on, label, tip) {
                                feature_change.push((format!("{section}|{key}"), on));
                            }
                        }
                        ui.add_space(theme::GAP);
                        if theme::primary_button(ui, "", "Restart the engine now", "Applies the changes by restarting the engine").clicked()
                        {
                            restart = true;
                        }
                    }
                }
            });
        let open = answer.waiting();
        for (pair, on) in feature_change {
            if let Some((section, key)) = pair.split_once('|') {
                self.set_feature(section, key, on);
            }
        }
        if self.xf.x.settings != before {
            save(&self.xf.x.settings);
            self.apply_settings_to_stage();
        }
        if restart {
            self.stop();
            self.crash = Crash::default();
        }
        if !open {
            self.xf.x.settings_open = false;
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/settings/tests.rs"]
mod tests;
