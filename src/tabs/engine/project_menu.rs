use super::*;

impl Engine {
    pub(super) fn menu_project_more(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let project = self.project();
        ui.separator();
        if ui.add_enabled(project.is_some(), egui::Button::new("Open project folder")).clicked() {
            if let Some(p) = &project {
                let opener = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
                let _ = std::process::Command::new(opener).arg(p).spawn();
            }
            ui.close();
        }
        if ui.add_enabled(project.is_some(), egui::Button::new("Reload project")).on_hover_text("Restart the engine so it re-reads project.godot and every script").clicked() {
            acts.push(Act::Restart);
            ui.close();
        }
        if ui.button("Plugins...").on_hover_text("Turn the plugins in this project on or off").clicked() {
            acts.push(Act::ProjectPage(projset::Sub::Plugins));
            ui.close();
        }
        if ui.button("Input Map...").clicked() {
            acts.push(Act::ProjectPage(projset::Sub::Input));
            ui.close();
        }
        ui.separator();
        ui.add_enabled(false, egui::Button::new("Version control: use Git in the Projects module"));
    }
}
