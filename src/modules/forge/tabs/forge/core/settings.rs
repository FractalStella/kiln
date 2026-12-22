use super::refs::{ini_get, ini_set};
use super::*;
use crate::ui::window;
use serde_json::Map;
use std::collections::BTreeMap;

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

pub const ACTIONS: [(&str, &str, &str); 17] = [
    ("tool_select", "Select tool", "Q"),
    ("tool_move", "Move tool", "W"),
    ("tool_rotate", "Rotate tool", "E"),
    ("tool_scale", "Scale tool", "R"),
    ("tool_rect", "Rect tool", "T"),
    ("snap", "Snap to the grid", "Y"),
    ("local", "Local or global axes", "Z"),
    ("poly", "Edit points of a shape", "P"),
    ("ortho", "Perspective or orthographic", "5"),
    ("view_front", "Front view", "1"),
    ("view_right", "Right view", "3"),
    ("view_top", "Top view", "7"),
    ("frame", "Frame the selection", "F"),
    ("pause", "Pause the game", "F7"),
    ("step", "Step one frame", "F8"),
    ("vertex", "Snap to corners (hold)", "V"),
    ("fire", "Build the game", "F9"),
];

#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    pub style: NavStyle,
    pub fly_speed: f32,
    pub inertia: bool,
    pub grid: bool,
    pub max_on_play: bool,
    pub keys: BTreeMap<String, String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { style: NavStyle::Unity, fly_speed: 1.0, inertia: true, grid: true, max_on_play: true, keys: BTreeMap::new() }
    }
}

impl Settings {
    pub fn key_name(&self, action: &str) -> String {
        if let Some(chosen) = self.keys.get(action) {
            return chosen.clone();
        }
        ACTIONS.iter().find(|entry| entry.0 == action).map(|entry| entry.2.to_string()).unwrap_or_default()
    }

    pub fn key(&self, action: &str) -> egui::Key {
        egui::Key::from_name(&self.key_name(action)).unwrap_or(egui::Key::Escape)
    }

    pub fn to_json(&self) -> Value {
        let mut keys: Map<String, Value> = Map::new();
        for (action, name) in &self.keys {
            keys.insert(action.clone(), json!(name));
        }
        json!({"style": self.style.name(), "fly": self.fly_speed, "inertia": self.inertia, "grid": self.grid, "max_on_play": self.max_on_play, "keys": keys})
    }

    pub fn from_json(value: &Value) -> Settings {
        let mut keys: BTreeMap<String, String> = BTreeMap::new();
        if let Some(map) = value["keys"].as_object() {
            for (action, name) in map {
                if let Some(text) = name.as_str() {
                    keys.insert(action.clone(), text.to_string());
                }
            }
        }
        Settings {
            style: NavStyle::from_name(value["style"].as_str().unwrap_or("unity")),
            fly_speed: value["fly"].as_f64().unwrap_or(1.0).clamp(0.05, 40.0) as f32,
            inertia: value["inertia"].as_bool().unwrap_or(true),
            grid: value["grid"].as_bool().unwrap_or(true),
            max_on_play: value["max_on_play"].as_bool().unwrap_or(true),
            keys,
        }
    }
}

fn file() -> Option<PathBuf> {
    crate::shell::data_dir(false).map(|dir| dir.join("stage_settings.json"))
}

pub fn load() -> Settings {
    file()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .map(|value| Settings::from_json(&value))
        .unwrap_or_default()
}

pub fn save(settings: &Settings) {
    if let Some(path) = file() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, settings.to_json().to_string());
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
        let mut open: bool = true;
        let before: Settings = self.xf.x.settings.clone();
        let mut restart: bool = false;
        let mut feature_change: Vec<(String, bool)> = Vec::new();
        let mut rebind: Option<String> = self.xf.x.rebinding.clone();
        let was_rebinding: bool = rebind.is_some();
        let held: egui::Modifiers = ctx.input(|input| input.modifiers);
        let captured: Option<egui::Key> = if rebind.is_some() {
            ctx.input(|input| {
                input
                    .events
                    .iter()
                    .find_map(|event| if let egui::Event::Key { key, pressed: true, .. } = event { Some(*key) } else { None })
            })
        } else {
            None
        };
        if let (Some(action), Some(key)) = (rebind.clone(), captured) {
            if key == egui::Key::Escape {
                rebind = None;
            } else {
                let text: String = if action.starts_with("cmd:") { super::keymap::describe(held, key) } else { key.name().to_string() };
                self.xf.x.settings.keys.insert(action, text);
                rebind = None;
            }
        }
        window::Window::new("Stage settings")
            .default_height(crate::theme::size::CARD_H)
            .open(&mut open)
            .default_width(480.0)
            .collapsible(false)
            .show(ctx, |ui| {
                theme::dialog_look(ui);
                theme::segmented(
                    ui,
                    &mut self.xf.x.settings_tab,
                    &[
                        (0u8, "Navigation", "How the camera moves in the Stage"),
                        (1, "Keys", "Rebind the tool keys"),
                        (2, "Engine features", "Switch engine features on or off"),
                        (3, "Import defaults", "What new pictures and models start with"),
                    ],
                );
                ui.add_space(6.0);
                match self.xf.x.settings_tab {
                    0 => {
                        use crate::forge_ui::{self as f, Brick};
                        let styles: [NavStyle; 3] = [NavStyle::Unity, NavStyle::Godot, NavStyle::Blender];
                        let items: Vec<Brick> = styles
                            .iter()
                            .map(|st| Brick {
                                title: match st {
                                    NavStyle::Unity => "Unity",
                                    NavStyle::Godot => "Godot",
                                    NavStyle::Blender => "Blender",
                                },
                                tagline: match st {
                                    NavStyle::Unity => "right mouse flies",
                                    NavStyle::Godot => "middle mouse orbits",
                                    NavStyle::Blender => "middle orbit, ctrl zoom",
                                },
                                icon: match st {
                                    NavStyle::Unity => "camview",
                                    NavStyle::Godot => "camera",
                                    NavStyle::Blender => "rotate",
                                },
                                glaze: match st {
                                    NavStyle::Unity => theme::INFO,
                                    NavStyle::Godot => theme::SUCCESS,
                                    NavStyle::Blender => theme::DECORATION,
                                },
                                tip_title: st.name(),
                                tip_body: st.blurb(),
                            })
                            .collect();
                        let current: Option<usize> = styles.iter().position(|st| *st == self.xf.x.settings.style);
                        if let Some(i) = f::bricks(ui, 200.0, &items, current) {
                            self.xf.x.settings.style = styles[i];
                        }
                        ui.add_space(4.0);
                        f::callout(ui, f::Tone::Teal, self.xf.x.settings.style.blurb());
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
                            "Press Play and the game view fills the editor. Press Stop to get the layout back.",
                        );
                    }
                    1 => {
                        egui::ScrollArea::vertical().id_salt("stage_keys").auto_shrink(false).show(ui, |ui| {
                            theme::section(ui, "Commands");
                            self.command_keys_page(ui, &mut rebind);
                            ui.add_space(8.0);
                            theme::section(ui, "View and tools");
                            theme::grid("keys_grid").num_columns(3).show(ui, |ui| {
                                for (action, label, _) in ACTIONS {
                                    ui.label(label);
                                    let name: String = self.xf.x.settings.key_name(action);
                                    let waiting: bool = rebind.as_deref() == Some(action);
                                    if ui
                                        .add(
                                            crate::theme::kit::Button::new(if waiting { "press a key...".to_string() } else { name })
                                                .min_size(egui::vec2(120.0, theme::ROW_H - 4.0)),
                                        )
                                        .on_hover_text("Click, then press a key to assign it. Esc cancels.")
                                        .clicked()
                                    {
                                        rebind = Some(action.to_string());
                                    }
                                    if self.xf.x.settings.keys.contains_key(action) && theme::sbtn(ui, "reset").clicked() {
                                        self.xf.x.settings.keys.remove(action);
                                    }
                                    ui.end_row();
                                }
                            });
                        });
                    }
                    3 => self.import_defaults_page(ui),
                    _ => {
                        crate::forge_ui::callout(
                            ui,
                            crate::forge_ui::Tone::Teal,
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
        if theme::esc_pressed(ctx) && !was_rebinding {
            open = false;
        }
        self.xf.x.rebinding = rebind;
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
            self.xf.x.rebinding = None;
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/settings/tests.rs"]
mod tests;
