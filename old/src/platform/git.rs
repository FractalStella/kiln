//! Whether git is there, and how to get it: what the window that asks for it shows. Running git moved to `git/`. The
//! MinGit download is `tools::git` in `downloads/`; the rest moves with that window.
use anyhow::{Context, Result, anyhow, bail};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::Mutex;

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

#[cfg(test)]
#[path = "../../tests/unit/platform/git/tests.rs"]
mod tests;
