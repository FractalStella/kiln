use super::*;

const RELEASES: &str = "https://github.com/FractalStella/kiln-releases/releases/tag/v";

fn copy_tree(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        if matches!(name.to_str(), Some(".godot" | "builds" | "target" | "node_modules")) {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_tree(&entry.path(), &to.join(&name))?;
        } else if kind.is_file() {
            std::fs::copy(entry.path(), to.join(&name))?;
        }
    }
    Ok(())
}

pub(super) fn backup(folder: &std::path::Path, version: &str) -> Result<PathBuf, String> {
    let name = folder.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or("That folder has no name")?;
    let parent = folder.parent().ok_or("That folder cannot be copied")?;
    let to = (1..100)
        .map(|n| parent.join(format!("{name} (backup, Kiln {version}){}", if n == 1 { String::new() } else { format!(" {n}") })))
        .find(|p| !p.exists())
        .ok_or("There are too many backups already")?;
    copy_tree(folder, &to).map_err(|e| format!("The backup failed: {e}"))?;
    Ok(to)
}

impl Shell {
    pub(super) fn version_window(&mut self, ctx: &egui::Context) {
        let Some(folder) = self.ws.current.clone() else { return };
        let Some(project) = self.ws.active().cloned() else { return };
        let pinned = project.about.kiln_version.clone();
        let now = crate::update::VERSION;
        if pinned == now || self.data_dir.is_none() || cfg!(test) {
            return;
        }
        let mut keep = pinned.is_empty();
        if let Some(rx) = &self.projects_ui.backing_up {
            match rx.try_recv() {
                Ok(Ok(to)) => {
                    notify(Level::Success, format!("Backup made: {}", to.display()));
                    self.projects_ui.backing_up = None;
                    keep = true;
                }
                Ok(Err(e)) => {
                    notify(Level::Error, e);
                    self.projects_ui.backing_up = None;
                }
                Err(_) => ctx.request_repaint_after(std::time::Duration::from_millis(200)),
            }
        }
        if !keep {
            let busy = self.projects_ui.backing_up.is_some();
            let (mut save_copy, mut get_old, mut leave) = (false, false, false);
            egui::Modal::new(egui::Id::new("kiln_project_version")).show(ctx, |ui| {
                theme::window_heat(ui);
                ui.set_width(520.0f32.min(ui.ctx().content_rect().width() - 60.0));
                ui.heading(format!("This project uses Kiln {pinned}"));
                ui.label(egui::RichText::new(format!("You are running Kiln {now}. Changing version in the middle of a project can break things.")).color(theme::WARN));
                ui.add_space(10.0);
                theme::enabled_group(ui, !busy, "Making the backup", |ui| {
                    save_copy = ui.add(theme::main_button(&format!("Back it up, then use {now}"))).clicked();
                    keep |= ui.button(format!("Use {now} without a backup")).clicked();
                    get_old = ui.button(format!("Download Kiln {pinned}")).on_hover_text("Opens its download page").clicked();
                    leave = ui.button("Close the project").clicked();
                });
                if busy {
                    ui.spinner();
                }
            });
            if save_copy {
                let (tx, rx) = std::sync::mpsc::channel();
                self.projects_ui.backing_up = Some(rx);
                let (from, version, wake) = (folder.clone(), pinned.clone(), ctx.clone());
                std::thread::spawn(move || {
                    let _ = tx.send(backup(&from, &version));
                    wake.request_repaint();
                });
            }
            if get_old {
                let _ = crate::open_target::open_target(&format!("{RELEASES}{pinned}"));
            }
            if leave {
                self.request(Act::Project(None), ctx);
            }
        }
        if keep {
            let mut about = project.about;
            about.kiln_version = now.to_string();
            if let Err(e) = self.ws.write_about(&folder, &about) {
                notify(Level::Warn, e);
            }
            if let Some(p) = self.ws.find_mut(&folder) {
                p.about = about;
            }
            self.save_workspace();
        }
    }
}
