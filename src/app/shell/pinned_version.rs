use super::*;
use crate::ui::window;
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

/// One of the dialog's two main buttons: icon and label centred, filled for the recommended one.
fn big(ui: &mut egui::Ui, glyph_id: &str, tint: egui::Color32, filled: bool, label: &str, width: f32, on: bool) -> egui::Response {
    let sense = if on { egui::Sense::click() } else { egui::Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 44.0), sense);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, label));
    let p = ui.painter();
    let hot = resp.hovered() && on;
    let fill = match (filled, on) {
        (true, true) => {
            if hot {
                tint
            } else {
                theme::a(tint, 220)
            }
        }
        (true, false) => theme::a(tint, 70),
        (false, _) => theme::a(tint, if hot { 34 } else { 16 }),
    };
    p.rect_filled(rect, 8.0, fill);
    if !filled {
        p.rect_stroke(
            rect,
            8.0,
            egui::Stroke::new(1.0, if on { theme::SEPARATOR } else { theme::a(theme::SEPARATOR, 90) }),
            egui::StrokeKind::Inside,
        );
    }
    let ink = if filled { theme::BACKGROUND } else { theme::TEXT };
    let font = egui::FontId::new(crate::theme::text::BODY, theme::semibold());
    let gal = p.layout_no_wrap(label.to_string(), font, ink);
    let left = rect.center().x - (gal.size().x + 26.0) / 2.0;
    theme::glyph(p, glyph_id, egui::pos2(left + 9.0, rect.center().y), if filled { ink } else { tint });
    p.galley(egui::pos2(left + 26.0, rect.center().y - gal.size().y / 2.0), gal, ink);
    if on { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp }
}

/// A quiet choice under the main buttons: small icon in its colour, then the label.
fn link(ui: &mut egui::Ui, glyph_id: &str, tint: egui::Color32, label: &str) -> egui::Response {
    let on = ui.is_enabled();
    let font = egui::FontId::proportional(crate::theme::text::BODY);
    let gal = ui.painter().layout_no_wrap(label.to_string(), font, if on { tint } else { theme::a(tint, 90) });
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(gal.size().x + 22.0, 28.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, on, label));
    let p = ui.painter();
    if resp.hovered() && on {
        p.rect_filled(rect, 6.0, theme::a(tint, 20));
    }
    theme::glyph(p, glyph_id, egui::pos2(rect.left() + 8.0, rect.center().y), if on { tint } else { theme::a(tint, 90) });
    p.galley(egui::pos2(rect.left() + 20.0, rect.center().y - gal.size().y / 2.0), gal, tint);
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

/// A download of an older Kiln that the dialog shows and can stop.
#[derive(Default)]
pub(super) struct Fetch {
    pub stop: std::sync::atomic::AtomicBool,
    pub got: std::sync::atomic::AtomicU64,
    pub total: std::sync::atomic::AtomicU64,
}

pub(super) struct OldKilnJob {
    pub rx: std::sync::mpsc::Receiver<anyhow::Result<()>>,
    pub fetch: std::sync::Arc<Fetch>,
}

const STOPPED: &str = "The download was stopped";

fn fetch_old_kiln(exe: &std::path::Path, version: &str, fetch: &Fetch) -> anyhow::Result<()> {
    use std::io::{Read as _, Write as _};
    use std::sync::atomic::Ordering::Relaxed;
    if exe.is_file() {
        return Ok(());
    }
    let asset = crate::suite::own_asset();
    let url =
        if crate::update::is_preview(version) { crate::update::preview_file(version, &asset) } else { stable_kiln_url(version, &asset)? };
    if fetch.stop.load(Relaxed) {
        anyhow::bail!(STOPPED);
    }
    let mut resp = ureq::get(&url).header("User-Agent", "kiln-updater").call().map_err(|e| anyhow::anyhow!("The download failed ({e})"))?;
    let total = resp.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok()).unwrap_or(0);
    fetch.total.store(total, Relaxed);
    let folder = exe.parent().context("No folder for the old Kiln")?;
    std::fs::create_dir_all(folder)?;
    // Each download has its own part file: a cancelled one may still be finishing while the next starts.
    let started = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let part = exe.with_extension(format!("{started}.part"));
    let copied = (|| -> anyhow::Result<u64> {
        let mut reader = resp.body_mut().with_config().limit(1 << 30).reader();
        let mut out = std::io::BufWriter::new(std::fs::File::create(&part)?);
        let mut buf = vec![0u8; 1 << 16];
        let mut got = 0u64;
        loop {
            if fetch.stop.load(Relaxed) {
                anyhow::bail!(STOPPED);
            }
            let n = reader.read(&mut buf).map_err(|e| anyhow::anyhow!("The download failed ({e})"))?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n])?;
            got += n as u64;
            fetch.got.store(got, Relaxed);
        }
        out.flush()?;
        Ok(got)
    })();
    let got = match copied {
        Ok(got) => got,
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            return Err(e);
        }
    };
    if got < 1 << 20 {
        let _ = std::fs::remove_file(&part);
        anyhow::bail!("The download is too small to be Kiln");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o755))?;
    }
    std::fs::rename(&part, exe).map_err(anyhow::Error::from)
}

pub(super) fn run_old_kiln(
    data: &std::path::Path,
    version: &str,
    project: &crate::workspace::Project,
    fetch: &Fetch,
) -> anyhow::Result<()> {
    let exe = old_kiln_exe(data, version);
    fetch_old_kiln(&exe, version, fetch)?;
    if fetch.stop.load(std::sync::atomic::Ordering::Relaxed) {
        anyhow::bail!(STOPPED);
    }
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

/// Whether a project was last saved by a Kiln that may read it differently, so opening it asks first: another breaking
/// line, another beta (betas of one version can break each other), or a newer patch (this Kiln may drop what it added).
/// An older patch of the same stable line opens it silently and only takes over the stamp.
pub(super) fn asks_first(project: &crate::workspace::Project) -> bool {
    use crate::update::{VERSION, is_preview, newer, same_line};
    let pinned = project.about.kiln_version.as_str();
    !pinned.is_empty()
        && pinned != VERSION
        && (!same_line(pinned, VERSION) || is_preview(pinned) || is_preview(VERSION) || newer(pinned, VERSION))
}

fn megabytes(bytes: u64) -> String {
    format!("{:.0}", bytes as f64 / 1_000_000.0)
}

impl Shell {
    pub(super) fn version_window(&mut self, ctx: &egui::Context) {
        use std::sync::atomic::Ordering::Relaxed;
        let Some(folder) = self.ws.current.clone() else { return };
        let Some(project) = self.ws.active().cloned() else { return };
        let pinned = project.about.kiln_version.clone();
        let now = crate::update::VERSION;
        let asks = asks_first(&project);
        let stamp_only = !asks && pinned != now;
        #[cfg(test)]
        let quiet = !self.ask_pinned_in_test;
        #[cfg(not(test))]
        let quiet = false;
        if !(asks || stamp_only) || self.data_dir.is_none() || quiet {
            return;
        }
        let mut keep = stamp_only;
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
            let (mut run_old, mut stop) = (false, false);
            if let Some(job) = &self.projects_ui.old_kiln {
                match job.rx.try_recv() {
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
            let fetch = self.projects_ui.old_kiln.as_ref().map(|j| j.fetch.clone());
            let older = crate::update::newer(now, &pinned);
            let green = crate::theme::GROUP_4;
            let blue = crate::theme::GROUP_6;
            window::Modal::new(egui::Id::unique("kiln_project_version")).room(theme::ROW_H).show(ctx, |ui| {
                theme::window_heat(ui);
                ui.set_width(520.0f32.min(ui.ctx().content_rect().width() - 60.0));
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::hover());
                    theme::glyph(ui.painter(), if older { "up" } else { "down" }, r.center(), theme::WARNING);
                    ui.vertical(|ui| {
                        let title = if older { "This project comes from an older Kiln" } else { "This project comes from a newer Kiln" };
                        ui.label(egui::RichText::new(title).size(crate::theme::text::HEADING).strong().color(theme::TEXT));
                        ui.horizontal(|ui| {
                            let tag = |ui: &mut egui::Ui, what: &str, v: &str| {
                                egui::Frame::new()
                                    .stroke(egui::Stroke::new(1.0, theme::SEPARATOR))
                                    .corner_radius(6.0)
                                    .inner_margin(egui::Margin::symmetric(theme::SPACE_M as i8, theme::SPACE_XS as i8))
                                    .show(ui, |ui| {
                                        ui.label(egui::RichText::new(what).color(theme::TEXT_MUTED));
                                        ui.label(egui::RichText::new(v).strong().color(theme::TEXT));
                                    });
                            };
                            ui.spacing_mut().item_spacing.x = theme::SPACE_S;
                            tag(ui, "Project:", &pinned);
                            ui.label(egui::RichText::new("→").color(theme::TEXT_MUTED));
                            tag(ui, "This Kiln:", now);
                        });
                        ui.label(
                            egui::RichText::new(if older {
                                format!("Opening it here updates the project. Kiln {pinned} may not open it after that.")
                            } else {
                                format!("Opening it here can lose what Kiln {pinned} added to it.")
                            })
                            .color(theme::TEXT_MUTED),
                        );
                    });
                });
                ui.add_space(theme::SPACE_M);
                let fetching = fetch.is_some();
                let half = (ui.available_width() - theme::SPACE_M) / 2.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::SPACE_M;
                    let main = if older { "Back up and update" } else { "Back up and use it here" };
                    // Green, not ACCENT_FILL: the owner picked this look from the mockup (QA-0064), backups are green here.
                    save_copy = big(ui, "duplicate", green, true, main, half, !busy && !fetching)
                        .on_hover_text("Saves a copy of the project as it is now, next to it, then opens it here")
                        .clicked();
                    let old = if fetching { format!("Getting Kiln {pinned}…") } else { format!("Open in Kiln {pinned}") };
                    run_old = big(ui, "open", blue, false, &old, half, !busy && !fetching)
                        .on_hover_text(format!("Downloads Kiln {pinned} once and opens the project there"))
                        .clicked();
                });
                if let Some(f) = &fetch {
                    let (got, total) = (f.got.load(Relaxed), f.total.load(Relaxed));
                    ui.add_space(theme::SPACE_S);
                    ui.horizontal(|ui| {
                        let bar = if total > 0 {
                            crate::theme::look::progress(got as f32 / total as f32)
                        } else {
                            crate::theme::look::progress(0.0).animate(true)
                        };
                        let shown = if total > 0 {
                            format!("{} of {} MB", megabytes(got), megabytes(total))
                        } else {
                            format!("{} MB", megabytes(got))
                        };
                        ui.add(bar.desired_width(ui.available_width() - 190.0).fill(blue).text(shown));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            stop = theme::btn_icon(ui, "close", theme::DANGER, "Cancel the download").clicked();
                        });
                    });
                }
                if busy {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Making the backup…");
                    });
                }
                ui.add_space(theme::SPACE_S);
                window::footer(ui, |ui| {
                    theme::enabled_group(ui, !busy && !fetching, "Wait for the running step to finish", |ui| {
                        let without = if older { "Update without a backup" } else { "Use it here without a backup" };
                        keep |= link(ui, "warning", theme::WARNING, without)
                            .on_hover_text(format!("Faster, but there is no going back to {pinned}"))
                            .clicked();
                    });
                    get_old = link(ui, "search", blue, "All Kiln versions").on_hover_text("Opens the Kiln download page").clicked();
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        theme::enabled_group(ui, !busy, "Wait for the backup to finish", |ui| {
                            leave |= link(ui, "left", theme::TEXT_MUTED, "Back to projects").clicked();
                        });
                    });
                });
            });
            if stop && let Some(job) = self.projects_ui.old_kiln.take() {
                job.fetch.stop.store(true, Relaxed);
            }
            if leave && let Some(job) = self.projects_ui.old_kiln.take() {
                job.fetch.stop.store(true, Relaxed);
            }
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
                let fetch = std::sync::Arc::new(Fetch::default());
                self.projects_ui.old_kiln = Some(OldKilnJob { rx, fetch: fetch.clone() });
                let (version, wake, project) = (pinned.clone(), ctx.clone(), project.clone());
                std::thread::spawn(move || {
                    let _ = tx.send(run_old_kiln(&data, &version, &project, &fetch));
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

#[cfg(test)]
#[path = "../../../tests/unit/app/shell/pinned_version.rs"]
mod tests;
