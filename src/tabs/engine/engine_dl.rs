use super::*;
use eframe::egui::RichText;
use sha2::{Digest, Sha256};
use std::sync::{atomic::{AtomicU32, Ordering}, Mutex};

pub(super) const RELEASES: &str = "https://api.github.com/repos/FractalStella/kiln-releases/releases?per_page=12";

#[derive(Clone, PartialEq, Debug)]
pub(super) enum Dl { Idle, Checking, Found { ver: String, size: u64 }, Downloading, Done, Failed(String) }

static STATE: Mutex<Dl> = Mutex::new(Dl::Idle);
static PROGRESS: AtomicU32 = AtomicU32::new(0);
static FOUND: Mutex<Option<(String, String, Option<String>)>> = Mutex::new(None);

pub(super) fn state() -> Dl { STATE.lock().map(|s| s.clone()).unwrap_or(Dl::Idle) }
pub(super) fn set(s: Dl) { if let Ok(mut g) = STATE.lock() { *g = s; } }
pub(super) fn progress() -> f32 { PROGRESS.load(Ordering::Relaxed) as f32 / 1000.0 }

pub(super) fn asset_name() -> Option<&'static str> {
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) { Some("kiln-engine-linux-x86_64.tar.gz") } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) { Some("kiln-engine-windows-x86_64.tar.gz") } else { None }
}

fn releases_url() -> String { std::env::var("KILN_ENGINE_RELEASES_URL").unwrap_or_else(|_| RELEASES.to_string()) }

pub(super) fn find_asset(list: &Value, name: &str) -> Option<(String, String, u64, Option<String>)> {
    for rel in list.as_array()? {
        if rel["draft"].as_bool() == Some(true) { continue; }
        let tag = rel["tag_name"].as_str().unwrap_or_default().trim_start_matches('v').to_string();
        if let Some(a) = rel["assets"].as_array().and_then(|a| a.iter().find(|x| x["name"] == name)) {
            let url = a["browser_download_url"].as_str()?.to_string();
            let digest = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).map(|d| d.to_lowercase());
            return Some((tag, url, a["size"].as_u64().unwrap_or(0), digest));
        }
    }
    None
}

pub(super) fn check_blocking() -> Result<(), String> {
    let Some(name) = asset_name() else { return Err("The engine is not built for this computer yet. Kiln's other tools work without it.".into()) };
    let list: Value = ureq::get(releases_url()).header("User-Agent", "kiln-engine").header("Accept", "application/vnd.github+json").call().map_err(|e| format!("Could not reach the download page: {e}"))?.body_mut().read_json().map_err(|e| e.to_string())?;
    let (ver, url, size, digest) = find_asset(&list, name).ok_or("No release has the engine yet.")?;
    if let Ok(mut g) = FOUND.lock() { *g = Some((ver.clone(), url, digest)); }
    set(Dl::Found { ver, size }); Ok(())
}

pub(super) fn check(ctx: &egui::Context) {
    if matches!(state(), Dl::Checking | Dl::Downloading) { return; }
    set(Dl::Checking); let ctx = ctx.clone();
    std::thread::spawn(move || { if let Err(e) = check_blocking() { set(Dl::Failed(e)); } ctx.request_repaint(); });
}

fn safe_name(p: &Path) -> Option<String> {
    let n = p.file_name()?.to_string_lossy().into_owned();
    if p.components().count() > 2 || n.contains("..") || n.is_empty() { return None; }
    Some(n)
}

pub(super) fn install_from_bytes(data: &[u8], dest: &Path, digest: Option<&str>) -> Result<(), String> {
    if let Some(want) = digest {
        let got: String = Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect();
        if got != want { return Err("The download is damaged (its checksum does not match). Try again.".into()); }
    }
    let tmp = dest.with_extension("part"); let _ = std::fs::remove_dir_all(&tmp); std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let mut ar = tar::Archive::new(flate2::read::GzDecoder::new(data));
    let mut found_bin = false;
    for e in ar.entries().map_err(|e| e.to_string())? {
        let mut e = e.map_err(|e| e.to_string())?;
        if !e.header().entry_type().is_file() { continue; }
        let path = e.path().map_err(|e| e.to_string())?.into_owned();
        let Some(name) = safe_name(&path) else { continue };
        e.unpack(tmp.join(&name)).map_err(|e| e.to_string())?;
        if name == "kiln-godot" || name == "kiln-godot.exe" { found_bin = true; }
    }
    if !found_bin { let _ = std::fs::remove_dir_all(&tmp); return Err("The download does not contain the engine.".into()); }
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(tmp.join("kiln-godot"), std::fs::Permissions::from_mode(0o755)); }
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    for e in std::fs::read_dir(&tmp).map_err(|e| e.to_string())?.flatten() {
        let to = dest.join(e.file_name()); let _ = std::fs::remove_file(&to);
        std::fs::rename(e.path(), &to).map_err(|er| format!("Could not install {}: {er}", e.file_name().to_string_lossy()))?;
    }
    let _ = std::fs::remove_dir_all(&tmp);
    Ok(())
}

pub(super) fn download_blocking(dest: &Path) -> Result<(), String> {
    let (url, digest) = FOUND.lock().ok().and_then(|g| g.clone()).map(|(_, u, d)| (u, d)).ok_or("Nothing to download yet.")?;
    set(Dl::Downloading); PROGRESS.store(0, Ordering::Relaxed);
    let mut resp = ureq::get(&url).header("User-Agent", "kiln-engine").call().map_err(|e| format!("Download failed: {e}"))?;
    let total = resp.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    let mut body = resp.body_mut().with_config().limit(1 << 31).reader(); let mut data: Vec<u8> = Vec::new(); let mut buf = [0u8; 1 << 16];
    loop {
        let n = std::io::Read::read(&mut body, &mut buf).map_err(|e| format!("Download failed: {e}"))?; if n == 0 { break; }
        data.extend_from_slice(&buf[..n]);
        if total > 0 { PROGRESS.store((data.len() as u64 * 1000 / total).min(1000) as u32, Ordering::Relaxed); }
    }
    if data.len() < 32 { return Err("The download is too small to be the engine.".into()); }
    install_from_bytes(&data, dest, digest.as_deref())
}

pub(super) fn download(ctx: &egui::Context, dest: PathBuf) {
    if !matches!(state(), Dl::Found { .. } | Dl::Failed(_)) { return; }
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let r = download_blocking(&dest);
        set(match r { Ok(()) => Dl::Done, Err(e) => Dl::Failed(e) }); ctx.request_repaint();
    });
}

fn mb(bytes: u64) -> String { format!("{:.0} MB", bytes as f64 / 1_048_576.0) }

impl Engine {
    pub(super) fn engine_missing_panel(&mut self, ui: &mut egui::Ui) {
        use crate::forge_ui::{self as f, Tone};
        crate::wallpaper::draw_here(ui, ui.max_rect());
        let w = ui.available_width().min(560.0);
        ui.add_space(ui.available_height() * 0.18);
        ui.vertical_centered(|ui| {
            ui.set_max_width(w);
            ui.label(RichText::new("Kiln Engine").font(egui::FontId::new(26.0, theme::display())).color(theme::BONE));
            ui.add_space(4.0);
            ui.label(RichText::new("Make games here: scenes, scripts, play and export, with Godot inside.").color(theme::BONE2));
            ui.add_space(14.0);
            let dest = crate::shell::data_dir(false).map(|d| d.join("engine"));
            match (asset_name(), state()) {
                (None, _) => f::callout(ui, Tone::Gold, "The engine is not built for this computer yet. Kiln's other tools work without it."),
                (Some(_), Dl::Idle) => { check(ui.ctx()); ui.label(RichText::new("Looking for the engine...").color(theme::BONE3)); }
                (Some(_), Dl::Checking) => { ui.label(RichText::new("Looking for the engine...").color(theme::BONE3)); ui.ctx().request_repaint_after(Duration::from_millis(200)); }
                (Some(_), Dl::Found { ver, size }) => {
                    f::callout(ui, Tone::Teal, "The engine is a separate download so Kiln itself stays small. It is installed once and Kiln finds it by itself.");
                    ui.add_space(6.0);
                    if let Some(dest) = dest { if theme::primary_button(ui, "", &format!("Download the engine ({})", mb(size)), &format!("Version {ver}, from the Kiln releases page")).clicked() { download(ui.ctx(), dest); } }
                }
                (Some(_), Dl::Downloading) => {
                    ui.add(egui::ProgressBar::new(progress()).desired_width(w).text(format!("Downloading the engine... {:.0}%", progress() * 100.0)));
                    ui.ctx().request_repaint_after(Duration::from_millis(100));
                }
                (Some(_), Dl::Done) => { self.bin = bin_path(); f::callout(ui, Tone::Moss, "The engine is installed. Open a project to start it."); }
                (Some(_), Dl::Failed(e)) => {
                    f::callout(ui, Tone::Rust, &e);
                    ui.add_space(6.0);
                    if theme::primary_button(ui, "", "Try again", "Look for the engine again").clicked() { check(ui.ctx()); }
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
        let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut b = tar::Builder::new(gz);
        for (n, d) in files { let mut h = tar::Header::new_gnu(); h.set_size(d.len() as u64); h.set_mode(0o644); h.set_cksum(); b.append_data(&mut h, n, *d).unwrap(); }
        b.into_inner().unwrap().finish().unwrap()
    }
    fn dir(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("kiln-edl-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); d }
    fn hex(data: &[u8]) -> String { Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect() }

    #[test]
    fn the_newest_release_that_has_the_engine_is_found() {
        let list = serde_json::json!([
            {"tag_name": "v0.22.0", "assets": [{"name": "kiln-linux-x86_64", "browser_download_url": "https://x/a", "size": 5}]},
            {"tag_name": "v0.21.0", "assets": [{"name": "kiln-engine-linux-x86_64.tar.gz", "browser_download_url": "https://x/e", "size": 99, "digest": "sha256:ABCD"}]},
        ]);
        assert_eq!(find_asset(&list, "kiln-engine-linux-x86_64.tar.gz"), Some(("0.21.0".into(), "https://x/e".into(), 99, Some("abcd".into()))));
        assert_eq!(find_asset(&list, "kiln-engine-windows-x86_64.zip"), None);
    }

    #[test]
    fn the_engine_is_unpacked_made_runnable_and_replaces_the_old_one() {
        let d = dir("ok"); let dest = d.join("engine"); std::fs::create_dir_all(&dest).unwrap(); std::fs::write(dest.join("kiln-godot"), "old").unwrap();
        let data = archive(&[("kiln-godot", b"#!/bin/sh\necho new\n"), ("godot-LICENSE.txt", b"mit")]);
        install_from_bytes(&data, &dest, Some(&hex(&data))).unwrap();
        assert_eq!(std::fs::read_to_string(dest.join("kiln-godot")).unwrap(), "#!/bin/sh\necho new\n");
        assert!(dest.join("godot-LICENSE.txt").is_file() && !dest.with_extension("part").exists());
        #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; assert_eq!(std::fs::metadata(dest.join("kiln-godot")).unwrap().permissions().mode() & 0o111, 0o111); }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_damaged_download_is_refused_and_nothing_is_changed() {
        let d = dir("bad"); let dest = d.join("engine"); std::fs::create_dir_all(&dest).unwrap(); std::fs::write(dest.join("kiln-godot"), "old").unwrap();
        let data = archive(&[("kiln-godot", b"new")]);
        let err = install_from_bytes(&data, &dest, Some(&hex(b"something else"))).unwrap_err(); assert!(err.contains("damaged"), "{err}");
        assert_eq!(std::fs::read_to_string(dest.join("kiln-godot")).unwrap(), "old");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn an_archive_without_the_engine_or_with_paths_that_climb_out_is_not_installed() {
        let d = dir("evil"); let dest = d.join("engine");
        let data = archive(&[("notes.txt", b"hi")]);
        assert!(install_from_bytes(&data, &dest, None).unwrap_err().contains("does not contain"));
        let data = archive(&[("kiln-godot", b"x"), ("a/b/c/evil.txt", b"x")]);
        install_from_bytes(&data, &dest, None).unwrap();
        assert!(dest.join("kiln-godot").is_file() && !dest.join("evil.txt").exists() && !d.join("evil.txt").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_local_release_page_can_be_downloaded_end_to_end() {
        let d = dir("net"); let dest = d.join("engine");
        let data = archive(&[("kiln-godot", b"#!/bin/sh\n"), ("godot-LICENSE.txt", b"mit")]);
        let digest = hex(&data);
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap(); let port = server.server_addr().to_ip().unwrap().port();
        let body = data.clone();
        let t = std::thread::spawn(move || { for _ in 0..2 { let rq = server.recv().unwrap(); let url = rq.url().to_string();
            if url.starts_with("/releases") { let j = serde_json::json!([{"tag_name": "v9.9.9", "assets": [{"name": "kiln-engine-linux-x86_64.tar.gz", "browser_download_url": format!("http://127.0.0.1:{port}/asset"), "size": body.len(), "digest": format!("sha256:{digest}")}]}]); rq.respond(tiny_http::Response::from_string(j.to_string())).unwrap(); }
            else { rq.respond(tiny_http::Response::from_data(body.clone())).unwrap(); } } });
        unsafe { std::env::set_var("KILN_ENGINE_RELEASES_URL", format!("http://127.0.0.1:{port}/releases")); }
        if asset_name().is_some() {
            check_blocking().unwrap(); assert!(matches!(state(), Dl::Found { ref ver, .. } if ver == "9.9.9"));
            download_blocking(&dest).unwrap();
            assert!(dest.join("kiln-godot").is_file());
            t.join().unwrap();
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
