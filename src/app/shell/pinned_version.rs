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

pub(super) fn old_kiln_exe(data: &std::path::Path, version: &str) -> PathBuf {
    data.join("versions").join(version).join(if cfg!(windows) { "kiln.exe" } else { "kiln" })
}

fn fetch_old_kiln(exe: &std::path::Path, version: &str) -> Result<(), String> {
    if exe.is_file() {
        return Ok(());
    }
    let asset = crate::suite::own_asset();
    let release: serde_json::Value = ureq::get(format!("https://api.github.com/repos/{}/releases/tags/v{version}", crate::update::REPO))
        .header("User-Agent", "kiln-updater")
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("Kiln {version} could not be found online ({e}). Are you connected?"))?
        .body_mut()
        .read_json()
        .map_err(|e| e.to_string())?;
    let url = release["assets"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["name"] == asset.as_str()))
        .and_then(|x| x["browser_download_url"].as_str())
        .ok_or(format!("Kiln {version} has no download for this computer"))?
        .to_string();
    let data = ureq::get(&url)
        .header("User-Agent", "kiln-updater")
        .call()
        .map_err(|e| format!("The download failed ({e})"))?
        .body_mut()
        .with_config()
        .limit(1 << 30)
        .read_to_vec()
        .map_err(|e| format!("The download failed ({e})"))?;
    if data.len() < 1 << 20 {
        return Err("The download is too small to be Kiln".into());
    }
    let folder = exe.parent().ok_or("No folder for the old Kiln")?;
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let part = exe.with_extension("part");
    std::fs::write(&part, &data).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }
    std::fs::rename(&part, exe).map_err(|e| e.to_string())
}

pub(super) fn run_old_kiln(data: &std::path::Path, version: &str, project: &crate::workspace::Project) -> Result<(), String> {
    let exe = old_kiln_exe(data, version);
    fetch_old_kiln(&exe, version)?;
    let own = exe.parent().ok_or("No folder for the old Kiln")?.join("data");
    std::fs::create_dir_all(&own).map_err(|e| e.to_string())?;
    let mut ws = crate::workspace::Workspace::load(&own);
    if !ws.projects.iter().any(|p| p.folder == project.folder) {
        ws.projects.push(project.clone());
    }
    ws.current = Some(project.folder.clone());
    ws.save(&own)?;
    std::process::Command::new(&exe).env("KILN_DATA_DIR", &own).spawn().map_err(|e| format!("Kiln {version} would not start ({e})"))?;
    Ok(())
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
            let mut run_old = false;
            let opening = self.projects_ui.old_kiln.is_some();
            if let Some(rx) = &self.projects_ui.old_kiln {
                match rx.try_recv() {
                    Ok(Ok(())) => {
                        notify(Level::Success, format!("Kiln {pinned} is opening this project. It was closed here so the two do not save over each other"));
                        self.projects_ui.old_kiln = None;
                        leave = true;
                    }
                    Ok(Err(e)) => {
                        notify(Level::Error, e);
                        self.projects_ui.old_kiln = None;
                    }
                    Err(_) => ctx.request_repaint_after(std::time::Duration::from_millis(200)),
                }
            }
            egui::Modal::new(egui::Id::new("kiln_project_version")).show(ctx, |ui| {
                theme::window_heat(ui);
                ui.set_width(520.0f32.min(ui.ctx().content_rect().width() - 60.0));
                ui.heading(format!("This project uses Kiln {pinned}"));
                ui.label(egui::RichText::new(format!("You are running Kiln {now}. Changing version in the middle of a project can break things.")).color(theme::WARN));
                ui.add_space(10.0);
                theme::enabled_group(ui, !busy && !opening, if opening { "Getting the older Kiln" } else { "Making the backup" }, |ui| {
                    save_copy = ui.add(theme::main_button(&format!("Back it up, then use {now}"))).clicked();
                    keep |= ui.button(format!("Use {now} without a backup")).clicked();
                    run_old = ui
                        .button(format!("Open it in Kiln {pinned}"))
                        .on_hover_text(format!("Kiln gets version {pinned} once, keeps it apart from this one, and opens the project there"))
                        .clicked();
                    get_old = ui.button(format!("Download page of Kiln {pinned}")).clicked();
                    leave |= ui.button("Close the project").clicked();
                });
                if busy || opening {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(if opening { format!("Getting Kiln {pinned}…") } else { "Making the backup…".to_string() });
                    });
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
            if run_old && let Some(data) = self.data_dir.clone() {
                let (tx, rx) = std::sync::mpsc::channel();
                self.projects_ui.old_kiln = Some(rx);
                let (version, wake, project) = (pinned.clone(), ctx.clone(), project.clone());
                std::thread::spawn(move || {
                    let _ = tx.send(run_old_kiln(&data, &version, &project));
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
