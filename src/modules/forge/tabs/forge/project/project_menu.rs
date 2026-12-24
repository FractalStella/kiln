use super::*;

impl Engine {
    pub(super) fn menu_project_more(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let project = self.project();
        ui.separator();
        // Game settings and Packages moved here from the bar's Settings button (user, 2026-12-21).
        if crate::ui::menu::item(ui, "gear", "Game settings…")
            .on_hover_text("Window, controls, graphics, sound, always loaded scripts and more")
            .clicked()
        {
            acts.push(Act::ProjectPage(projset::Sub::Game));
            ui.close();
        }
        if crate::ui::menu::item(ui, "box", "Packages…").on_hover_text("Add or remove the Kiln packages this game uses").clicked() {
            acts.push(Act::Packages);
            ui.close();
        }
        ui.separator();
        if crate::ui::menu::item_if(ui, project.is_some(), "open", "Open project folder")
            .on_disabled_hover_text("Open a game first")
            .clicked()
        {
            if let Some(p) = &project {
                let opener = if cfg!(windows) {
                    "explorer"
                } else if cfg!(target_os = "macos") {
                    "open"
                } else {
                    "xdg-open"
                };
                let _ = crate::quiet_command::quiet_command(opener).arg(p).spawn();
            }
            ui.close();
        }
        if crate::ui::menu::item_if(ui, project.is_some(), "refresh", "Reload project")
            .on_disabled_hover_text("Open a game first")
            .on_hover_text("Restart the engine so it re-reads game.kgame and every script")
            .clicked()
        {
            acts.push(Act::Restart);
            ui.close();
        }
    }
}
