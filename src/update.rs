//! Self-update. Builds are published by CI to the public release repo (`REPO`); this checks its latest release, downloads the binary for
//! this platform next to the running one and swaps it in (Windows: the running .exe is renamed to .old, removed at the next start).
//! The new version runs after a restart.
use std::sync::{atomic::{AtomicBool, AtomicU32, Ordering}, Mutex};

pub const REPO: &str = "FractalStella/kiln-releases";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
#[cfg(windows)] pub const ASSET: &str = "kiln-windows-x86_64.exe";
#[cfg(not(windows))] pub const ASSET: &str = "kiln-linux-x86_64";

#[derive(Clone, PartialEq)]
pub enum State { Idle, Checking, UpToDate, Available { ver: String, url: String, notes: String }, Downloading { ver: String }, Ready { ver: String }, Failed(String) }
static STATE: Mutex<State> = Mutex::new(State::Idle);
static PROGRESS: AtomicU32 = AtomicU32::new(0);   // per mille
static RELAUNCH: AtomicBool = AtomicBool::new(false);

pub fn state() -> State { STATE.lock().map(|s| s.clone()).unwrap_or(State::Idle) }
fn set(s: State) { if let Ok(mut g) = STATE.lock() { *g = s; } }
pub fn progress() -> f32 { PROGRESS.load(Ordering::Relaxed) as f32 / 1000.0 }

/// "v1.2.10" -> (1, 2, 10)
fn parse(v: &str) -> (u32, u32, u32) { let mut it = v.trim().trim_start_matches('v').split(['.', '-', '+']).map(|x| x.parse::<u32>().unwrap_or(0)); (it.next().unwrap_or(0), it.next().unwrap_or(0), it.next().unwrap_or(0)) }
pub fn newer(remote: &str, local: &str) -> bool { parse(remote) > parse(local) }

/// Running from a cargo build tree: no automatic checks (the button still works).
pub fn is_dev_build() -> bool { std::env::current_exe().map(|p| p.components().any(|c| c.as_os_str() == "target")).unwrap_or(true) }

/// Ask GitHub for the latest release (background thread). `ctx` is repainted when the answer arrives.
pub fn check(ctx: &eframe::egui::Context) {
    if matches!(state(), State::Checking | State::Downloading { .. }) { return; } set(State::Checking); let ctx = ctx.clone();
    std::thread::spawn(move || {
        let r = (|| -> Result<State, String> {
            let v: serde_json::Value = ureq::get(format!("https://api.github.com/repos/{REPO}/releases/latest")).header("User-Agent", "kiln-updater").header("Accept", "application/vnd.github+json")
                .call().map_err(|e| e.to_string())?.body_mut().read_json().map_err(|e| e.to_string())?;
            let ver = v["tag_name"].as_str().ok_or("no release found")?.trim_start_matches('v').to_string();
            if !newer(&ver, VERSION) { return Ok(State::UpToDate); }
            let url = v["assets"].as_array().and_then(|a| a.iter().find(|x| x["name"] == ASSET)).and_then(|x| x["browser_download_url"].as_str()).ok_or(format!("release {ver} has no {ASSET}"))?.to_string();
            Ok(State::Available { ver, url, notes: v["body"].as_str().unwrap_or("").chars().take(600).collect() })
        })();
        set(r.unwrap_or_else(State::Failed)); ctx.request_repaint();
    });
}

/// Download the available update and put it in place of the running binary.
pub fn install(ctx: &eframe::egui::Context) {
    let State::Available { ver, url, .. } = state() else { return }; set(State::Downloading { ver: ver.clone() }); PROGRESS.store(0, Ordering::Relaxed); let ctx = ctx.clone();
    std::thread::spawn(move || {
        let r = (|| -> Result<(), String> {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let mut resp = ureq::get(&url).header("User-Agent", "kiln-updater").call().map_err(|e| e.to_string())?;
            let total = resp.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
            let mut body = resp.body_mut().with_config().limit(1 << 30).reader(); let mut data = Vec::new(); let mut buf = [0u8; 1 << 16];
            loop { let n = std::io::Read::read(&mut body, &mut buf).map_err(|e| e.to_string())?; if n == 0 { break; } data.extend_from_slice(&buf[..n]);
                if total > 0 { PROGRESS.store((data.len() as u64 * 1000 / total).min(1000) as u32, Ordering::Relaxed); ctx.request_repaint(); } }
            if data.len() < 1 << 20 { return Err("the download is too small to be Kiln".into()); }
            let new = exe.with_extension("new"); std::fs::write(&new, &data).map_err(|e| format!("cannot write next to {} ({e})", exe.display()))?;
            #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?; }
            #[cfg(windows)] { let old = exe.with_extension("old"); let _ = std::fs::remove_file(&old); std::fs::rename(&exe, &old).map_err(|e| e.to_string())?; }
            std::fs::rename(&new, &exe).map_err(|e| e.to_string())?; Ok(())
        })();
        set(match r { Ok(()) => State::Ready { ver }, Err(e) => State::Failed(e) }); ctx.request_repaint();
    });
}

/// Restart into the new version once the app closes (see `on_exit`).
pub fn request_relaunch() { RELAUNCH.store(true, Ordering::Relaxed); }
pub fn relaunch_if_requested() { if RELAUNCH.load(Ordering::Relaxed) { if let Ok(exe) = std::env::current_exe() { let _ = std::process::Command::new(exe).spawn(); } } }
/// Remove the previous .exe left by a Windows update.
pub fn cleanup() { if let Ok(exe) = std::env::current_exe() { let _ = std::fs::remove_file(exe.with_extension("old")); } }

#[cfg(test)]
mod tests {
    #[test] fn versions() { assert!(super::newer("v0.2.0", "0.1.9")); assert!(super::newer("1.0.10", "1.0.9")); assert!(!super::newer("v0.1.0", "0.1.0")); assert!(!super::newer("0.0.9", "0.1.0")); }
}
