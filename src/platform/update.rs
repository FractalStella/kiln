use anyhow::Context as _;
use std::sync::{
    Mutex,
    atomic::{AtomicBool, AtomicU32, Ordering},
};

pub const REPO: &str = "FractalStella/kiln-releases";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
// Beta builds (a version with a "-beta.N" suffix) come from the website, not GitHub: tools/release.sh --beta uploads
// them and writes this list, in the same shape as GitHub's releases list (newest first).
pub const BETA_BASE: &str = "https://kiln.genofrac.com/downloads/beta";

pub fn is_beta() -> bool {
    VERSION.contains('-')
}

/// The beta releases list from the website (newest first); empty when it cannot be read.
pub fn beta_releases() -> Vec<serde_json::Value> {
    ureq::get(format!("{BETA_BASE}/releases.json"))
        .header("User-Agent", "kiln-updater")
        .call()
        .ok()
        .and_then(|mut r| r.body_mut().read_json::<serde_json::Value>().ok())
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}

#[derive(Clone, PartialEq)]
pub enum State {
    Idle,
    Checking,
    UpToDate,
    Available { ver: String, url: String, scripts: Option<String>, notes: String },
    Downloading { ver: String },
    Ready { ver: String },
    Failed(String),
}
static STATE: Mutex<State> = Mutex::new(State::Idle);
static PROGRESS: AtomicU32 = AtomicU32::new(0);
static RELAUNCH: AtomicBool = AtomicBool::new(false);

pub fn state() -> State {
    STATE.lock().map(|s| s.clone()).unwrap_or(State::Idle)
}
fn set(s: State) {
    if let Ok(mut g) = STATE.lock() {
        *g = s;
    }
}
pub fn progress() -> f32 {
    PROGRESS.load(Ordering::Relaxed) as f32 / 1000.0
}

// (major, minor, patch, 1 for a final release / 0 for a beta, beta number): 0.32.0-beta.2 < 0.32.0-beta.10 < 0.32.0.
fn parse(v: &str) -> (u32, u32, u32, u32, u32) {
    let v = v.trim().trim_start_matches('v');
    let v = v.split('+').next().unwrap_or_default();
    let (core, pre) = match v.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (v, None),
    };
    let mut it = core.split('.').map(|x| x.parse::<u32>().unwrap_or(0));
    let pre_n = pre.and_then(|p| p.rsplit('.').next()).and_then(|n| n.parse::<u32>().ok()).unwrap_or(0);
    (it.next().unwrap_or(0), it.next().unwrap_or(0), it.next().unwrap_or(0), u32::from(pre.is_none()), pre_n)
}
pub fn newer(remote: &str, local: &str) -> bool {
    parse(remote) > parse(local)
}

// Builds run from target/ never update themselves: an update would replace the binary cargo just built.
pub fn is_dev_build() -> bool {
    std::env::current_exe().map(|p| p.components().any(|c| c.as_os_str() == "target")).unwrap_or(true)
}

pub fn check(ctx: &eframe::egui::Context) {
    if matches!(state(), State::Checking | State::Downloading { .. }) {
        return;
    }
    set(State::Checking);
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let r = (|| -> anyhow::Result<State> {
            let asset = crate::suite::own_asset();
            let stable = || -> anyhow::Result<serde_json::Value> {
                Ok(ureq::get(format!("https://api.github.com/repos/{REPO}/releases/latest"))
                    .header("User-Agent", "kiln-updater")
                    .header("Accept", "application/vnd.github+json")
                    .call()?
                    .body_mut()
                    .read_json()?)
            };
            let tag = |v: &serde_json::Value| v["tag_name"].as_str().unwrap_or_default().trim_start_matches('v').to_string();
            // A beta build follows the beta list, and moves on to a final release once one is newer.
            let v = if is_beta() {
                let beta = beta_releases().into_iter().find(|r| r["draft"].as_bool() != Some(true));
                match (beta, stable().ok()) {
                    (Some(b), Some(s)) => if newer(&tag(&s), &tag(&b)) { s } else { b },
                    (Some(b), None) => b,
                    (None, Some(s)) => s,
                    (None, None) => anyhow::bail!("could not reach the beta list or GitHub"),
                }
            } else {
                stable()?
            };
            let ver = Some(tag(&v)).filter(|t| !t.is_empty()).context("no release found")?;
            if !newer(&ver, VERSION) {
                return Ok(State::UpToDate);
            }
            let link = |name: &str| {
                v["assets"]
                    .as_array()
                    .and_then(|a| a.iter().find(|x| x["name"] == name))
                    .and_then(|x| x["browser_download_url"].as_str())
                    .map(str::to_string)
            };
            let url = link(&asset).with_context(|| format!("release {ver} has no {asset}"))?;
            Ok(State::Available {
                ver,
                url,
                scripts: link(crate::platform::blender::scripts::ASSET),
                notes: v["body"].as_str().unwrap_or("").chars().take(4000).collect(),
            })
        })();
        set(r.unwrap_or_else(|e| State::Failed(format!("{e:#}"))));
        ctx.request_repaint();
    });
}

pub fn install(ctx: &eframe::egui::Context) {
    let State::Available { ver, url, scripts, .. } = state() else { return };
    set(State::Downloading { ver: ver.clone() });
    PROGRESS.store(0, Ordering::Relaxed);
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let r = (|| -> anyhow::Result<()> {
            let exe = std::env::current_exe()?;
            let mut resp = ureq::get(&url).header("User-Agent", "kiln-updater").call()?;
            let total = resp.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
            let mut body = resp.body_mut().with_config().limit(1 << 30).reader();
            let mut data = Vec::new();
            let mut buf = [0u8; 1 << 16];
            loop {
                let n = std::io::Read::read(&mut body, &mut buf)?;
                if n == 0 {
                    break;
                }
                data.extend_from_slice(&buf[..n]);
                if total > 0 {
                    PROGRESS.store((data.len() as u64 * 1000 / total).min(1000) as u32, Ordering::Relaxed);
                    ctx.request_repaint();
                }
            }
            if data.len() < 1 << 20 {
                return Err(anyhow::anyhow!("the download is too small to be Kiln"));
            }
            let new = exe.with_extension("new");
            std::fs::write(&new, &data).map_err(|e| anyhow::anyhow!("cannot write next to {} ({e})", exe.display()))?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755))?;
            }
            if let Some(scripts) = &scripts {
                crate::platform::blender::scripts::fetch(scripts)?;
            }
            #[cfg(windows)]
            {
                let old = exe.with_extension("old");
                let _ = std::fs::remove_file(&old);
                std::fs::rename(&exe, &old)?;
            }
            std::fs::rename(&new, &exe)?;
            Ok(())
        })();
        set(match r {
            Ok(()) => State::Ready { ver },
            Err(e) => State::Failed(format!("{e:#}")),
        });
        ctx.request_repaint();
    });
}

pub fn request_relaunch() {
    RELAUNCH.store(true, Ordering::Relaxed);
}
pub fn relaunch_if_requested() {
    if RELAUNCH.load(Ordering::Relaxed) {
        if let Ok(exe) = std::env::current_exe() {
            let _ = crate::quiet_command::quiet_command(exe).spawn();
        }
    }
}
pub fn cleanup() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(exe.with_extension("old"));
    }
}

#[cfg(test)]
#[path = "../../tests/unit/platform/update/tests.rs"]
mod tests;
