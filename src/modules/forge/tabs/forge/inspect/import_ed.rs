use super::assets;
use super::*;
use crate::ui::window;
use eframe::egui::{RichText, vec2};

#[derive(Default)]
pub struct ImportEd {
    pub open: bool,
    pub res: String,
    pub file: PathBuf,
    pub text: String,
    pub msg: String,
}

fn nice(key: &str) -> String {
    let spaced: String = key.replace(['/', '_'], " ");
    let mut letters = spaced.chars();
    letters.next().map(|first| first.to_uppercase().collect::<String>() + letters.as_str()).unwrap_or_default()
}

impl Engine {
    pub(super) fn open_import_editor(&mut self, res: String) {
        let Some(project) = self.project() else { return };
        let source: PathBuf = project.join(res.trim_start_matches("res://"));
        let file: PathBuf = PathBuf::from(format!("{}.import", source.display()));
        match std::fs::read_to_string(&file) {
            Ok(text) => {
                self.xf.x.import_ed = ImportEd { open: true, res, file, text, msg: String::new() };
            }
            Err(error) => notify(
                Level::Warn,
                format!("There is no import file for this ({error}). Godot makes it the first time the project is imported."),
            ),
        }
    }

    pub(super) fn import_editor_window(&mut self, ctx: &egui::Context) {
        if !self.xf.x.import_ed.open {
            return;
        }
        let mut open: bool = true;
        let mut text: String = self.xf.x.import_ed.text.clone();
        let res: String = self.xf.x.import_ed.res.clone();
        let msg: String = self.xf.x.import_ed.msg.clone();
        let mut apply: bool = false;
        let mut default_wanted: bool = false;
        let importer: String = pcfg::get(&text, "remap/importer").map(|v| pcfg::unquote(&v)).unwrap_or_default();
        window::Window::new("Import settings").open(&mut open).default_size(vec2(520.0, 520.0)).show(ctx, |ui| {
            theme::dialog_look(ui);
            ui.label(RichText::new(&res).size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
            ui.label(RichText::new(format!("Importer: {importer}")).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY));
            let rows: Vec<(String, String)> = pcfg::section(&text, "params");
            if rows.is_empty() {
                ui.label("This file has no import settings.");
            }
            let source: PathBuf = PathBuf::from(res.trim_start_matches("res://"));
            let known: Vec<&assets::Param> = assets::params_for(&source).iter().chain(assets::advanced_for(&source)).collect();
            if assets::is_image(&source) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Preset").color(theme::TEXT_MUTED));
                    for (name, values) in assets::IMAGE_PRESETS {
                        if crate::theme::btn_any(ui, *name).clicked() {
                            for (key, value) in values.iter() {
                                text = pcfg::set(&text, &format!("params/{key}"), value);
                            }
                        }
                    }
                });
            }
            let mut groups: Vec<(String, Vec<(String, String)>)> = vec![];
            for (key, value) in rows {
                let group: String = key.split_once('/').map(|parts| nice(parts.0)).unwrap_or_else(|| "General".into());
                match groups.iter_mut().find(|entry| entry.0 == group) {
                    Some(entry) => entry.1.push((key, value)),
                    None => groups.push((group, vec![(key, value)])),
                }
            }
            egui::ScrollArea::vertical().max_height(380.0).auto_shrink([false, true]).show(ui, |ui| {
                for (group, entries) in groups {
                    egui::CollapsingHeader::new(RichText::new(&group).strong()).id_salt(("import_group", &group)).default_open(true).show(
                        ui,
                        |ui| {
                            for (key, value) in entries {
                                let param: Option<&&assets::Param> = known.iter().find(|param| param.key == key);
                                ui.horizontal(|ui| {
                                    let label: String = param
                                        .map(|p| p.label.to_string())
                                        .unwrap_or_else(|| nice(key.split_once('/').map(|parts| parts.1).unwrap_or(&key)));
                                    let tip: String = param.map(|p| format!("{}\n{key}", p.tip)).unwrap_or_else(|| key.clone());
                                    crate::forge_ui::left_label(ui, &label, 200.0, theme::ROW_H, theme::TEXT_SECONDARY).on_hover_text(tip);
                                    let name: String = format!("params/{key}");
                                    if let Some(assets::Kind::Choice(options)) = param.map(|p| &p.kind) {
                                        if let Ok(current) = value.parse::<usize>() {
                                            crate::theme::kit::ComboBox::from_id_salt(("import_choice", &key))
                                                .selected_text(options.get(current).copied().unwrap_or("Other"))
                                                .width(220.0)
                                                .show_ui(ui, |ui| {
                                                    for (index, option) in options.iter().enumerate() {
                                                        if crate::theme::kit::selectable_label(ui, index == current, *option).clicked() {
                                                            text = pcfg::set(&text, &name, &index.to_string());
                                                        }
                                                    }
                                                });
                                            return;
                                        }
                                    }
                                    if value == "true" || value == "false" {
                                        let mut on: bool = value == "true";
                                        if crate::theme::kit::checkbox(ui, &mut on, "").changed() {
                                            text = pcfg::set(&text, &name, &on.to_string());
                                        }
                                    } else if let Ok(whole) = value.parse::<i64>() {
                                        let mut number: i64 = whole;
                                        if ui.add(crate::theme::kit::DragValue::new(&mut number).speed(0.5)).changed() {
                                            text = pcfg::set(&text, &name, &number.to_string());
                                        }
                                    } else if let Ok(real) = value.parse::<f64>() {
                                        let mut number: f64 = real;
                                        if ui.add(crate::theme::kit::DragValue::new(&mut number).speed(0.01)).changed() {
                                            text = pcfg::set(&text, &name, &pcfg::fnum(number));
                                        }
                                    } else if value.starts_with('"') && !value.contains('\n') {
                                        let mut edited: String = pcfg::unquote(&value);
                                        if ui.add(crate::theme::kit::TextEdit::singleline(&mut edited).desired_width(200.0)).changed() {
                                            text = pcfg::set(&text, &name, &pcfg::quote(&edited));
                                        }
                                    } else {
                                        ui.label(
                                            RichText::new(value.replace('\n', " "))
                                                .monospace()
                                                .size(crate::theme::text::SMALL)
                                                .color(crate::theme::TEXT_MUTED),
                                        );
                                    }
                                });
                            }
                        },
                    );
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                if theme::primary_button(
                    ui,
                    "",
                    "Apply and reimport",
                    "Writes the settings to the .import file and lets Godot import the file again",
                )
                .clicked()
                {
                    apply = true;
                }
                if crate::theme::btn_any(ui, "Use for all new files of this type")
                    .on_hover_text("Saves these values as the project's import defaults")
                    .clicked()
                {
                    default_wanted = true;
                }
                if !msg.is_empty() {
                    ui.label(RichText::new(&msg).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY));
                }
            });
        });
        self.xf.x.import_ed.open = open;
        self.xf.x.import_ed.text = text.clone();
        if default_wanted {
            if let Some(project) = self.project() {
                let path: PathBuf = project.join(crate::project::godot::GAME_FILE);
                let entries: Vec<(String, String)> = pcfg::section(&text, "params");
                let result: std::io::Result<()> = std::fs::read_to_string(&path)
                    .and_then(|old| crate::util::files::save_file(&path, assets::write_importer_defaults(&old, &importer, &entries)));
                self.xf.x.import_ed.msg = match result {
                    Ok(()) => "Saved as the default for new files".into(),
                    Err(error) => format!("Could not save: {error}"),
                };
            }
        }
        if apply {
            let file: PathBuf = self.xf.x.import_ed.file.clone();
            match crate::util::files::save_file(&file, &text) {
                Ok(()) => {
                    self.xf.x.import_ed.msg = "Saved. Importing…".into();
                    if let (Some(bin), Some(project)) = (self.bin.clone(), self.project()) {
                        let name: String = res.rsplit('/').next().unwrap_or("file").to_string();
                        std::thread::spawn(move || {
                            let _working = crate::modules::working("Importing again");
                            match host::import_project(&bin, &project, true) {
                                Ok(()) => notify(Level::Success, format!("Imported {name} again")),
                                Err(error) => notify(Level::Error, format!("Could not import {name}: {error}")),
                            }
                        });
                    }
                }
                Err(error) => self.xf.x.import_ed.msg = format!("Could not save: {error}"),
            }
        }
    }
}
