use super::*;
use eframe::egui::{vec2, Rect};

#[derive(Default)]
pub(super) struct BarCmds {
    pub save: bool,
    pub switch: bool,
    pub restart: bool,
    pub layout: Option<String>,
    pub workspace: Option<usize>,
}

impl Engine {
    pub(super) fn menubar(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>, cmds: &mut BarCmds, compact: bool) {
        if compact {
            ui.menu_button("Menu", |ui| self.menus(ui, acts, cmds));
        } else {
            self.menus(ui, acts, cmds);
        }
    }

    fn menus(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>, cmds: &mut BarCmds) {
        let project: PathBuf = self.project().unwrap_or_default();
        let (dirty, can_undo, can_redo, has_scene) = self.scene.as_ref().map_or((false, false, false, false), |scene| (scene.dirty, scene.can_undo, scene.can_redo, true));
        let history: Vec<String> = self.xf.x.history.clone();
        let layout_now: docking::Layout = self.xf.x.layout.clone();
        let layouts_now: std::collections::BTreeMap<String, docking::Layout> = self.xf.x.layouts.clone();
        ui.menu_button("File", |ui| {
            ui.menu_button("New scene", |ui| library::new_scene_menu(ui, &project, acts));
            if ui.add_enabled(has_scene && dirty, egui::Button::new("Save").shortcut_text("Ctrl+S")).clicked() {
                cmds.save = true;
                ui.close();
            }
            if ui.add_enabled(has_scene, egui::Button::new("Export as MeshLibrary")).on_hover_text("Turns each MeshInstance3D child of this scene (with its collision) into a tile in a .meshlib file next to the scene, for GridMap").clicked() {
                acts.push(Act::MeshLibrary);
                ui.close();
            }
            if ui.button("Find and replace in the project…").on_hover_text("Search every script, scene and text file; replace across all of them").clicked() {
                acts.push(Act::FindReplace);
                ui.close();
            }
            if ui.button(if crate::workspace::hosted() { "Games in this project..." } else { "Switch project..." }).on_hover_text(if crate::workspace::hosted() { "Switch Kiln projects from the Project menu on the Kiln home" } else { "Open, create or switch to another project" }).clicked() {
                cmds.switch = true;
                ui.close();
            }
            self.menu_scene_more(ui, acts);
        });
        ui.menu_button("Edit", |ui| {
            let undo_ok: bool = self.can_undo_any(); let redo_ok: bool = self.can_redo_any();
            let (undo_name, redo_name) = (self.undo_label(), self.redo_label());
            if ui.add_enabled(undo_ok, egui::Button::new(if undo_name.is_empty() { "Undo".to_string() } else { format!("Undo {undo_name}") }).shortcut_text("Ctrl+Z")).on_hover_text("Undoes the last thing you did, whether it was a scene edit, a saved script or a file you moved, renamed or deleted").clicked() {
                acts.push(Act::UndoAny);
                ui.close();
            }
            if ui.add_enabled(redo_ok, egui::Button::new(if redo_name.is_empty() { "Redo".to_string() } else { format!("Redo {redo_name}") }).shortcut_text("Ctrl+Shift+Z")).clicked() {
                acts.push(Act::RedoAny);
                ui.close();
            }
            ui.menu_button("History", |ui| {
                let rows = self.history_rows();
                if rows.is_empty() {
                    ui.label("Nothing to undo yet");
                }
                for (index, (_, name)) in rows.iter().enumerate().take(30) {
                    if ui.button(format!("{}   {}", index + 1, name)).on_hover_text("Undo this and everything after it").clicked() {
                        for _ in 0..=index {
                            acts.push(Act::UndoAny);
                        }
                        ui.close();
                    }
                }
            });
            self.menu_edit_more(ui, acts);
            ui.separator();
            if let Some(chosen) = docking::layout_menu(ui, &layout_now, &layouts_now) {
                cmds.layout = Some(chosen);
            }
        });
        ui.menu_button("Project", |ui| {
            if ui.button("Project settings...").on_hover_text("Name, icon, splash screen, window, physics, rendering, input, autoloads and more").clicked() {
                cmds.workspace = Some(docking::WORKSPACE_PROJECT);
                ui.close();
            }
            if ui.button("Export...").on_hover_text("Build the game for each platform").clicked() {
                cmds.workspace = Some(docking::WORKSPACE_SHIP);
                ui.close();
            }
            self.menu_project_more(ui, acts);
        });
        ui.menu_button("Debug", |ui| {
            if ui.button("Restart the engine").on_hover_text("Reloads every script and autoload").clicked() {
                cmds.restart = true;
                ui.close();
            }
            self.menu_debug_more(ui, acts);
        });
        ui.menu_button("Editor", |ui| {
            if ui.button("Editor settings...").clicked() {
                self.xf.x.ep.open = true;
                ui.close();
            }
            if ui.selectable_label(self.show_bottom, "Bottom panels").on_hover_text("Output, Animation and Debugger").clicked() {
                self.show_bottom = !self.show_bottom;
            }
            self.menu_editor_more(ui, acts);
        });
        ui.menu_button("Help", |ui| {
            if ui.button("Help and shortcuts...").clicked() {
                cmds.layout = Some("help".into());
                ui.close();
            }
            self.menu_help_more(ui, acts);
        });
    }

    pub(super) fn transport(&mut self, ui: &mut egui::Ui, ready: bool, cmds: &mut Transport) {
        ui.add_enabled_ui(ready, |ui| {
            if self.playing {
                if theme::primary_button(ui, "", "Stop", "Stop the game (Esc)").clicked() {
                    cmds.stop = true;
                }
                if theme::quiet_button(ui, "Step", "Run one frame  F8").clicked() {
                    cmds.step = true;
                }
                if theme::quiet_button(ui, if self.xf.paused_game { "Resume" } else { "Pause" }, "Freeze the game  F7").clicked() {
                    cmds.pause = true;
                }
            } else {
                if theme::primary_button(ui, "", "Play", "Run the project's main scene (F5)").clicked() {
                    cmds.play = true;
                }
                if theme::quiet_button(ui, "Play scene", "Run the open scene (F6)").clicked() {
                    cmds.play_scene = true;
                }
            }
        });
    }

    pub(super) fn centred(&self, row: Rect, width: f32) -> Rect {
        Rect::from_center_size(row.center(), vec2(width, row.height()))
    }
}

#[derive(Default)]
pub(super) struct Transport {
    pub stop: bool,
    pub step: bool,
    pub pause: bool,
    pub play: bool,
    pub play_scene: bool,
}
