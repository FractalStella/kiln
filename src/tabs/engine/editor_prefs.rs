use super::*;
use eframe::egui::RichText;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct EditorPrefs {
    pub ui_scale: f32,
    pub compact: bool,
    pub accent: u8,
    pub code_font: f32,
    pub tab_size: u8,
    pub line_numbers: bool,
    pub minimap: bool,
    pub auto_indent: bool,
    pub trim_whitespace: bool,
    pub autosave_minutes: u32,
    pub external_editor: String,
    pub grid_size: f32,
    pub snap_step: f32,
    pub look_sensitivity: f32,
    pub invert_x: bool,
    pub invert_y: bool,
    pub freelook_keys: u8,
    pub show_hidden: bool,
    pub new_file_dir: String,
    pub tooltip_delay: f32,
    pub confirm_discard: bool,
    pub show_known_godot_messages: bool,
    pub wrap_lines: bool,
    pub external_on_open: bool,
    pub clear_output_on_play: bool,
    pub restore_scenes: bool,
}

impl Default for EditorPrefs {
    fn default() -> Self {
        EditorPrefs {
            ui_scale: 1.0,
            compact: false,
            accent: 0,
            code_font: 13.5,
            tab_size: 4,
            line_numbers: true,
            minimap: false,
            auto_indent: true,
            trim_whitespace: false,
            autosave_minutes: 0,
            external_editor: String::new(),
            grid_size: 1.0,
            snap_step: 0.5,
            look_sensitivity: 1.0,
            invert_x: false,
            invert_y: false,
            freelook_keys: 0,
            show_hidden: false,
            new_file_dir: String::new(),
            tooltip_delay: 0.35,
            confirm_discard: true,
            show_known_godot_messages: false,
            wrap_lines: false,
            external_on_open: false,
            clear_output_on_play: true,
            restore_scenes: true,
        }
    }
}

impl EditorPrefs {
    pub fn look_gain(&self) -> (f32, f32) {
        (self.look_sensitivity * if self.invert_x { -1.0 } else { 1.0 }, self.look_sensitivity * if self.invert_y { -1.0 } else { 1.0 })
    }

    pub fn load_from(path: &Path) -> EditorPrefs {
        std::fs::read_to_string(path).ok().and_then(|text| serde_json::from_str::<EditorPrefs>(&text).ok()).map(|prefs| prefs.clamped()).unwrap_or_default()
    }

    pub fn save_to(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, text);
        }
    }

    pub fn clamped(mut self) -> EditorPrefs {
        self.ui_scale = self.ui_scale.clamp(0.6, 2.5);
        self.code_font = self.code_font.clamp(8.0, 32.0);
        self.tab_size = self.tab_size.clamp(1, 12);
        self.look_sensitivity = self.look_sensitivity.clamp(0.1, 5.0);
        self.grid_size = self.grid_size.clamp(0.001, 1000.0);
        self.snap_step = self.snap_step.clamp(0.001, 1000.0);
        self.autosave_minutes = self.autosave_minutes.min(240);
        self.accent = self.accent.min(3);
        self.tooltip_delay = self.tooltip_delay.clamp(0.0, 3.0);
        self
    }
}

fn prefs_file() -> Option<PathBuf> {
    crate::shell::data_dir(false).map(|dir| dir.join("editor_prefs.json"))
}

const CATS: [&str; 8] = ["Interface", "Text editor", "2D and 3D", "File system", "Autosave", "Output", "Run", "Shortcuts"];
const SHORTCUTS_CATEGORY: usize = 7;
const ACCENTS: [(&str, Color32); 4] = [("Ember", Color32::from_rgb(214, 106, 48)), ("Moss", Color32::from_rgb(110, 160, 84)), ("Sky", Color32::from_rgb(86, 148, 214)), ("Violet", Color32::from_rgb(150, 110, 210))];

const ITEMS: [(usize, &str, &str, &str); 26] = [
    (1, "wrap_lines", "Wrap long lines", "Long lines continue underneath instead of scrolling sideways"),
    (1, "external_on_open", "Open scripts in the external editor", "Double-clicking a script starts the external editor command"),
    (6, "clear_output_on_play", "Clear the output on Play", "Start every run with an empty Output panel"),
    (6, "restore_scenes", "Reopen scene tabs", "Open the scenes you had open when the project was last used"),
    (0, "ui_scale", "Interface scale", "Makes every panel bigger or smaller"),
    (0, "compact", "Compact density", "Tighter spacing between controls"),
    (0, "accent", "Accent colour", "Selection and highlight colour"),
    (0, "tooltip_delay", "Tooltip delay (seconds)", "How long to hover before a tip appears"),
    (1, "code_font", "Code font size", "Size of the script editor text"),
    (1, "tab_size", "Tab size", "Spaces a tab is worth"),
    (1, "line_numbers", "Line numbers", "Numbers in the script editor margin"),
    (1, "minimap", "Minimap", "Overview strip beside the script"),
    (1, "auto_indent", "Auto indent", "Keep the indent of the line above"),
    (1, "trim_whitespace", "Trim trailing whitespace on save", "Removes spaces at line ends"),
    (1, "external_editor", "External editor command", "Program to open scripts in, for example code {file}"),
    (2, "grid_size", "Grid size", "Spacing of the stage grid for new scenes"),
    (2, "snap_step", "Snap step", "Distance moved when snapping"),
    (2, "look_sensitivity", "Camera sensitivity", "Mouse speed for orbit and look"),
    (2, "invert_x", "Invert horizontal look", "Flip left and right when orbiting"),
    (2, "invert_y", "Invert vertical look", "Flip up and down when orbiting"),
    (2, "freelook_keys", "Free-look keys", "Which keys fly the camera"),
    (3, "show_hidden", "Show hidden files", "List files starting with a dot"),
    (3, "confirm_discard", "Ask before discarding changes", "Off saves the scene first instead of asking"),
    (3, "new_file_dir", "New file folder", "Where new files go, relative to the project (blank for assets)"),
    (4, "autosave_minutes", "Autosave scene every (minutes)", "0 turns it off; saves only a changed scene"),
    (5, "show_known_godot_messages", "Show known Godot messages", "Harmless notices the engine prints when a game closes, such as a report of audio still playing. Hidden by default"),
];

pub(super) fn reset_item(prefs: &mut EditorPrefs, defaults: &EditorPrefs, id: &str) {
    match id {
        "ui_scale" => prefs.ui_scale = defaults.ui_scale,
        "compact" => prefs.compact = defaults.compact,
        "accent" => prefs.accent = defaults.accent,
        "tooltip_delay" => prefs.tooltip_delay = defaults.tooltip_delay,
        "code_font" => prefs.code_font = defaults.code_font,
        "tab_size" => prefs.tab_size = defaults.tab_size,
        "line_numbers" => prefs.line_numbers = defaults.line_numbers,
        "minimap" => prefs.minimap = defaults.minimap,
        "auto_indent" => prefs.auto_indent = defaults.auto_indent,
        "trim_whitespace" => prefs.trim_whitespace = defaults.trim_whitespace,
        "external_editor" => prefs.external_editor = defaults.external_editor.clone(),
        "grid_size" => prefs.grid_size = defaults.grid_size,
        "snap_step" => prefs.snap_step = defaults.snap_step,
        "look_sensitivity" => prefs.look_sensitivity = defaults.look_sensitivity,
        "invert_x" => prefs.invert_x = defaults.invert_x,
        "invert_y" => prefs.invert_y = defaults.invert_y,
        "freelook_keys" => prefs.freelook_keys = defaults.freelook_keys,
        "show_hidden" => prefs.show_hidden = defaults.show_hidden,
        "confirm_discard" => prefs.confirm_discard = defaults.confirm_discard,
        "new_file_dir" => prefs.new_file_dir = defaults.new_file_dir.clone(),
        "autosave_minutes" => prefs.autosave_minutes = defaults.autosave_minutes,
        "show_known_godot_messages" => prefs.show_known_godot_messages = defaults.show_known_godot_messages,
        "wrap_lines" => prefs.wrap_lines = defaults.wrap_lines,
        "external_on_open" => prefs.external_on_open = defaults.external_on_open,
        "clear_output_on_play" => prefs.clear_output_on_play = defaults.clear_output_on_play,
        "restore_scenes" => prefs.restore_scenes = defaults.restore_scenes,
        _ => {}
    }
}

fn control(prefs: &mut EditorPrefs, ui: &mut egui::Ui, id: &str) {
    match id {
        "ui_scale" => drop(ui.add(egui::Slider::new(&mut prefs.ui_scale, 0.6..=2.5).step_by(0.05))),
        "compact" => drop(ui.checkbox(&mut prefs.compact, "")),
        "tooltip_delay" => drop(ui.add(egui::Slider::new(&mut prefs.tooltip_delay, 0.0..=3.0).step_by(0.05))),
        "confirm_discard" => drop(ui.checkbox(&mut prefs.confirm_discard, "")),
        "accent" => {
            egui::ComboBox::from_id_salt("ep_accent").selected_text(ACCENTS[prefs.accent as usize % 4].0).show_ui(ui, |ui| {
                for (index, (name, _)) in ACCENTS.iter().enumerate() {
                    ui.selectable_value(&mut prefs.accent, index as u8, *name);
                }
            });
        }
        "code_font" => drop(ui.add(egui::Slider::new(&mut prefs.code_font, 8.0..=32.0).step_by(0.5))),
        "tab_size" => drop(ui.add(egui::DragValue::new(&mut prefs.tab_size).range(1..=12))),
        "line_numbers" => drop(ui.checkbox(&mut prefs.line_numbers, "")),
        "minimap" => drop(ui.checkbox(&mut prefs.minimap, "")),
        "auto_indent" => drop(ui.checkbox(&mut prefs.auto_indent, "")),
        "trim_whitespace" => drop(ui.checkbox(&mut prefs.trim_whitespace, "")),
        "external_editor" => drop(ui.add(egui::TextEdit::singleline(&mut prefs.external_editor).desired_width(220.0))),
        "grid_size" => drop(ui.add(egui::DragValue::new(&mut prefs.grid_size).speed(0.05).range(0.001..=1000.0))),
        "snap_step" => drop(ui.add(egui::DragValue::new(&mut prefs.snap_step).speed(0.05).range(0.001..=1000.0))),
        "look_sensitivity" => drop(ui.add(egui::Slider::new(&mut prefs.look_sensitivity, 0.1..=5.0))),
        "invert_x" => drop(ui.checkbox(&mut prefs.invert_x, "")),
        "invert_y" => drop(ui.checkbox(&mut prefs.invert_y, "")),
        "freelook_keys" => {
            ui.selectable_value(&mut prefs.freelook_keys, 0, "W A S D");
            ui.selectable_value(&mut prefs.freelook_keys, 1, "Arrows");
        }
        "show_hidden" => drop(ui.checkbox(&mut prefs.show_hidden, "")),
        "new_file_dir" => drop(ui.add(egui::TextEdit::singleline(&mut prefs.new_file_dir).desired_width(220.0))),
        "autosave_minutes" => drop(ui.add(egui::DragValue::new(&mut prefs.autosave_minutes).range(0..=240))),
        "show_known_godot_messages" => drop(ui.checkbox(&mut prefs.show_known_godot_messages, "")),
        "wrap_lines" => drop(ui.checkbox(&mut prefs.wrap_lines, "")),
        "external_on_open" => drop(ui.checkbox(&mut prefs.external_on_open, "")),
        "clear_output_on_play" => drop(ui.checkbox(&mut prefs.clear_output_on_play, "")),
        "restore_scenes" => drop(ui.checkbox(&mut prefs.restore_scenes, "")),
        _ => {}
    }
}

pub struct Ep {
    pub prefs: EditorPrefs,
    pub open: bool,
    pub cat: usize,
    pub query: String,
    pub doc_open: bool,
    pub doc_query: String,
    pub doc_class: String,
    pub doc_for_query: String,
    pub classes: Vec<(String, String)>,
    pub list_asked: bool,
    pub docs: HashMap<String, Value>,
    pub asked: HashSet<String>,
    pub trail: Vec<String>,
    pub at: usize,
    pub report_open: bool,
    pub about_open: bool,
    pub saved_view: Option<(bool, bool)>,
    pub loaded: bool,
    pub zoom_set: f32,
    pub accent_set: u8,
    pub compact_set: bool,
    pub autosave_at: Instant,
}

impl Default for Ep {
    fn default() -> Self {
        Ep {
            prefs: EditorPrefs::default(),
            open: false,
            cat: 0,
            query: String::new(),
            doc_open: false,
            doc_query: String::new(),
            doc_class: String::new(),
            doc_for_query: String::new(),
            classes: Vec::new(),
            list_asked: false,
            docs: HashMap::new(),
            asked: HashSet::new(),
            trail: Vec::new(),
            at: 0,
            report_open: false,
            about_open: false,
            saved_view: None,
            loaded: false,
            zoom_set: 1.0,
            accent_set: 0,
            compact_set: false,
            autosave_at: Instant::now(),
        }
    }
}

pub fn open_path(target: &str) {
    let _ = if cfg!(windows) {
        std::process::Command::new("cmd").args(["/C", "start", "", target]).spawn()
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(target).spawn()
    } else {
        std::process::Command::new("xdg-open").arg(target).spawn()
    };
}

pub fn search_classes<'a>(classes: &'a [(String, String)], query: &str, limit: usize) -> Vec<&'a str> {
    let needle: String = query.trim().to_lowercase();
    let mut exact: Vec<&str> = Vec::new();
    let mut prefix: Vec<&str> = Vec::new();
    let mut inside: Vec<&str> = Vec::new();
    for (name, _) in classes {
        let lower: String = name.to_lowercase();
        if needle.is_empty() || lower == needle {
            if lower == needle && !needle.is_empty() {
                exact.push(name);
            } else {
                prefix.push(name);
            }
        } else if lower.starts_with(&needle) {
            prefix.push(name);
        } else if lower.contains(&needle) {
            inside.push(name);
        }
    }
    exact.into_iter().chain(prefix).chain(inside).take(limit).collect()
}

pub fn report_text(version: &str, project: &str, status: &str, engine_ready: bool) -> String {
    format!("Kiln {version}\nPlatform: {} {}\nProject: {project}\nEngine: {status} (ready: {engine_ready})\n\nWhat I did:\n\nWhat I expected:\n\nWhat happened instead:\n", std::env::consts::OS, std::env::consts::ARCH)
}

impl Engine {
    pub(super) fn menu_editor_more(&mut self, ui: &mut egui::Ui, _acts: &mut Vec<Act>) {
        ui.separator();
        let distraction: bool = self.xf.x.ep.saved_view.is_some();
        if ui.selectable_label(distraction, "Distraction-free mode").on_hover_text("Hides the bottom panels and fills the window with the view").clicked() {
            self.toggle_distraction();
            ui.close();
        }
        if ui.button("Toggle fullscreen").clicked() {
            let now: bool = ui.ctx().input(|input| input.viewport().fullscreen.unwrap_or(false));
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Fullscreen(!now));
            ui.close();
        }
        if ui.button("Open editor data folder").on_hover_text("Where Kiln keeps its settings and layouts").clicked() {
            if let Some(dir) = crate::shell::data_dir(false) {
                let _ = std::fs::create_dir_all(&dir);
                open_path(&dir.to_string_lossy());
            }
            ui.close();
        }
        if ui.button("Reset editor settings").clicked() {
            self.xf.x.ep.prefs = EditorPrefs::default();
            self.save_prefs();
            ui.close();
        }
    }

    pub(super) fn menu_help_more(&mut self, ui: &mut egui::Ui, _acts: &mut Vec<Act>) {
        if ui.add(egui::Button::new("Reference: Ember, Kiln and Godot...").shortcut_text("F1")).clicked() {
            self.xf.x.ep.doc_open = true;
            ui.close();
        }
        if ui.button("Search help for the word under the cursor").clicked() {
            self.search_help_at_cursor();
            ui.close();
        }
        ui.separator();
        if ui.button("Online docs").on_hover_text("Opens the Godot manual in your browser").clicked() {
            open_path("https://docs.godotengine.org/en/stable/");
            ui.close();
        }
        if ui.button("Report a problem...").clicked() {
            self.xf.x.ep.report_open = true;
            ui.close();
        }
        if ui.button("About Kiln").clicked() {
            self.xf.x.ep.about_open = true;
            ui.close();
        }
    }

    fn toggle_distraction(&mut self) {
        if let Some((bottom, maximized)) = self.xf.x.ep.saved_view.take() {
            self.show_bottom = bottom;
            self.xf.maximized = maximized;
        } else {
            self.xf.x.ep.saved_view = Some((self.show_bottom, self.xf.maximized));
            self.show_bottom = false;
            self.xf.maximized = true;
        }
    }

    fn save_prefs(&self) {
        if let Some(path) = prefs_file() {
            self.xf.x.ep.prefs.save_to(&path);
        }
    }

    fn search_help_at_cursor(&mut self) {
        let found: Option<(String, Option<crate::ember::ide::DocHit>)> = if self.center >= 1 {
            self.open_files.get(self.center - 1).and_then(|file| {
                let before: &str = &file.text.chars().take(file.cursor).collect::<String>();
                let line: usize = before.matches('\n').count();
                let col: usize = before.rsplit('\n').next().map_or(0, |last| last.chars().count());
                let style = crate::ember::detect(&file.text);
                crate::ember::ide::word_at(&file.text, line, col).map(|found| (found.0, crate::ember::ide::doc_hit(&file.text, style, line, col, &self.db)))
            })
        } else {
            None
        };
        crate::ember::docs::warm();
        match found {
            Some((_, Some(crate::ember::ide::DocHit::Ref(target)))) => self.docs_open_at(target),
            Some((word, _)) => { self.xf.x.ep.doc_open = true; self.xf.x.ep.doc_query = word; }
            None => { self.xf.x.ep.doc_open = true; }
        }
    }

    pub(super) fn take_class_list(&mut self, v: Value) {
        self.xf.x.ep.classes = v["classes"].as_array().map(|list| list.iter().filter_map(|entry| entry.as_str()).filter_map(|entry| entry.split_once(':')).map(|(name, parent)| (name.to_string(), parent.to_string())).collect()).unwrap_or_default();
    }

    pub(super) fn take_class_doc(&mut self, class: String, v: Value) {
        if v["parent"].is_string() {
            self.xf.x.ep.docs.insert(class, v);
        }
    }

    fn goto_class(&mut self, class: &str) {
        let ep = &mut self.xf.x.ep;
        if ep.doc_class == class {
            return;
        }
        ep.trail.truncate(ep.at + usize::from(!ep.trail.is_empty()));
        ep.trail.push(class.to_string());
        ep.at = ep.trail.len() - 1;
        ep.doc_class = class.to_string();
    }

    pub(super) fn editor_prefs_windows(&mut self, ctx: &egui::Context) {
        if !self.xf.x.ep.loaded {
            self.xf.x.ep.loaded = true;
            if let Some(path) = prefs_file() {
                self.xf.x.ep.prefs = EditorPrefs::load_from(&path);
            }
        }
        if ctx.input(|input| input.key_pressed(egui::Key::F1)) {
            if self.xf.station == forge::Station::Code {
                self.search_help_at_cursor();
            } else {
                self.xf.x.ep.doc_open = true;
            }
        }
        self.apply_editor_prefs(ctx);
        self.autosave_tick();
        self.prefs_window(ctx);
        self.docs_window(ctx);
        self.report_windows(ctx);
    }

    fn apply_editor_prefs(&mut self, ctx: &egui::Context) {
        let prefs: EditorPrefs = self.xf.x.ep.prefs.clone();
        ctx.data_mut(|data| data.insert_temp(egui::Id::new("ep_code_font"), prefs.code_font));
        if (self.xf.x.ep.zoom_set - prefs.ui_scale).abs() > 0.001 {
            ctx.set_zoom_factor(prefs.ui_scale);
            self.xf.x.ep.zoom_set = prefs.ui_scale;
        }
        if self.xf.x.ep.compact_set != prefs.compact {
            let factor: f32 = if prefs.compact { 0.7 } else { 1.0 / 0.7 };
            ctx.all_styles_mut(|style| {
                style.spacing.item_spacing.y *= factor;
                style.spacing.button_padding.y *= factor;
            });
            self.xf.x.ep.compact_set = prefs.compact;
        }
        if self.xf.x.ep.accent_set != prefs.accent {
            let color: Color32 = ACCENTS[prefs.accent as usize % 4].1;
            ctx.all_styles_mut(|style| style.visuals.selection.bg_fill = color.gamma_multiply(0.5));
            self.xf.x.ep.accent_set = prefs.accent;
        }
        if (ctx.global_style().interaction.tooltip_delay - prefs.tooltip_delay).abs() > 0.001 {
            ctx.all_styles_mut(|style| style.interaction.tooltip_delay = prefs.tooltip_delay);
        }
    }

    fn autosave_tick(&mut self) {
        let minutes: u32 = self.xf.x.ep.prefs.autosave_minutes;
        if minutes == 0 || self.playing || self.xf.x.ep.autosave_at.elapsed() < Duration::from_secs(u64::from(minutes) * 60) {
            return;
        }
        self.xf.x.ep.autosave_at = Instant::now();
        if self.scene.as_ref().is_some_and(|scene| scene.dirty) {
            self.call("save", json!([]), Rk::Saved(false));
        }
    }

    fn prefs_window(&mut self, ctx: &egui::Context) {
        if !self.xf.x.ep.open {
            return;
        }
        let mut open: bool = true;
        let before: EditorPrefs = self.xf.x.ep.prefs.clone();
        let mut stage_keys: bool = false;
        egui::Window::new("Editor settings").open(&mut open).default_width(560.0).default_height(420.0).show(ctx, |ui| { theme::dialog_look(ui);
            ui.add(egui::TextEdit::singleline(&mut self.xf.x.ep.query).hint_text("Search settings").desired_width(f32::INFINITY));
            ui.separator();
            let query: String = self.xf.x.ep.query.trim().to_lowercase();
            ui.horizontal_top(|ui| {
                if query.is_empty() {
                    ui.vertical(|ui| {
                        ui.set_width(120.0);
                        for (index, name) in CATS.iter().enumerate() {
                            ui.selectable_value(&mut self.xf.x.ep.cat, index, *name);
                        }
                    });
                    ui.separator();
                }
                ui.vertical(|ui| {
                    let cat: usize = self.xf.x.ep.cat;
                    let mut shown: usize = 0;
                    egui::ScrollArea::vertical().id_salt("ep_rows").max_height((ui.available_height() - 36.0).max(160.0)).show(ui, |ui| {
                        for (page, name) in CATS.iter().enumerate() {
                            let rows: Vec<&(usize, &str, &str, &str)> = ITEMS.iter().filter(|(item_cat, _, label, tip)| {
                                *item_cat == page && if query.is_empty() { page == cat } else { label.to_lowercase().contains(&query) || tip.to_lowercase().contains(&query) || name.to_lowercase().contains(&query) }
                            }).collect();
                            if rows.is_empty() {
                                continue;
                            }
                            shown += rows.len();
                            crate::forge_ui::slab(ui, name, "", "setup", |ui| {
                                for (_, id, label, tip) in rows {
                                    crate::forge_ui::field(ui, label, tip, |ui| control(&mut self.xf.x.ep.prefs, ui, id));
                                }
                            });
                        }
                    });
                    if query.is_empty() && cat != SHORTCUTS_CATEGORY && theme::sbtn(ui, "Reset this page to defaults").clicked() {
                        let defaults: EditorPrefs = EditorPrefs::default();
                        for (item_cat, id, _, _) in ITEMS {
                            if item_cat == cat {
                                reset_item(&mut self.xf.x.ep.prefs, &defaults, id);
                            }
                        }
                    }
                    if (query.is_empty() && cat == SHORTCUTS_CATEGORY) || (!query.is_empty() && ("shortcuts keys keyboard navigation".contains(&query) || shown == 0)) {
                        crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Keys and mouse navigation live in the stage settings.");
                        theme::grid("ep_keys").show(ui, |ui| {
                            for (action, label, _) in super::settings::ACTIONS {
                                theme::cell_label(ui, label);
                                ui.label(RichText::new(self.xf.x.settings.key_name(action)).monospace().color(theme::EMBER_HI));
                                ui.end_row();
                            }
                        });
                        if ui.button("Open keys and navigation").clicked() {
                            stage_keys = true;
                        }
                    }
                    if !query.is_empty() && shown == 0 {
                        crate::forge_ui::empty(ui, "select", "No settings match", "Try a different word.");
                    }
                });
            });
        });
        if stage_keys {
            self.xf.x.settings_open = true;
            self.xf.x.settings_tab = 1;
        }
        if self.xf.x.ep.prefs != before {
            self.xf.x.ep.prefs = self.xf.x.ep.prefs.clone().clamped();
            self.save_prefs();
        }
        if !open {
            self.xf.x.ep.open = false;
        }
    }

    fn class_window(&mut self, ctx: &egui::Context) {
        if !self.xf.x.ep.doc_open {
            return;
        }
        if !self.xf.x.ep.list_asked && self.host.is_some() {
            self.xf.x.ep.list_asked = true;
            self.call("class_list", Value::Null, Rk::ClassList);
        }
        if self.xf.x.ep.doc_query != self.xf.x.ep.doc_for_query {
            self.xf.x.ep.doc_for_query = self.xf.x.ep.doc_query.clone();
            let first: Option<String> = search_classes(&self.xf.x.ep.classes, &self.xf.x.ep.doc_query, 1).first().map(|name| name.to_string());
            if let (Some(first), false) = (first, self.xf.x.ep.doc_query.trim().is_empty()) {
                self.goto_class(&first);
            }
        }
        let current: String = self.xf.x.ep.doc_class.clone();
        if !current.is_empty() && !self.xf.x.ep.docs.contains_key(&current) && self.xf.x.ep.asked.insert(current.clone()) && self.host.is_some() {
            self.call("class_doc", json!([current.clone()]), Rk::ClassDoc(current.clone()));
        }
        let mut open: bool = true;
        let mut go: Option<String> = None;
        let mut step: i32 = 0;
        let found: Vec<String> = search_classes(&self.xf.x.ep.classes, &self.xf.x.ep.doc_query, 150).into_iter().map(String::from).collect();
        let doc: Option<Value> = self.xf.x.ep.docs.get(&current).cloned();
        let (at, trail_len) = (self.xf.x.ep.at, self.xf.x.ep.trail.len());
        egui::Window::new("Class reference").open(&mut open).default_width(760.0).default_height(520.0).show(ctx, |ui| { theme::dialog_look(ui);
            ui.horizontal(|ui| {
                if ui.add_enabled(at > 0, egui::Button::new("Back")).clicked() {
                    step = -1;
                }
                if ui.add_enabled(at + 1 < trail_len, egui::Button::new("Forward")).clicked() {
                    step = 1;
                }
                ui.add(egui::TextEdit::singleline(&mut self.xf.x.ep.doc_query).hint_text("Search any class").desired_width(f32::INFINITY));
            });
            ui.separator();
            ui.horizontal_top(|ui| {
                egui::ScrollArea::vertical().id_salt("ep_class_list").max_height(440.0).max_width(190.0).show(ui, |ui| {
                    ui.set_width(180.0);
                    for name in &found {
                        if ui.selectable_label(*name == current, name).clicked() {
                            go = Some(name.clone());
                        }
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical().id_salt("ep_class_doc").max_height(440.0).show(ui, |ui| {
                    if current.is_empty() {
                        ui.label(RichText::new(if self.xf.x.ep.classes.is_empty() { "Waiting for the engine..." } else { "Pick a class on the left or type its name." }).color(theme::BONE3));
                        return;
                    }
                    let Some(doc) = &doc else {
                        ui.label(RichText::new("Loading...").color(theme::BONE3));
                        return;
                    };
                    go = go.take().or_else(|| class_doc_ui(ui, &current, doc));
                });
            });
        });
        if step != 0 {
            let target: usize = (at as i32 + step) as usize;
            if let Some(name) = self.xf.x.ep.trail.get(target).cloned() {
                self.xf.x.ep.at = target;
                self.xf.x.ep.doc_class = name;
            }
        }
        if let Some(name) = go {
            self.goto_class(&name);
        }
        if !open {
            self.xf.x.ep.doc_open = false;
        }
    }

    fn report_windows(&mut self, ctx: &egui::Context) {
        if self.xf.x.ep.report_open {
            let project: String = self.project().map(|path| path.display().to_string()).unwrap_or_default();
            let mut text: String = report_text(env!("CARGO_PKG_VERSION"), &project, &self.status, self.host.as_ref().is_some_and(|host| host.is_ready()));
            let mut open: bool = true;
            egui::Window::new("Report a problem").open(&mut open).default_width(480.0).show(ctx, |ui| { theme::dialog_look(ui);
                crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Nothing is sent. Copy this and paste it wherever you report problems.");
                ui.add(egui::TextEdit::multiline(&mut text).desired_rows(12).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace));
                if ui.button("Copy to clipboard").clicked() {
                    ctx.copy_text(text.clone());
                }
            });
            if !open {
                self.xf.x.ep.report_open = false;
            }
        }
        if self.xf.x.ep.about_open {
            let mut open: bool = true;
            egui::Window::new("About Kiln").open(&mut open).collapsible(false).show(ctx, |ui| { theme::dialog_look(ui);
                ui.label(RichText::new(format!("Kiln {}", env!("CARGO_PKG_VERSION"))).strong().size(16.0).color(theme::EMBER_HI));
                ui.label(format!("{} {}", std::env::consts::OS, std::env::consts::ARCH));
                ui.label(RichText::new(format!("Engine: {}", self.status)).color(theme::BONE3));
            });
            if !open {
                self.xf.x.ep.about_open = false;
            }
        }
    }
}

fn link_row(ui: &mut egui::Ui, title: &str, names: &[String]) -> Option<String> {
    let mut chosen: Option<String> = None;
    if names.is_empty() {
        return None;
    }
    ui.add_space(4.0);
    ui.label(RichText::new(title).strong().color(theme::EMBER_HI));
    ui.horizontal_wrapped(|ui| {
        for name in names {
            if ui.link(name).clicked() {
                chosen = Some(name.clone());
            }
        }
    });
    chosen
}

fn strings(value: &Value) -> Vec<String> {
    value.as_array().map(|list| list.iter().filter_map(|entry| entry.as_str().map(String::from)).collect()).unwrap_or_default()
}

fn class_doc_ui(ui: &mut egui::Ui, class: &str, doc: &Value) -> Option<String> {
    let mut go: Option<String> = None;
    ui.label(RichText::new(class).strong().size(18.0).color(theme::BONE));
    let mut chain: Vec<String> = vec![class.to_string()];
    chain.extend(strings(&doc["chain"]));
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Inherits:").color(theme::BONE3));
        for (index, name) in chain.iter().enumerate().skip(1) {
            if index > 1 {
                ui.label(">");
            }
            if ui.link(name).clicked() {
                go = Some(name.clone());
            }
        }
        if chain.len() == 1 {
            ui.label("nothing");
        }
    });
    if !doc["instance"].as_bool().unwrap_or(true) {
        ui.label(RichText::new("Abstract: cannot be created directly").color(theme::BONE3).size(11.5));
    }
    go = go.or(link_row(ui, "Inherited by", &strings(&doc["children"])));
    let props: Vec<&Value> = doc["props"].as_array().map(|list| list.iter().collect()).unwrap_or_default();
    ui.add_space(6.0);
    ui.label(RichText::new(format!("Properties ({})", props.len())).strong().color(theme::EMBER_HI));
    for prop in props {
        ui.horizontal(|ui| {
            let kind: &str = prop["t"].as_str().unwrap_or("");
            if ui.link(kind).clicked() {
                go = Some(kind.to_string());
            }
            ui.label(RichText::new(prop["n"].as_str().unwrap_or("")).monospace().color(theme::BONE));
            ui.label(RichText::new(format!("= {}", prop["d"].as_str().unwrap_or(""))).monospace().color(theme::BONE3));
        });
    }
    let methods: Vec<&Value> = doc["methods"].as_array().map(|list| list.iter().collect()).unwrap_or_default();
    ui.add_space(6.0);
    ui.label(RichText::new(format!("Methods ({})", methods.len())).strong().color(theme::EMBER_HI));
    for method in methods {
        let args: Vec<String> = strings(&method["a"]);
        let ret: &str = method["r"].as_str().unwrap_or("");
        let tag: &str = if method["v"].as_bool().unwrap_or(false) { "virtual " } else if method["s"].as_bool().unwrap_or(false) { "static " } else { "" };
        ui.label(RichText::new(format!("{tag}{} {}({})", if ret.is_empty() { "void" } else { ret }, method["n"].as_str().unwrap_or(""), args.join(", "))).monospace().color(theme::BONE2).size(12.0));
    }
    let signals: Vec<&Value> = doc["signals"].as_array().map(|list| list.iter().collect()).unwrap_or_default();
    ui.add_space(6.0);
    ui.label(RichText::new(format!("Signals ({})", signals.len())).strong().color(theme::EMBER_HI));
    for signal in signals {
        ui.label(RichText::new(format!("{}({})", signal["n"].as_str().unwrap_or(""), strings(&signal["a"]).join(", "))).monospace().color(theme::BONE2).size(12.0));
    }
    let consts: Vec<&Value> = doc["consts"].as_array().map(|list| list.iter().collect()).unwrap_or_default();
    ui.add_space(6.0);
    ui.label(RichText::new(format!("Constants ({})", consts.len())).strong().color(theme::EMBER_HI));
    for constant in consts {
        let group: &str = constant["e"].as_str().unwrap_or("");
        ui.label(RichText::new(format!("{}{} = {}", if group.is_empty() { String::new() } else { format!("{group}.") }, constant["n"].as_str().unwrap_or(""), constant["v"])).monospace().color(theme::BONE2).size(12.0));
    }
    go
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(label: &str) -> PathBuf {
        let dir: PathBuf = std::env::temp_dir().join(format!("kiln-prefs-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn prefs_persist_and_reload() {
        let dir: PathBuf = temp("persist");
        let path: PathBuf = dir.join("editor_prefs.json");
        let mut prefs: EditorPrefs = EditorPrefs::default();
        prefs.ui_scale = 1.25;
        prefs.tab_size = 2;
        prefs.external_editor = "code {file}".into();
        prefs.invert_y = true;
        prefs.save_to(&path);
        assert_eq!(EditorPrefs::load_from(&path), prefs);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_or_broken_files_give_defaults_and_partial_files_fill_in() {
        let dir: PathBuf = temp("broken");
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(EditorPrefs::load_from(&dir.join("none.json")), EditorPrefs::default());
        std::fs::write(dir.join("bad.json"), "{nope").unwrap();
        assert_eq!(EditorPrefs::load_from(&dir.join("bad.json")), EditorPrefs::default());
        std::fs::write(dir.join("part.json"), "{\"tab_size\": 99, \"ui_scale\": 9.0}").unwrap();
        let part: EditorPrefs = EditorPrefs::load_from(&dir.join("part.json"));
        assert_eq!((part.tab_size, part.ui_scale, part.code_font), (12, 2.5, 13.5));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn inverted_axes_flip_the_look_gain() {
        let mut prefs: EditorPrefs = EditorPrefs::default();
        prefs.look_sensitivity = 2.0;
        prefs.invert_x = true;
        assert_eq!(prefs.look_gain(), (-2.0, 2.0));
    }

    #[test]
    fn every_setting_row_belongs_to_a_category() {
        for (cat, _, _, _) in ITEMS {
            assert!(cat < CATS.len());
        }
        for cat in 0..SHORTCUTS_CATEGORY {
            assert!(ITEMS.iter().any(|item| item.0 == cat), "category {} has no settings", CATS[cat]);
        }
        assert_eq!(CATS[SHORTCUTS_CATEGORY], "Shortcuts");
        assert_eq!(CATS.len(), SHORTCUTS_CATEGORY + 1);
    }

    #[test]
    fn every_setting_can_be_reset_and_new_ones_persist() {
        let defaults: EditorPrefs = EditorPrefs::default();
        let mut prefs: EditorPrefs = EditorPrefs { ui_scale: 2.0, compact: true, accent: 2, tooltip_delay: 1.5, code_font: 20.0, tab_size: 2, line_numbers: false, minimap: true, auto_indent: false, trim_whitespace: true, autosave_minutes: 9, external_editor: "x".into(), grid_size: 4.0, snap_step: 3.0, look_sensitivity: 2.0, invert_x: true, invert_y: true, freelook_keys: 1, show_hidden: true, new_file_dir: "a".into(), confirm_discard: false, show_known_godot_messages: true, wrap_lines: true, external_on_open: true, clear_output_on_play: false, restore_scenes: false };
        for (_, id, _, _) in ITEMS {
            reset_item(&mut prefs, &defaults, id);
        }
        assert_eq!(prefs, defaults);
        let dir: PathBuf = temp("new-prefs");
        let file: PathBuf = dir.join("p.json");
        EditorPrefs { tooltip_delay: 1.2, confirm_discard: false, ..EditorPrefs::default() }.save_to(&file);
        let back: EditorPrefs = EditorPrefs::load_from(&file);
        assert_eq!((back.tooltip_delay, back.confirm_discard), (1.2, false));
        assert_eq!(EditorPrefs { tooltip_delay: 99.0, ..EditorPrefs::default() }.clamped().tooltip_delay, 3.0);
    }

    #[test]
    fn known_godot_messages_are_hidden_by_default_and_the_choice_persists() {
        assert!(!EditorPrefs::default().show_known_godot_messages);
        let dir: PathBuf = temp("known-messages");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("old.json"), "{\"tab_size\": 2}").unwrap();
        assert!(!EditorPrefs::load_from(&dir.join("old.json")).show_known_godot_messages);
        let file: PathBuf = dir.join("p.json");
        EditorPrefs { show_known_godot_messages: true, ..EditorPrefs::default() }.save_to(&file);
        assert!(EditorPrefs::load_from(&file).show_known_godot_messages);
        let mut prefs: EditorPrefs = EditorPrefs { show_known_godot_messages: true, ..EditorPrefs::default() };
        reset_item(&mut prefs, &EditorPrefs::default(), "show_known_godot_messages");
        assert!(!prefs.show_known_godot_messages);
        let row: Option<&(usize, &str, &str, &str)> = ITEMS.iter().find(|item| item.1 == "show_known_godot_messages");
        assert_eq!(row.map(|item| CATS[item.0]), Some("Output"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn class_search_ranks_exact_then_prefix_then_inside() {
        let classes: Vec<(String, String)> = ["Node", "Node2D", "CanvasItem", "SubNode", "Sprite2D"].iter().map(|name| (name.to_string(), String::new())).collect();
        assert_eq!(search_classes(&classes, "node", 10), vec!["Node", "Node2D", "SubNode"]);
        assert_eq!(search_classes(&classes, "sprite", 10), vec!["Sprite2D"]);
        assert_eq!(search_classes(&classes, "", 2).len(), 2);
    }

    #[test]
    fn report_text_names_the_version_and_project() {
        let text: String = report_text("1.2.3", "/games/x", "Running", true);
        assert!(text.contains("Kiln 1.2.3") && text.contains("/games/x"));
    }
}
