use super::*;
use eframe::egui::RichText;
use serde::{Deserialize, Serialize};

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
    pub format_on_save: bool,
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
    pub code_theme: u8,
    pub spell_check: bool,
    pub undo_pause: f32,
    pub external_on_open: bool,
    pub clear_output_each_run: bool,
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
            format_on_save: false,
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
            code_theme: 0,
            spell_check: true,
            undo_pause: 1.0,
            external_on_open: false,
            clear_output_each_run: false,
            restore_scenes: true,
        }
    }
}

impl EditorPrefs {
    pub fn look_gain(&self) -> (f32, f32) {
        (self.look_sensitivity * if self.invert_x { -1.0 } else { 1.0 }, self.look_sensitivity * if self.invert_y { -1.0 } else { 1.0 })
    }

    pub fn load_from(path: &Path) -> EditorPrefs {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<EditorPrefs>(&text).ok())
            .map(|prefs| prefs.clamped())
            .unwrap_or_default()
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
const ACCENTS: [(&str, Color32); 4] =
    [("Ember", crate::theme::ACCENT), ("Moss", crate::theme::PLAY), ("Sky", crate::theme::GROUP_6), ("Violet", crate::theme::GROUP_7)];

const ITEMS: [(usize, &str, &str, &str); 30] = [
    (1, "code_theme", "Code colours", "How keywords, names, strings and comments are coloured"),
    (
        1,
        "spell_check",
        "Check spelling in comments and text",
        "Underlines unknown words in comments and strings (needs a dictionary, as in Scribe)",
    ),
    (1, "undo_pause", "Undo step length (seconds)", "Typing without a pause this long becomes one undo step"),
    (1, "wrap_lines", "Wrap long lines", "Long lines continue underneath instead of scrolling sideways"),
    (1, "external_on_open", "Open files with", "The program a script or text file opens in when you double-click it"),
    (6, "clear_output_each_run", "Clear the output on Play", "Off keeps earlier messages until you press Clear"),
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
    (1, "format_on_save", "Format C# on save", "Lays C# code out before saving it"),
    (1, "external_editor", "Command for that program", "Filled in for you. {file} is the file and {line} the line"),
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
    (
        5,
        "show_known_godot_messages",
        "Show known Godot messages",
        "Harmless notices the engine prints when a game closes, such as a report of audio still playing. Hidden by default",
    ),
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
        "format_on_save" => prefs.format_on_save = defaults.format_on_save,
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
        "code_theme" => prefs.code_theme = defaults.code_theme,
        "spell_check" => prefs.spell_check = defaults.spell_check,
        "undo_pause" => prefs.undo_pause = defaults.undo_pause,
        "external_on_open" => prefs.external_on_open = defaults.external_on_open,
        "clear_output_each_run" => prefs.clear_output_each_run = defaults.clear_output_each_run,
        "restore_scenes" => prefs.restore_scenes = defaults.restore_scenes,
        _ => {}
    }
}

fn control(prefs: &mut EditorPrefs, ui: &mut egui::Ui, id: &str) {
    match id {
        "ui_scale" => drop(ui.add(crate::theme::kit::Slider::new(&mut prefs.ui_scale, 0.6..=2.5).step_by(0.05))),
        "compact" => drop(crate::theme::kit::checkbox(ui, &mut prefs.compact, "")),
        "tooltip_delay" => drop(ui.add(crate::theme::kit::Slider::new(&mut prefs.tooltip_delay, 0.0..=3.0).step_by(0.05))),
        "confirm_discard" => drop(crate::theme::kit::checkbox(ui, &mut prefs.confirm_discard, "")),
        "accent" => {
            crate::theme::kit::ComboBox::from_id_salt("ep_accent").selected_text(ACCENTS[prefs.accent as usize % 4].0).show_ui(ui, |ui| {
                for (index, (name, _)) in ACCENTS.iter().enumerate() {
                    crate::theme::kit::selectable_value(ui, &mut prefs.accent, index as u8, *name);
                }
            });
        }
        "code_font" => drop(ui.add(crate::theme::kit::Slider::new(&mut prefs.code_font, 8.0..=32.0).step_by(0.5))),
        "tab_size" => drop(ui.add(crate::theme::kit::DragValue::new(&mut prefs.tab_size).range(1..=12))),
        "line_numbers" => drop(crate::theme::kit::checkbox(ui, &mut prefs.line_numbers, "")),
        "minimap" => drop(crate::theme::kit::checkbox(ui, &mut prefs.minimap, "")),
        "auto_indent" => drop(crate::theme::kit::checkbox(ui, &mut prefs.auto_indent, "")),
        "trim_whitespace" => drop(crate::theme::kit::checkbox(ui, &mut prefs.trim_whitespace, "")),
        "format_on_save" => drop(crate::theme::kit::checkbox(ui, &mut prefs.format_on_save, "")),
        "external_editor" => drop(ui.add(crate::theme::kit::TextEdit::singleline(&mut prefs.external_editor).desired_width(220.0))),
        "grid_size" => drop(ui.add(crate::theme::kit::DragValue::new(&mut prefs.grid_size).speed(0.05).range(0.001..=1000.0))),
        "snap_step" => drop(ui.add(crate::theme::kit::DragValue::new(&mut prefs.snap_step).speed(0.05).range(0.001..=1000.0))),
        "look_sensitivity" => drop(ui.add(crate::theme::kit::Slider::new(&mut prefs.look_sensitivity, 0.1..=5.0))),
        "invert_x" => drop(crate::theme::kit::checkbox(ui, &mut prefs.invert_x, "")),
        "invert_y" => drop(crate::theme::kit::checkbox(ui, &mut prefs.invert_y, "")),
        "freelook_keys" => {
            crate::theme::kit::selectable_value(ui, &mut prefs.freelook_keys, 0, "WASD");
            crate::theme::kit::selectable_value(ui, &mut prefs.freelook_keys, 1, "Arrows");
        }
        "show_hidden" => drop(crate::theme::kit::checkbox(ui, &mut prefs.show_hidden, "")),
        "new_file_dir" => drop(ui.add(crate::theme::kit::TextEdit::singleline(&mut prefs.new_file_dir).desired_width(220.0))),
        "autosave_minutes" => drop(ui.add(crate::theme::kit::DragValue::new(&mut prefs.autosave_minutes).range(0..=240))),
        "show_known_godot_messages" => drop(crate::theme::kit::checkbox(ui, &mut prefs.show_known_godot_messages, "")),
        "wrap_lines" => drop(crate::theme::kit::checkbox(ui, &mut prefs.wrap_lines, "")),
        "code_theme" => {
            for (i, name) in super::ide_ui::CODE_THEMES.iter().enumerate() {
                crate::theme::kit::selectable_value(ui, &mut prefs.code_theme, i as u8, *name);
            }
        }
        "spell_check" => drop(crate::theme::kit::checkbox(ui, &mut prefs.spell_check, "")),
        "undo_pause" => drop(ui.add(crate::theme::kit::DragValue::new(&mut prefs.undo_pause).speed(0.05).range(0.2..=5.0))),
        "external_on_open" => super::ide_pick::picker(ui, &mut prefs.external_editor, &mut prefs.external_on_open),
        "clear_output_each_run" => drop(crate::theme::kit::checkbox(ui, &mut prefs.clear_output_each_run, "")),
        "restore_scenes" => drop(crate::theme::kit::checkbox(ui, &mut prefs.restore_scenes, "")),
        _ => {}
    }
}

pub struct Ep {
    pub prefs: EditorPrefs,
    pub open: bool,
    pub cat: usize,
    pub query: String,
    pub doc_open: bool,
    pub doc_seen: bool,
    pub doc_front: bool,
    pub doc_query: String,
    pub doc_for_query: String,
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
            doc_seen: false,
            doc_front: false,
            doc_query: String::new(),
            doc_for_query: String::new(),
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
    let _ = crate::open_target::open_target(target);
}

pub fn report_text(version: &str, project: &str, status: &str, engine_ready: bool) -> String {
    format!(
        "Kiln {version}\nPlatform: {} {}\nProject: {project}\nEngine: {status} (ready: {engine_ready})\n\nWhat I did:\n\nWhat I expected:\n\nWhat happened instead:\n",
        std::env::consts::OS,
        std::env::consts::ARCH
    )
}

impl Engine {
    pub(super) fn menu_editor_more(&mut self, ui: &mut egui::Ui, _acts: &mut Vec<Act>) {
        ui.separator();
        let distraction: bool = self.xf.x.ep.saved_view.is_some();
        if crate::theme::kit::selectable_label(ui, distraction, "Distraction-free mode")
            .on_hover_text("Hides the bottom panels and fills the window with the view")
            .clicked()
        {
            self.toggle_distraction();
            ui.close();
        }
        if crate::theme::btn(ui, "Toggle fullscreen").clicked() {
            let now: bool = ui.ctx().input(|input| input.viewport().fullscreen.unwrap_or(false));
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Fullscreen(!now));
            ui.close();
        }
        if crate::theme::btn(ui, "Open editor data folder").on_hover_text("Where Kiln keeps its settings and layouts").clicked() {
            if let Some(dir) = crate::shell::data_dir(false) {
                let _ = std::fs::create_dir_all(&dir);
                open_path(&dir.to_string_lossy());
            }
            ui.close();
        }
        if crate::theme::btn(ui, "Reset editor settings").clicked() {
            self.xf.x.ep.prefs = EditorPrefs::default();
            self.save_prefs();
            ui.close();
        }
    }

    pub(super) fn menu_help_more(&mut self, ui: &mut egui::Ui, _acts: &mut Vec<Act>) {
        if ui.add(crate::theme::kit::Button::new("Reference: Ember, Kiln and Godot...").shortcut_text("F1")).clicked() {
            self.xf.x.ep.doc_open = true;
            ui.close();
        }
        if crate::theme::btn(ui, "Search help for the word under the cursor").clicked() {
            self.search_help_at_cursor();
            ui.close();
        }
        ui.separator();
        if crate::theme::btn(ui, "Online docs").on_hover_text("Opens the Godot manual in your browser").clicked() {
            open_path("https://docs.godotengine.org/en/stable/");
            ui.close();
        }
        if crate::theme::btn(ui, "Report a problem...").clicked() {
            self.xf.x.ep.report_open = true;
            ui.close();
        }
        if crate::theme::btn(ui, "About Kiln").clicked() {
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
                crate::ember::ide::word_at(&file.text, line, col)
                    .map(|found| (found.0, crate::ember::ide::doc_hit(&file.text, style, line, col, &self.db)))
            })
        } else {
            None
        };
        crate::ember::docs::warm();
        match found {
            Some((_, Some(crate::ember::ide::DocHit::Ref(target)))) => self.docs_open_at(target),
            Some((word, _)) => {
                self.xf.x.ep.doc_open = true;
                self.xf.x.ep.doc_query = word;
            }
            None => {
                self.xf.x.ep.doc_open = true;
            }
        }
    }

    pub(super) fn editor_prefs_windows(&mut self, ctx: &egui::Context) {
        if !self.xf.x.ep.loaded {
            self.xf.x.ep.loaded = true;
            if let Some(path) = prefs_file() {
                self.xf.x.ep.prefs = EditorPrefs::load_from(&path);
            }
        }
        if !self.playing && ctx.input(|input| input.key_pressed(egui::Key::F1)) {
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
        ctx.data_mut(|data| data.insert_temp(egui::Id::unique("ep_code_font"), prefs.code_font));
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
        let mut open: bool = !theme::pressed_outside_windows(ctx);
        let before: EditorPrefs = self.xf.x.ep.prefs.clone();
        let mut stage_keys: bool = false;
        egui::Window::new("Editor settings").open(&mut open).default_width(560.0).default_height(420.0).show(ctx, |ui| {
            theme::dialog_look(ui);
            ui.add(
                crate::theme::kit::TextEdit::singleline(&mut self.xf.x.ep.query).hint_text("Search settings").desired_width(f32::INFINITY),
            );
            ui.separator();
            let query: String = self.xf.x.ep.query.trim().to_lowercase();
            ui.horizontal_top(|ui| {
                if query.is_empty() {
                    ui.vertical(|ui| {
                        ui.set_width(120.0);
                        for (index, name) in CATS.iter().enumerate() {
                            crate::theme::kit::selectable_value(ui, &mut self.xf.x.ep.cat, index, *name);
                        }
                    });
                    ui.separator();
                }
                ui.vertical(|ui| {
                    let cat: usize = self.xf.x.ep.cat;
                    let mut shown: usize = 0;
                    egui::ScrollArea::vertical().id_salt("ep_rows").max_height((ui.available_height() - 36.0).max(160.0)).show(ui, |ui| {
                        for (page, name) in CATS.iter().enumerate() {
                            let rows: Vec<&(usize, &str, &str, &str)> = ITEMS
                                .iter()
                                .filter(|(item_cat, _, label, tip)| {
                                    *item_cat == page
                                        && if query.is_empty() {
                                            page == cat
                                        } else {
                                            label.to_lowercase().contains(&query)
                                                || tip.to_lowercase().contains(&query)
                                                || name.to_lowercase().contains(&query)
                                        }
                                })
                                .collect();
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
                    if (query.is_empty() && cat == SHORTCUTS_CATEGORY)
                        || (!query.is_empty() && ("shortcuts keys keyboard navigation".contains(&query) || shown == 0))
                    {
                        crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Keys and mouse navigation live in the stage settings.");
                        theme::grid("ep_keys").show(ui, |ui| {
                            for (action, label, _) in super::settings::ACTIONS {
                                theme::cell_label(ui, label);
                                ui.label(RichText::new(self.xf.x.settings.key_name(action)).monospace().color(theme::ACCENT));
                                ui.end_row();
                            }
                        });
                        if crate::theme::btn(ui, "Open keys and navigation").clicked() {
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

    fn report_windows(&mut self, ctx: &egui::Context) {
        if self.xf.x.ep.report_open {
            let project: String = self.project().map(|path| path.display().to_string()).unwrap_or_default();
            let mut text: String =
                report_text(env!("CARGO_PKG_VERSION"), &project, &self.status, self.host.as_ref().is_some_and(|host| host.is_ready()));
            let mut open: bool = !theme::pressed_outside_windows(ctx);
            egui::Window::new("Report a problem").open(&mut open).default_width(480.0).show(ctx, |ui| {
                theme::dialog_look(ui);
                crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Nothing is sent. Copy it into your report.");
                ui.add(
                    crate::theme::kit::TextEdit::multiline(&mut text)
                        .desired_rows(12)
                        .desired_width(f32::INFINITY)
                        .font(egui::TextStyle::Monospace),
                );
                if crate::theme::btn(ui, "Copy to clipboard").clicked() {
                    ctx.copy_text(text.clone());
                }
            });
            if !open {
                self.xf.x.ep.report_open = false;
            }
        }
        if self.xf.x.ep.about_open {
            let mut open: bool = true;
            egui::Window::new("About Kiln").open(&mut open).collapsible(false).show(ctx, |ui| {
                theme::dialog_look(ui);
                ui.label(
                    RichText::new(format!("Kiln {}", env!("CARGO_PKG_VERSION")))
                        .strong()
                        .size(crate::theme::text::HEADING)
                        .color(theme::ACCENT),
                );
                ui.label(format!("{} {}", std::env::consts::OS, std::env::consts::ARCH));
                ui.label(RichText::new(format!("Engine: {}", self.status)).color(theme::TEXT_MUTED));
            });
            if !open {
                self.xf.x.ep.about_open = false;
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/inspect/editor_prefs/tests.rs"]
mod tests;
