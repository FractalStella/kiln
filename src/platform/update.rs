use anyhow::Context as _;
use std::sync::{
    Mutex,
    atomic::{AtomicBool, AtomicU32, Ordering},
};

pub const REPO: &str = "FractalStella/kiln-releases";
// tools/release_preview.sh builds with KILN_VERSION=X.Y.Z-alpha.N so preview builds need no version commit.
pub const VERSION: &str = match option_env!("KILN_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};
// Alpha and beta builds live on the website, not on GitHub: <PREVIEW>/channels.json lists them and
// <PREVIEW>/<version>/<file> holds each file. KILN_PREVIEW_URL points a build at a local copy for testing.
pub const PREVIEW: &str = "https://kiln.genofrac.com/downloads/preview";

pub fn preview_root() -> String {
    std::env::var("KILN_PREVIEW_URL").ok().filter(|u| !u.is_empty()).unwrap_or_else(|| PREVIEW.into()).trim_end_matches('/').to_string()
}
pub fn preview_file(version: &str, file: &str) -> String {
    format!("{}/{}/{file}", preview_root(), version.trim_start_matches('v'))
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    Stable,
    Beta,
    Alpha,
}
impl Channel {
    pub const ALL: [Channel; 3] = [Channel::Stable, Channel::Beta, Channel::Alpha];
    pub fn of(version: &str) -> Channel {
        match ver(version).pre.0 {
            0 => Channel::Alpha,
            1 => Channel::Beta,
            _ => Channel::Stable,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Channel::Stable => "Stable",
            Channel::Beta => "Beta",
            Channel::Alpha => "Alpha",
        }
    }
    pub fn about(self) -> &'static str {
        match self {
            Channel::Stable => "Finished releases only",
            Channel::Beta => "Beta builds and finished releases",
            Channel::Alpha => "Every test build: newest features, more bugs",
        }
    }
    pub fn glyph(self) -> &'static str {
        match self {
            Channel::Stable => "check",
            Channel::Beta => "star",
            Channel::Alpha => "sparkle",
        }
    }
    pub fn colour(self) -> eframe::egui::Color32 {
        match self {
            Channel::Stable => crate::theme::SUCCESS,
            Channel::Beta => crate::theme::WARNING,
            Channel::Alpha => crate::theme::DANGER,
        }
    }
    // Alpha takes betas and releases too; Beta takes releases; Stable takes releases only.
    pub fn takes(self, build: Channel) -> bool {
        build <= self
    }
}

static CHANNEL: Mutex<Option<Channel>> = Mutex::new(None);
pub fn build_channel() -> Channel {
    Channel::of(VERSION)
}
pub fn channel() -> Channel {
    CHANNEL.lock().ok().and_then(|c| *c).unwrap_or_else(build_channel)
}
pub fn chosen() -> Option<Channel> {
    CHANNEL.lock().ok().and_then(|c| *c)
}
pub fn set_channel(c: Option<Channel>) {
    if let Ok(mut g) = CHANNEL.lock() {
        *g = c;
    }
}

#[derive(Clone, PartialEq)]
pub enum State {
    Idle,
    Checking,
    UpToDate,
    Available { ver: String, url: String, scripts: Option<String>, notes: String, sha256: Option<String> },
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

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Ver {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
    // (0 alpha | 1 beta | 2 release, N): a release sorts after its own alphas and betas.
    pub pre: (u8, u32),
}
pub fn ver(v: &str) -> Ver {
    let v = v.trim().trim_start_matches('v');
    let v = v.split('+').next().unwrap_or("");
    let (core, pre) = v.split_once('-').unwrap_or((v, ""));
    let mut it = core.split('.').map(|x| x.parse::<u32>().unwrap_or(0));
    let (major, minor, patch) = (it.next().unwrap_or(0), it.next().unwrap_or(0), it.next().unwrap_or(0));
    let (kind, n) = pre.split_once('.').unwrap_or((pre, "0"));
    let pre = match kind.to_ascii_lowercase().as_str() {
        "" => (2, 0),
        "beta" => (1, n.parse().unwrap_or(0)),
        _ => (0, n.parse().unwrap_or(0)),
    };
    Ver { major, minor, patch, pre }
}
pub fn newer(remote: &str, local: &str) -> bool {
    ver(remote) > ver(local)
}
pub fn is_preview(version: &str) -> bool {
    Channel::of(version) != Channel::Stable
}

/// What this build calls itself: "Kiln Beta" for a test build (alpha or beta), so it installs, keeps its settings and
/// shows up next to the normal Kiln instead of replacing it.
pub fn app_name() -> &'static str {
    if is_preview(VERSION) { "Kiln Beta" } else { "Kiln" }
}

// Builds run from target/ never update themselves: an update would replace the binary cargo just built.
pub fn is_dev_build() -> bool {
    std::env::current_exe().map(|p| p.components().any(|c| c.as_os_str() == "target")).unwrap_or(true)
}

#[derive(Clone, PartialEq, Debug)]
pub struct Candidate {
    pub ver: String,
    pub channel: Channel,
    pub url: String,
    pub scripts: Option<String>,
    pub notes: String,
    pub sha256: Option<String>,
}

pub fn stable_candidate(release: &serde_json::Value, asset: &str) -> anyhow::Result<Candidate> {
    let ver = release["tag_name"].as_str().context("no release found")?.trim_start_matches('v').to_string();
    let find = |name: &str| release["assets"].as_array().and_then(|a| a.iter().find(|x| x["name"] == name)).cloned();
    let own = find(asset).with_context(|| format!("release {ver} has no {asset}"))?;
    Ok(Candidate {
        url: own["browser_download_url"].as_str().context("no download link")?.to_string(),
        sha256: own["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).map(str::to_string),
        scripts: find(crate::platform::blender::scripts::ASSET).and_then(|x| x["browser_download_url"].as_str().map(str::to_string)),
        notes: release["body"].as_str().unwrap_or("").chars().take(4000).collect(),
        channel: Channel::Stable,
        ver,
    })
}

// channels.json: {"builds": [{"version", "channel", "date", "notes", "files": {name: {"url", "sha256", "size"}}}]}
pub fn preview_candidates(manifest: &serde_json::Value, asset: &str) -> Vec<Candidate> {
    let Some(builds) = manifest["builds"].as_array() else { return vec![] };
    builds
        .iter()
        .filter_map(|b| {
            let ver = b["version"].as_str()?.trim_start_matches('v').to_string();
            let file = |name: &str| b["files"].get(name);
            let own = file(asset)?;
            let url = own["url"].as_str().map(str::to_string).unwrap_or_else(|| preview_file(&ver, asset));
            let channel = serde_json::from_value(b["channel"].clone()).unwrap_or_else(|_| Channel::of(&ver));
            Some(Candidate {
                url,
                sha256: own["sha256"].as_str().map(str::to_string),
                scripts: file(crate::platform::blender::scripts::ASSET).map(|s| {
                    s["url"].as_str().map(str::to_string).unwrap_or_else(|| preview_file(&ver, crate::platform::blender::scripts::ASSET))
                }),
                notes: b["notes"].as_str().unwrap_or("").chars().take(4000).collect(),
                channel,
                ver,
            })
        })
        .collect()
}

/// A file (engine, export templates) from the test build this Kiln came from, or the newest older test build that has
/// it: (version, url, size, sha256). A test build's engine is built from its own godot/patches, so it comes from here
/// before GitHub. None for a stable Kiln, or when no test build has the file.
pub fn preview_asset(manifest: &serde_json::Value, name: &str, local: &str) -> Option<(String, String, u64, Option<String>)> {
    if !is_preview(local) {
        return None;
    }
    manifest["builds"]
        .as_array()?
        .iter()
        .filter_map(|b| {
            let v = b["version"].as_str()?.trim_start_matches('v').to_string();
            let f = b["files"].get(name)?;
            (!newer(&v, local)).then(|| {
                let url = f["url"].as_str().map(str::to_string).unwrap_or_else(|| preview_file(&v, name));
                (v, url, f["size"].as_u64().unwrap_or(0), f["sha256"].as_str().map(str::to_string))
            })
        })
        .max_by_key(|(v, ..)| ver(v))
}

/// [preview_asset] for this Kiln, reading channels.json from the website.
pub fn own_preview_asset(name: &str) -> Option<(String, String, u64, Option<String>)> {
    if !is_preview(VERSION) {
        return None;
    }
    preview_asset(&get_json(&format!("{}/channels.json", preview_root())).ok()?, name, VERSION)
}

pub fn pick(candidates: Vec<Candidate>, channel: Channel, local: &str) -> Option<Candidate> {
    candidates.into_iter().filter(|c| channel.takes(c.channel) && newer(&c.ver, local)).max_by_key(|c| ver(&c.ver))
}

fn get_json(url: &str) -> anyhow::Result<serde_json::Value> {
    Ok(ureq::get(url)
        .header("User-Agent", "kiln-updater")
        .header("Accept", "application/vnd.github+json")
        .call()?
        .body_mut()
        .read_json()?)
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
            let channel = channel();
            let stable =
                get_json(&format!("https://api.github.com/repos/{REPO}/releases/latest")).and_then(|v| stable_candidate(&v, &asset));
            let mut all = Vec::new();
            let mut errors = Vec::new();
            match stable {
                Ok(c) => all.push(c),
                Err(e) => errors.push(format!("{e:#}")),
            }
            if channel != Channel::Stable {
                match get_json(&format!("{}/channels.json", preview_root())) {
                    Ok(m) => all.extend(preview_candidates(&m, &asset)),
                    Err(e) => errors.push(format!("preview builds: {e:#}")),
                }
            }
            if all.is_empty() && !errors.is_empty() {
                anyhow::bail!("{}", errors.join("; "));
            }
            Ok(match pick(all, channel, VERSION) {
                Some(c) => State::Available { ver: c.ver, url: c.url, scripts: c.scripts, notes: c.notes, sha256: c.sha256 },
                None => State::UpToDate,
            })
        })();
        set(r.unwrap_or_else(|e| State::Failed(format!("{e:#}"))));
        ctx.request_repaint();
    });
}

pub fn install(ctx: &eframe::egui::Context) {
    let State::Available { ver, url, scripts, sha256, .. } = state() else { return };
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
            if let Some(want) = &sha256 {
                use sha2::Digest as _;
                let got = format!("{:x}", sha2::Sha256::digest(&data));
                if !got.eq_ignore_ascii_case(want.trim()) {
                    return Err(anyhow::anyhow!("the download of {ver} is damaged (its SHA256 does not match)"));
                }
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
