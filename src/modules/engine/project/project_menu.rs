use super::*;

impl Engine {
    pub(super) fn menu_project_more(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let project = self.project();
        ui.separator();
        if crate::theme::btn(ui, "Code tools…").on_hover_text("Tasks, tests, script sizes and your own snippets").clicked() {
            self.xf.x.tools.open = true;
            ui.close();
        }
        if ui.add_enabled(project.is_some(), egui::Button::new("Open project folder")).on_disabled_hover_text("Open a game first").clicked()
        {
            if let Some(p) = &project {
                let opener = if cfg!(windows) {
                    "explorer"
                } else if cfg!(target_os = "macos") {
                    "open"
                } else {
                    "xdg-open"
                };
                let _ = crate::engine_command::engine_command(opener).arg(p).spawn();
            }
            ui.close();
        }
        if ui
            .add_enabled(project.is_some(), egui::Button::new("Reload project"))
            .on_disabled_hover_text("Open a game first")
            .on_hover_text("Restart the engine so it re-reads project.godot and every script")
            .clicked()
        {
            acts.push(Act::Restart);
            ui.close();
        }
        if crate::theme::btn(ui, "Plugins...").on_hover_text("Turn the plugins in this project on or off").clicked() {
            acts.push(Act::ProjectPage(projset::Sub::Plugins));
            ui.close();
        }
        if crate::theme::btn(ui, "Input Map...").clicked() {
            acts.push(Act::ProjectPage(projset::Sub::Input));
            ui.close();
        }
        ui.separator();
        ui.add_enabled(false, egui::Button::new("Version control: use Git Tracker"))
            .on_disabled_hover_text("This is a pointer: open Git Tracker, or the Changes tab in Forge");
    }
}
