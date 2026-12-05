use super::kinds;
use super::settings::{ACTIONS, NavStyle};
use super::*;
use eframe::egui::RichText;

const GUIDE: &str = include_str!("../../../../docs/user/USER_GUIDE.md");

fn mouse_lines(style: NavStyle) -> [(&'static str, &'static str); 6] {
    match style {
        NavStyle::Unity => [
            ("Look and fly", "Hold the right mouse button, then W A S D, Q E, Shift for fast, wheel for speed"),
            ("Orbit", "Alt + left drag"),
            ("Pan", "Middle drag"),
            ("Zoom", "Wheel, or Alt + right drag"),
            ("Frame the selection", "F"),
            ("Pick", "Left click, drag a box to pick several"),
        ],
        NavStyle::Godot => [
            ("Look and fly", "Hold the right mouse button, then W A S D, Q E, Shift for fast, wheel for speed"),
            ("Orbit", "Middle drag, or Alt + left drag"),
            ("Pan", "Shift + middle drag"),
            ("Zoom", "Wheel, or Alt + right drag"),
            ("Frame the selection", "F"),
            ("Pick", "Left click, drag a box to pick several"),
        ],
        NavStyle::Blender => [
            ("Look and fly", "Hold the right mouse button, then W A S D, Q E, Shift for fast, wheel for speed"),
            ("Orbit", "Middle drag"),
            ("Pan", "Shift + middle drag"),
            ("Zoom", "Wheel, or Ctrl + middle drag"),
            ("Frame the selection", "F"),
            ("Pick", "Left click, drag a box to pick several"),
        ],
    }
}

impl Engine {
    pub(super) fn help_window(&mut self, ctx: &egui::Context) {
        if !self.xf.x.help_open {
            return;
        }
        let mut open: bool = !theme::pressed_outside_windows(ctx);
        egui::Window::new("Stage help").open(&mut open).default_width(560.0).default_height(520.0).show(ctx, |ui| {
            theme::dialog_look(ui);
            theme::segmented(
                ui,
                &mut self.xf.x.help_tab,
                &[
                    (0u8, "Controls", "Mouse and keys of the Stage"),
                    (1, "Nodes", "Every node you can add, with a line about each"),
                    (2, "Guide", "A short guide to the Stage"),
                ],
            );
            ui.add_space(6.0);
            match self.xf.x.help_tab {
                0 => {
                    theme::section(ui, &format!("Mouse ({})", self.xf.x.settings.style.name()));
                    egui::Grid::new("help_mouse").num_columns(2).spacing([16.0, 5.0]).show(ui, |ui| {
                        for (what, how) in mouse_lines(self.xf.x.settings.style) {
                            ui.label(what);
                            ui.label(RichText::new(how).color(theme::BONE2));
                            ui.end_row();
                        }
                    });
                    ui.add_space(8.0);
                    theme::section(ui, "Keys");
                    egui::Grid::new("help_keys").num_columns(2).spacing([16.0, 5.0]).show(ui, |ui| {
                        for (action, label, _) in ACTIONS {
                            ui.label(label);
                            crate::forge_ui::value(ui, &self.xf.x.settings.key_name(action), false);
                            ui.end_row();
                        }
                        for (label, keys) in [
                            ("New scene", "Ctrl+N"),
                            ("Content drawer (Library over the view)", "Ctrl+Space"),
                            ("Maximise the view", "Shift+Space"),
                            ("Search every command", "Ctrl+K"),
                            ("Copy, paste, duplicate", "Ctrl+C, Ctrl+V, Ctrl+D"),
                            ("Group", "Ctrl+G"),
                            ("Play, play this scene, stop", "F5, F6, F8 or Esc"),
                            ("Add a node under the selected one", "Ctrl+A"),
                            ("Place a scene under the selected node", "Ctrl+Shift+A"),
                            ("Cut, copy, paste", "Ctrl+X, Ctrl+C, Ctrl+V"),
                            ("Rename the selected node", "F2"),
                            ("Delete the selected node", "Delete"),
                            ("Save, save as, save all", "Ctrl+S, Ctrl+Shift+S, Ctrl+Alt+S"),
                            ("Undo, redo", "Ctrl+Z, Ctrl+Shift+Z or Ctrl+Y"),
                            ("Open a scene, quick open", "Ctrl+O, Ctrl+Shift+O"),
                            ("Close the scene tab, reopen it", "Ctrl+W, Ctrl+Shift+T"),
                            ("Next and previous scene tab", "Ctrl+Tab, Ctrl+Shift+Tab"),
                            ("Find, replace, find next, previous", "Ctrl+F, Ctrl+R, F3, Shift+F3"),
                            ("Go to line, comment, delete line", "Ctrl+L, Ctrl+/, Ctrl+Shift+K"),
                            ("Breakpoint, go to definition", "F9, F12"),
                            ("Step over, step into, step out", "F10, F11, Shift+F11"),
                        ] {
                            ui.label(label);
                            crate::forge_ui::value(ui, keys, false);
                            ui.end_row();
                        }
                    });
                    ui.add_space(6.0);
                    if theme::primary_button(ui, "", "Change these in the settings", "Opens Stage settings, Keys").clicked() {
                        self.xf.x.settings_open = true;
                    }
                }
                1 => {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.xf.x.help_query).hint_text("Search the nodes").desired_width(f32::INFINITY),
                    );
                    egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                        for known in kinds::search(&self.xf.x.help_query) {
                            ui.horizontal(|ui| {
                                crate::forge_ui::chip(ui, known.name, crate::forge_ui::Tone::Ember);
                                ui.add(egui::Label::new(RichText::new(known.blurb).color(theme::BONE2).size(12.0)).truncate());
                            });
                        }
                    });
                }
                _ => {
                    egui::ScrollArea::vertical().max_height(440.0).show(ui, |ui| {
                        for line in GUIDE.lines() {
                            if let Some(title) =
                                line.strip_prefix("# ").or_else(|| line.strip_prefix("## ")).or_else(|| line.strip_prefix("### "))
                            {
                                ui.add_space(6.0);
                                theme::section(ui, title);
                            } else if !line.trim().is_empty() {
                                ui.add(egui::Label::new(RichText::new(line).color(theme::BONE2).size(12.0)).wrap());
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
