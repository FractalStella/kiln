//! What this Kiln is called and which versions it wants. Finding and installing new versions is in `updates/`.
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

// tools/release_preview.sh builds with KILN_VERSION=X.Y.Z-alpha.N so preview builds need no version commit.
pub const VERSION: &str = match option_env!("KILN_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase", from = "String")]
pub enum Channel {
    Stable,
    Beta,
}
impl From<String> for Channel {
    fn from(s: String) -> Channel {
        match s.as_str() {
            "alpha" | "beta" => Channel::Beta,
            _ => Channel::Stable,
        }
    }
}
impl Channel {
    pub const ALL: [Channel; 2] = [Channel::Stable, Channel::Beta];
    pub fn of(version: &str) -> Channel {
        if version.contains('-') { Channel::Beta } else { Channel::Stable }
    }
    pub fn label(self) -> &'static str {
        match self {
            Channel::Stable => "Stable",
            Channel::Beta => "Beta",
        }
    }
    pub fn about(self) -> &'static str {
        match self {
            Channel::Stable => "Finished releases only",
            Channel::Beta => "Beta builds and finished releases",
        }
    }
    pub fn glyph(self) -> &'static str {
        match self {
            Channel::Stable => "check",
            Channel::Beta => "star",
        }
    }
    pub fn colour(self) -> eframe::egui::Color32 {
        match self {
            Channel::Stable => crate::theme::SUCCESS,
            Channel::Beta => crate::theme::INFO,
        }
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

static EXE: OnceLock<Option<PathBuf>> = OnceLock::new();

/// Where this Kiln's program file is, read once at start-up. After an update has replaced the file, asking the system
/// again gives the old, deleted file on Linux ("kiln (deleted)"), so the restart and git's merge driver use this one.
pub fn own_exe() -> Option<PathBuf> {
    EXE.get_or_init(|| std::env::current_exe().ok().map(|p| strip_deleted(&p))).clone()
}
pub fn strip_deleted(exe: &Path) -> PathBuf {
    let text = exe.to_string_lossy();
    match text.strip_suffix(" (deleted)") {
        Some(live) => PathBuf::from(live),
        None => exe.to_path_buf(),
    }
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
    own_exe().map(|p| p.components().any(|c| c.as_os_str() == "target")).unwrap_or(true)
}
