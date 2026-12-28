//! Whether git is there, and how to get it: what the window that asks for it shows. Running git moved to `git/`. The
//! MinGit download moves with the other downloads, the rest with that window.
use anyhow::{Context, Result, anyhow, bail};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::Mutex;

// Pinned build, checked before use (docs/dependencies.md). MinGit is GPLv2: assets/licenses/mingit.txt.
pub const MINGIT_VERSION: &str = "2.56.1.2";
const MINGIT_URL: &str = "https://github.com/git-for-windows/git/releases/download/v2.56.1.windows.2/MinGit-2.56.1.2-64-bit.zip";
const MINGIT_SHA256: &str = "e9a9cad9be796c049d2bf709aadb728d85615011675b8e0c67548bda66f30d28";

/// Whether git can be used yet.
#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Checking,
    Ready(String),
    Missing,
    Downloading(f32),
    Failed(String),
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn set_state(state: State) {
    if let Ok(mut s) = STATE.lock() {
        *s = Some(state);
    }
}

/// The first call starts a background `git --version`; until it answers, the state is `Checking`.
pub fn state() -> State {
    let Ok(mut s) = STATE.lock() else { return State::Checking };
    if let Some(known) = s.clone() {
        return known;
    }
    *s = Some(State::Checking);
    drop(s);
    std::thread::spawn(|| set_state(probe()));
    State::Checking
}

fn probe() -> State {
    match bare().arg("--version").output() {
        Ok(o) if o.status.success() => State::Ready(String::from_utf8_lossy(&o.stdout).trim().to_string()),
        _ => State::Missing,
    }
}

pub fn ready() -> bool {
    matches!(state(), State::Ready(_))
}

pub fn mingit_dir() -> Option<PathBuf> {
    crate::shell::data_dir(false).map(|d| d.join("mingit"))
}

/// The git program: on Windows Kiln's own MinGit once downloaded, else the one on PATH (Git for Windows, or the
/// test machines'), so people who already have git skip the download.
pub fn program() -> PathBuf {
    if cfg!(windows) {
        if let Some(exe) = mingit_dir().map(|d| d.join("cmd").join("git.exe")).filter(|e| e.is_file()) {
            return exe;
        }
    }
    PathBuf::from("git")
}

pub const CAN_DOWNLOAD: bool = cfg!(windows);

pub fn install_hint() -> &'static str {
    if cfg!(windows) {
        "Kiln needs git for this (MinGit, about 50 MB, kept in Kiln's own folder)."
    } else {
        "Kiln needs git for this. Install it, then press Check again."
    }
}

/// Looks for git again, after the user installed it.
pub fn check_again() {
    if let Ok(mut s) = STATE.lock() {
        *s = None;
    }
}

/// The command that installs git on this Linux, from /etc/os-release; None when the distribution is not known.
pub fn install_command() -> Option<&'static str> {
    install_command_for(&std::fs::read_to_string("/etc/os-release").ok()?)
}

pub fn install_command_for(os_release: &str) -> Option<&'static str> {
    let mut ids = Vec::new();
    for line in os_release.lines() {
        if let Some(v) = line.strip_prefix("ID=").or_else(|| line.strip_prefix("ID_LIKE=")) {
            ids.extend(v.trim_matches('"').split_whitespace().map(str::to_ascii_lowercase));
        }
    }
    ids.iter().find_map(|id| match id.as_str() {
        "arch" | "cachyos" | "manjaro" | "endeavouros" => Some("sudo pacman -S git"),
        "debian" | "ubuntu" | "linuxmint" | "pop" => Some("sudo apt install git"),
        "fedora" | "rhel" | "centos" => Some("sudo dnf install git"),
        "opensuse" | "suse" | "opensuse-tumbleweed" | "opensuse-leap" => Some("sudo zypper install git"),
        "alpine" => Some("sudo apk add git"),
        "void" => Some("sudo xbps-install git"),
        _ => None,
    })
}

/// Downloads MinGit (Windows only), checks it and unpacks it into Kiln's data folder, in the background.
pub fn download(ctx: &egui::Context) {
    if matches!(state(), State::Downloading(_) | State::Ready(_)) {
        return;
    }
    set_state(State::Downloading(0.0));
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let next = match fetch_mingit(&ctx) {
            Ok(()) => probe(),
            Err(e) => State::Failed(format!("{e:#}")),
        };
        set_state(next);
        ctx.request_repaint();
    });
}

fn fetch_mingit(ctx: &egui::Context) -> Result<()> {
    let dir = mingit_dir().context("Kiln has no data folder")?;
    let mut resp = ureq::get(MINGIT_URL).header("User-Agent", "kiln").call().context("The download failed")?;
    let total = resp.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    let mut body = resp.body_mut().with_config().limit(1 << 30).reader();
    let (mut data, mut buf) = (Vec::new(), vec![0u8; 1 << 16]);
    loop {
        let n = body.read(&mut buf).context("The download failed")?;
        if n == 0 {
            break;
        }
        data.extend_from_slice(&buf[..n]);
        if total > 0 {
            let p = (data.len() as u64 * 1000 / total).min(1000) as u32;
            set_state(State::Downloading(p as f32 / 1000.0));
            ctx.request_repaint();
        }
    }
    let got: String = crate::util::text::sha256_hex(&data);
    if got != MINGIT_SHA256 {
        bail!("The download is damaged (its checksum does not match). Try again.");
    }
    let part = dir.with_extension("part");
    let _ = std::fs::remove_dir_all(&part);
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data)).context("The download is not a zip file")?;
    zip.extract(&part).context("Could not unpack git")?;
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::rename(&part, &dir).context("Could not install git")?;
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/unit/platform/git/tests.rs"]
mod tests;
