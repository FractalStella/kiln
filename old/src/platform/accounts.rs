//! What Git Tracker remembers for each project. Waits for the projects piece. The keys of GitHub and itch.io have moved to
//! `kiln_auth`.
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Task {
    pub text: String,
    pub done: bool,
}
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct ProjCfg {
    pub editor: String,
    pub itch: String,
    pub steam_app: String,
    /// The depot id each export preset uploads to, by the `slug` of its name.
    pub steam_depots: HashMap<String, String>,
    /// The one depot id there was for the whole game until December 2026. Read only.
    pub steam_depot: String,
    pub tasks: Vec<Task>,
    pub milestones: Vec<Task>,
    pub last_build: HashMap<String, String>,
    /// The places to put the game online that were added in the Release panel.
    pub places: Vec<String>,
}
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Cfg {
    pub projects: HashMap<String, ProjCfg>,
    pub elsewhere: HashMap<String, PathBuf>,
    /// Projects taken off the list. Their files stay.
    pub hidden: std::collections::BTreeSet<String>,
}

pub fn dir() -> Option<PathBuf> {
    crate::shell::data_dir(cfg!(test) || crate::dev_env("KILN_INPUT").is_ok() || crate::dev_env("KILN_SCENARIO").is_ok())
        .map(|d| d.join("projects"))
}
fn file() -> Option<PathBuf> {
    dir().map(|d| d.join("config.json"))
}
pub fn load() -> Cfg {
    file().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
pub fn save(c: &Cfg) {
    let Some(f) = file() else { return };
    if let Err(e) = write_cfg(&f, c) {
        crate::modules::notify(crate::modules::Level::Error, format!("Git Tracker's settings could not be saved: {e:#}"));
    }
}

/// Swaps the settings in. One that cannot be read is kept beside it.
fn write_cfg(f: &Path, c: &Cfg) -> Result<()> {
    if std::fs::read(f).is_ok_and(|old| serde_json::from_slice::<Cfg>(&old).is_err()) {
        std::fs::rename(f, f.with_file_name("config-unreadable.json"))?;
    }
    Ok(kiln_base::files::save_json(f, c)?)
}

#[cfg(test)]
#[path = "../../tests/unit/platform/accounts/tests.rs"]
mod tests;
