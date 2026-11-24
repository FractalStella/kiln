use super::kinds;
use super::settings::{NavStyle, ACTIONS};
use super::*;
use eframe::egui::RichText;

const GUIDE: &str = include_str!("../../../docs/USER_GUIDE.md");

fn mouse_lines(style: NavStyle) -> [(&'static str, &'static str); 6] {
    match style {
        NavStyle::Unity => [("Look and fly", "Hold the right mouse button, then W A S D, Q E, Shift for fast, wheel for speed"), ("Orbit", "Alt + left drag"), ("Pan", "Middle drag"), ("Zoom", "Wheel, or Alt + right drag"), ("Frame the selection", "F"), ("Pick", "Left click, drag a box to pick several")],
        NavStyle::Godot => [("Look and fly", "Hold the right mouse button, then W A S D, Q E, Shift for fast, wheel for speed"), ("Orbit", "Middle drag, or Alt + left drag"), ("Pan", "Shift + middle drag"), ("Zoom", "Wheel, or Alt + right drag"), ("Frame the selection", "F"), ("Pick", "Left click, drag a box to pick several")],
        NavStyle::Blender => [("Look and fly", "Hold the right mouse button, then W A S D, Q E, Shift for fast, wheel for speed"), ("Orbit", "Middle drag"), ("Pan", "Shift + middle drag"), ("Zoom", "Wheel, or Ctrl + middle drag"), ("Frame the selection", "F"), ("Pick", "Left click, drag a box to pick several")],
    }
}

impl Engine {
    pub(super) fn help_window(&mut self, ctx: &egui::Context) {
        if !self.xf.x.help_open {
            return;
        }
        let mut open: bool = true;
        egui::Window::new("Stage help").open(&mut open).default_width(560.0).default_height(520.0).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.xf.x.help_tab, 0, "Controls");
                ui.selectable_value(&mut self.xf.x.help_tab, 1, "Parts");
                ui.selectable_value(&mut self.xf.x.help_tab, 2, "Guide");
            });
            ui.separator();
            match self.xf.x.help_tab {
                0 => {
                    ui.label(RichText::new(format!("Mouse ({})", self.xf.x.settings.style.name())).strong().color(theme::EMBER_HI));
                    egui::Grid::new("help_mouse").num_columns(2).spacing([16.0, 5.0]).show(ui, |ui| {
                        for (what, how) in mouse_lines(self.xf.x.settings.style) {
                            ui.label(what);
                            ui.label(RichText::new(how).color(theme::BONE2));
                            ui.end_row();
                        }
                    });
                    ui.add_space(8.0);
                    ui.label(RichText::new("Keys").strong().color(theme::EMBER_HI));
                    egui::Grid::new("help_keys").num_columns(2).spacing([16.0, 5.0]).show(ui, |ui| {
                        for (action, label, _) in ACTIONS {
                            ui.label(label);
                            ui.label(RichText::new(self.xf.x.settings.key_name(action)).monospace().color(theme::BONE2));
                            ui.end_row();
                        }
                        for (label, keys) in [("New scene", "Ctrl+N"), ("Content drawer (Library over the view)", "Ctrl+Space"), ("Maximise the view", "Shift+Space"), ("Search every command", "Ctrl+K"), ("Copy, paste, duplicate", "Ctrl+C, Ctrl+V, Ctrl+D"), ("Group", "Ctrl+G"), ("Play, play this scene, stop", "F5, F6, Esc")] {
                            ui.label(label);
                            ui.label(RichText::new(keys).monospace().color(theme::BONE2));
                            ui.end_row();
                        }
                    });
                    ui.add_space(6.0);
                    if ui.button("Change these in the settings").clicked() {
                        self.xf.x.settings_open = true;
                    }
                }
                1 => {
                    ui.add(egui::TextEdit::singleline(&mut self.xf.x.help_query).hint_text("Search the parts").desired_width(f32::INFINITY));
                    egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                        for known in kinds::search(&self.xf.x.help_query) {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(known.name).strong().color(theme::BONE));
                                ui.label(RichText::new(known.blurb).color(theme::BONE3));
                            });
                        }
                    });
                }
                _ => {
                    egui::ScrollArea::vertical().max_height(440.0).show(ui, |ui| {
                        for line in GUIDE.lines() {
                            if let Some(title) = line.strip_prefix("# ").or_else(|| line.strip_prefix("## ")).or_else(|| line.strip_prefix("### ")) {
                                ui.add_space(6.0);
                                ui.label(RichText::new(title).strong().size(14.0).color(theme::EMBER_HI));
                            } else if !line.trim().is_empty() {
                                ui.label(RichText::new(line).color(theme::BONE2).size(12.0));
                            }
                        }
                    });
                }
            }
        });
        if !open {
            self.xf.x.help_open = false;
        }
    }
}
