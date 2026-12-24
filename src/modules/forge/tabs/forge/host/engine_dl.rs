use super::*;
use crate::platform::engine;
use anyhow::Context as _;
use eframe::egui::RichText;
use std::sync::{
    Mutex,
    atomic::{AtomicU32, Ordering},
};

pub(super) const RELEASES: &str = "https://api.github.com/repos/FractalStella/kiln-releases/releases?per_page=12";

#[derive(Clone, PartialEq, Debug)]
pub(super) enum Dl {
    Idle,
    Checking,
    Found { ver: String, size: u64 },
    Downloading,
    Done,
    Failed(String),
}

static STATE: Mutex<Dl> = Mutex::new(Dl::Idle);
static PROGRESS: AtomicU32 = AtomicU32::new(0);
static FOUND: Mutex<Option<(String, String, Option<String>)>> = Mutex::new(None);

pub(super) fn state() -> Dl {
    STATE.lock().map(|s| s.clone()).unwrap_or(Dl::Idle)
}
pub(super) fn set(s: Dl) {
    if let Ok(mut g) = STATE.lock() {
        *g = s;
    }
}
pub(super) fn progress() -> f32 {
    PROGRESS.load(Ordering::Relaxed) as f32 / 1000.0
}

pub(super) fn asset_name() -> Option<&'static str> {
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some("kiln-engine-linux-x86_64.tar.gz")
    } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        Some("kiln-engine-windows-x86_64.tar.gz")
    } else {
        None
    }
}

fn releases_url() -> String {
    std::env::var("KILN_ENGINE_RELEASES_URL").unwrap_or_else(|_| RELEASES.to_string())
}

pub(super) fn find_asset(list: &Value, name: &str) -> Option<(String, String, u64, Option<String>)> {
    for rel in list.as_array()? {
        if rel["draft"].as_bool() == Some(true) {
            continue;
        }
        let tag = rel["tag_name"].as_str().unwrap_or_default().trim_start_matches('v').to_string();
        if let Some(a) = rel["assets"].as_array().and_then(|a| a.iter().find(|x| x["name"] == name)) {
            let url = a["browser_download_url"].as_str()?.to_string();
            let digest = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).map(|d| d.to_lowercase());
            return Some((tag, url, a["size"].as_u64().unwrap_or(0), digest));
        }
    }
    None
}

/// The newest kiln-releases release that has the file `name`: (version, url, size, SHA256 from GitHub). Export templates use it too.
pub(super) fn release_asset(name: &str) -> anyhow::Result<Option<(String, String, u64, Option<String>)>> {
    // A test build (alpha or beta) looks among the test builds first: its engine is built from its own patches.
    if std::env::var("KILN_ENGINE_RELEASES_URL").is_err() {
        if let Some(found) = crate::update::own_preview_asset(name) {
            return Ok(Some(found));
        }
    }
    let list: Value = ureq::get(releases_url())
        .header("User-Agent", "kiln-engine")
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| anyhow::anyhow!("Could not reach the download page: {e}"))?
        .body_mut()
        .read_json()?;
    Ok(find_asset(&list, name))
}

pub(super) fn check_blocking() -> anyhow::Result<()> {
    let Some(name) = asset_name() else {
        return Err(anyhow::anyhow!("The engine is not built for this computer yet. Kiln's other tools work without it."));
    };
    let (ver, url, size, digest) = release_asset(name)?.context("No release has the engine yet.")?;
    if let Ok(mut g) = FOUND.lock() {
        *g = Some((ver.clone(), url, digest));
    }
    set(Dl::Found { ver, size });
    Ok(())
}

pub(super) fn check(ctx: &egui::Context) {
    if matches!(state(), Dl::Checking | Dl::Downloading) {
        return;
    }
    set(Dl::Checking);
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        if let Err(e) = check_blocking() {
            set(Dl::Failed(format!("{e:#}")));
        }
        ctx.request_repaint();
    });
}

fn safe_name(p: &Path) -> Option<String> {
    let n = p.file_name()?.to_string_lossy().into_owned();
    if p.components().count() > 2 || n.contains("..") || n.is_empty() {
        return None;
    }
    Some(n)
}

pub(super) fn install_from_bytes(data: &[u8], dest: &Path, digest: Option<&str>) -> anyhow::Result<()> {
    if let Some(want) = digest {
        let got: String = crate::util::text::sha256_hex(data);
        if got != want {
            return Err(anyhow::anyhow!("The download is damaged (its checksum does not match). Try again."));
        }
    }
    let tmp = dest.with_extension("part");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp)?;
    let mut ar = tar::Archive::new(flate2::read::GzDecoder::new(data));
    let mut found_bin = false;
    for e in ar.entries()? {
        let mut e = e?;
        if !e.header().entry_type().is_file() {
            continue;
        }
        let path = e.path()?.into_owned();
        let Some(name) = safe_name(&path) else { continue };
        e.unpack(tmp.join(&name))?;
        if name == "kiln-godot" || name == "kiln-godot.exe" {
            found_bin = true;
        }
    }
    if !found_bin {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err(anyhow::anyhow!("The download does not contain the engine."));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(tmp.join("kiln-godot"), std::fs::Permissions::from_mode(0o755));
    }
    std::fs::create_dir_all(dest)?;
    for e in std::fs::read_dir(&tmp)?.flatten() {
        let to = dest.join(e.file_name());
        let _ = std::fs::remove_file(&to);
        std::fs::rename(e.path(), &to).map_err(|er| anyhow::anyhow!("Could not install {}: {er}", e.file_name().to_string_lossy()))?;
    }
    let _ = std::fs::remove_dir_all(&tmp);
    Ok(())
}

pub(super) fn download_blocking(dest: &Path) -> anyhow::Result<()> {
    let (url, digest) = FOUND.lock().ok().and_then(|g| g.clone()).map(|(_, u, d)| (u, d)).context("Nothing to download yet.")?;
    set(Dl::Downloading);
    PROGRESS.store(0, Ordering::Relaxed);
    let mut resp = ureq::get(&url).header("User-Agent", "kiln-engine").call().map_err(|e| anyhow::anyhow!("Download failed: {e}"))?;
    let total = resp.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    let mut body = resp.body_mut().with_config().limit(1 << 31).reader();
    let mut data: Vec<u8> = Vec::new();
    let mut buf = [0u8; 1 << 16];
    loop {
        let n = std::io::Read::read(&mut body, &mut buf).map_err(|e| anyhow::anyhow!("Download failed: {e}"))?;
        if n == 0 {
            break;
        }
        data.extend_from_slice(&buf[..n]);
        if total > 0 {
            PROGRESS.store((data.len() as u64 * 1000 / total).min(1000) as u32, Ordering::Relaxed);
        }
    }
    if data.len() < 32 {
        return Err(anyhow::anyhow!("The download is too small to be the engine."));
    }
    install_from_bytes(&data, dest, digest.as_deref())
}

pub(super) fn download(ctx: &egui::Context, dest: PathBuf) {
    if !matches!(state(), Dl::Found { .. } | Dl::Failed(_)) {
        return;
    }
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let r = download_blocking(&dest);
        set(match r {
            Ok(()) => Dl::Done,
            Err(e) => Dl::Failed(format!("{e:#}")),
        });
        ctx.request_repaint();
    });
}

fn mb(bytes: u64) -> String {
    format!("{:.0} MB", bytes as f64 / 1_048_576.0)
}

impl Engine {
    pub(super) fn engine_missing_panel(&mut self, ui: &mut egui::Ui) {
        use crate::theme::Tone;
        crate::wallpaper::draw_here(ui, ui.max_rect());
        let w = ui.available_width().min(560.0);
        ui.add_space(ui.available_height() * 0.18);
        ui.vertical_centered(|ui| {
            ui.set_max_width(w);
            ui.label(
                RichText::new("Kiln Engine").font(egui::FontId::new(crate::theme::text::DISPLAY, theme::display())).color(theme::TEXT),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new("Make games here: scenes, scripts, play and export, with the game engine inside.")
                    .color(theme::TEXT_SECONDARY),
            );
            ui.add_space(14.0);
            let installed: engine::Installed = engine::installed();
            // A rebuilt or newly installed engine is picked up without restarting Kiln.
            if let engine::Installed::Ready(path) = &installed {
                self.bin = Some(path.clone());
            }
            let stale: bool = matches!(installed, engine::Installed::Stale(_));
            if stale && engine::from_env() {
                crate::theme::note(
                    ui,
                    Tone::Rust,
                    "KILN_GODOT points to an engine that does not match this Kiln. Rebuild it with tools/build_engine.sh.",
                );
                return;
            }
            if stale && state() != Dl::Done {
                crate::theme::note(ui, Tone::Gold, "The installed engine was made for another Kiln version, so Forge cannot use it.");
                ui.add_space(6.0);
            }
            let dest = engine::install_dir();
            match (asset_name(), state()) {
                (None, _) => {
                    crate::theme::note(ui, Tone::Gold, "The engine is not built for this computer yet. Kiln's other tools work without it.")
                }
                (Some(_), Dl::Idle) => {
                    check(ui.ctx());
                    ui.label(RichText::new("Looking for the engine...").color(theme::TEXT_MUTED));
                }
                (Some(_), Dl::Checking) => {
                    ui.label(RichText::new("Looking for the engine...").color(theme::TEXT_MUTED));
                    ui.ctx().request_repaint_after(Duration::from_millis(200));
                }
                (Some(_), Dl::Found { ver, size }) => {
                    if !stale {
                        crate::theme::note(ui, Tone::Teal, "A separate download, installed once.");
                        ui.add_space(6.0);
                    }
                    if let Some(dest) = dest {
                        if theme::primary_button(
                            ui,
                            "",
                            &format!("{} the engine ({})", if stale { "Update" } else { "Download" }, mb(size)),
                            &format!("Version {ver}, from the Kiln releases page"),
                        )
                        .clicked()
                        {
                            download(ui.ctx(), dest);
                        }
                    }
                }
                (Some(_), Dl::Downloading) => {
                    ui.add(
                        crate::theme::look::progress(progress())
                            .desired_width(w)
                            .text(format!("Downloading the engine... {:.0}%", progress() * 100.0)),
                    );
                    ui.ctx().request_repaint_after(Duration::from_millis(100));
                }
                (Some(_), Dl::Done) => {
                    self.bin = engine::binary();
                    if stale {
                        crate::theme::note(
                            ui,
                            Tone::Rust,
                            "The newest released engine is still for another Kiln version. Update Kiln, then look again.",
                        );
                        ui.add_space(6.0);
                        if theme::primary_button(ui, "", "Look again", "Look for an engine that matches this Kiln").clicked() {
                            check(ui.ctx());
                        }
                        ui.add_space(6.0);
                        if theme::btn(ui, "Use it anyway")
                            .on_hover_text(
                                "Run the installed engine although it was made for another Kiln version. Some things may not work.",
                            )
                            .clicked()
                        {
                            engine::allow_stale();
                            self.bin = engine::binary();
                        }
                    } else {
                        crate::theme::note(ui, Tone::Moss, "The engine is installed. Open a project to start it.");
                    }
                }
                (Some(_), Dl::Failed(e)) => {
                    crate::theme::failure(ui, "The engine did not download.", &e);
                    ui.add_space(6.0);
                    if theme::primary_button(ui, "", "Try again", "Look for the engine again").clicked() {
                        check(ui.ctx());
                    }
                }
            }
        });
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/host/engine_dl/tests.rs"]
mod tests;
