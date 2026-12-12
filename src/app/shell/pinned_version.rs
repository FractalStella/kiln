use super::*;
use anyhow::Context as _;

const RELEASES: &str = "https://github.com/FractalStella/kiln-releases/releases/tag/v";
const PREVIEW_PAGE: &str = "https://kiln.genofrac.com/index.html#preview";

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

/// A big coloured choice: icon, bold title and one quiet line.
fn choice(ui: &mut egui::Ui, glyph_id: &str, tint: egui::Color32, title: &str, sub: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 50.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), title));
    let p = ui.painter();
    let on = ui.is_enabled();
    p.rect_filled(rect, 8.0, if resp.hovered() && on { theme::a(tint, 34) } else { theme::a(tint, 16) });
    p.rect_stroke(rect, 8.0, egui::Stroke::new(1.0, theme::a(tint, if on { 110 } else { 40 })), egui::StrokeKind::Inside);
    p.rect_filled(egui::Rect::from_min_size(rect.min + egui::vec2(0.0, 6.0), egui::vec2(4.0, rect.height() - 12.0)), 2.0, tint);
    theme::glyph(p, glyph_id, egui::pos2(rect.left() + 28.0, rect.center().y), if on { tint } else { theme::a(tint, 80) });
    p.text(
        egui::pos2(rect.left() + 50.0, rect.center().y - 9.0),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::new(crate::theme::text::BODY, theme::semibold()),
        theme::TEXT,
    );
    p.text(
        egui::pos2(rect.left() + 50.0, rect.center().y + 9.0),
        egui::Align2::LEFT_CENTER,
        sub,
        egui::FontId::proportional(crate::theme::text::BODY),
        theme::TEXT_MUTED,
    );
    resp
}

pub(super) fn backup(folder: &std::path::Path, version: &str) -> anyhow::Result<PathBuf> {
    let name = folder.file_name().map(|n| n.to_string_lossy().into_owned()).context("That folder has no name")?;
    let parent = folder.parent().context("That folder cannot be copied")?;
    let to = (1..100)
        .map(|n| parent.join(format!("{name} (backup, Kiln {version}){}", if n == 1 { String::new() } else { format!(" {n}") })))
        .find(|p| !p.exists())
        .context("There are too many backups already")?;
    copy_tree(folder, &to).map_err(|e| anyhow::anyhow!("The backup failed: {e}"))?;
    Ok(to)
}

pub(super) fn old_kiln_exe(data: &std::path::Path, version: &str) -> PathBuf {
    data.join("versions").join(version).join(if cfg!(windows) { "kiln.exe" } else { "kiln" })
}

fn stable_kiln_url(version: &str, asset: &str) -> anyhow::Result<String> {
    let release: serde_json::Value = ureq::get(format!("https://api.github.com/repos/{}/releases/tags/v{version}", crate::update::REPO))
        .header("User-Agent", "kiln-updater")
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| anyhow::anyhow!("Kiln {version} could not be found online ({e}). Are you connected?"))?
        .body_mut()
        .read_json()?;
    Ok(release["assets"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["name"] == asset))
        .and_then(|x| x["browser_download_url"].as_str())
        .with_context(|| format!("Kiln {version} has no download for this computer"))?
        .to_string())
}

fn fetch_old_kiln(exe: &std::path::Path, version: &str) -> anyhow::Result<()> {
    if exe.is_file() {
        return Ok(());
    }
    let asset = crate::suite::own_asset();
    let url =
        if crate::update::is_preview(version) { crate::update::preview_file(version, &asset) } else { stable_kiln_url(version, &asset)? };
    let data = ureq::get(&url)
        .header("User-Agent", "kiln-updater")
        .call()
        .map_err(|e| anyhow::anyhow!("The download failed ({e})"))?
        .body_mut()
        .with_config()
        .limit(1 << 30)
        .read_to_vec()
        .map_err(|e| anyhow::anyhow!("The download failed ({e})"))?;
    if data.len() < 1 << 20 {
        return Err(anyhow::anyhow!("The download is too small to be Kiln"));
    }
    let folder = exe.parent().context("No folder for the old Kiln")?;
    std::fs::create_dir_all(folder)?;
    let part = exe.with_extension("part");
    std::fs::write(&part, &data)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o755))?;
    }
    std::fs::rename(&part, exe).map_err(anyhow::Error::from)
}

pub(super) fn run_old_kiln(data: &std::path::Path, version: &str, project: &crate::workspace::Project) -> anyhow::Result<()> {
    let exe = old_kiln_exe(data, version);
    fetch_old_kiln(&exe, version)?;
    let own = exe.parent().context("No folder for the old Kiln")?.join("data");
    std::fs::create_dir_all(&own)?;
    let mut ws = crate::workspace::Workspace::load(&own);
    if !ws.projects.iter().any(|p| p.folder == project.folder) {
        ws.projects.push(project.clone());
    }
    ws.current = Some(project.folder.clone());
    ws.save(&own)?;
    crate::quiet_command::quiet_command(&exe)
        .env("KILN_DATA_DIR", &own)
        .spawn()
        .map_err(|e| anyhow::anyhow!("Kiln {version} would not start ({e})"))?;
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
                    notify(Level::Error, format!("{e:#}"));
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
                        notify(
                            Level::Success,
                            format!("Kiln {pinned} is opening this project. It was closed here so the two do not save over each other"),
                        );
                        self.projects_ui.old_kiln = None;
                        leave = true;
                    }
                    Ok(Err(e)) => {
                        notify(Level::Error, format!("{e:#}"));
                        self.projects_ui.old_kiln = None;
                    }
                    Err(_) => ctx.request_repaint_after(std::time::Duration::from_millis(200)),
                }
            }
            egui::Modal::new(egui::Id::unique("kiln_project_version")).show(ctx, |ui| {
                theme::window_heat(ui);
                ui.set_width(520.0f32.min(ui.ctx().content_rect().width() - 60.0));
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::hover());
                    ui.painter().circle_filled(r.center(), 17.0, theme::a(theme::WARNING, 36));
                    theme::glyph(ui.painter(), "help", r.center(), theme::WARNING);
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(format!("This project was last saved in Kiln {pinned}"))
                                .size(crate::theme::text::HEADING)
                                .strong()
                                .color(theme::TEXT),
                        );
                        ui.label(
                            egui::RichText::new(format!("You are running Kiln {now}. Opening it here can change it so Kiln {pinned} may no longer read it."))
                                .size(crate::theme::text::BODY)
                                .color(theme::WARNING),
                        );
                    });
                });
                ui.add_space(10.0);
                let green = crate::theme::GROUP_4;
                let blue = crate::theme::GROUP_6;
                theme::enabled_group(ui, !busy && !opening, if opening { "Getting the older Kiln" } else { "Making the backup" }, |ui| {
                    save_copy = choice(
                        ui,
                        "export",
                        green,
                        "Back up, then open here",
                        &format!("Recommended. Saves a copy next to the project, then opens it in Kiln {now}"),
                    )
                    .clicked();
                    run_old = choice(
                        ui,
                        "open",
                        blue,
                        &format!("Open in Kiln {pinned}"),
                        "Downloads that version once and runs it on its own, apart from this one",
                    )
                    .clicked();
                    keep |= choice(ui, "play", theme::WARNING, "Open here without a backup", "Fastest, but you cannot go back")
                        .clicked();
                    leave |= choice(ui, "close", theme::DANGER, "Don't open it", "Closes the project and changes nothing").clicked();
                });
                ui.horizontal(|ui| {
                    if theme::quiet_button(ui, "See all Kiln versions", "Opens the download page").clicked() {
                        get_old = true;
                    }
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
                let _ = crate::open_target::open_target(&if crate::update::is_preview(&pinned) {
                    PREVIEW_PAGE.to_string()
                } else {
                    format!("{RELEASES}{pinned}")
                });
            }
            if leave {
                self.request(Act::Project(None), ctx);
            }
        }
        if keep {
            let mut about = project.about;
            about.kiln_version = now.to_string();
            if let Err(e) = self.ws.write_about(&folder, &about) {
                notify(Level::Warn, format!("{e:#}"));
            }
            if let Some(p) = self.ws.find_mut(&folder) {
                p.about = about;
            }
            self.save_workspace();
        }
    }
}
