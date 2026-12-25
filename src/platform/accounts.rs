//! The accounts Kiln puts games online with (GitHub, itch.io, Steam) and what Git Tracker remembers for each project.
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    io::Write as _,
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
    pub oauth_client: String,
    pub steamcmd: String,
    pub token: String,
    pub login: String,
    pub itch_key: String,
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
fn stored() -> Cfg {
    file().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
pub fn load() -> Cfg {
    let mut c = stored();
    c.token = crate::secret::open(&c.token);
    c.itch_key = crate::secret::open(&c.itch_key);
    c
}
pub fn save(c: &Cfg) {
    let before = stored();
    let mut sealed = c.clone();
    let was = (crate::secret::open(&before.token), crate::secret::open(&before.itch_key));
    sealed.token = crate::secret::seal("github", &c.token, &before.token);
    sealed.itch_key = crate::secret::seal("itch", &c.itch_key, &before.itch_key);
    // Said once for each new key, not at every save.
    for (whose, stored, key, was) in [("GitHub", &sealed.token, &c.token, was.0), ("itch.io", &sealed.itch_key, &c.itch_key, was.1)] {
        if !crate::secret::only_this_session(stored) || *key == was {
            continue;
        }
        let why = if cfg!(windows) {
            format!("Windows did not save your {whose} key, so Kiln forgets it when it closes. Set it again to try once more.")
        } else {
            format!(
                "No password store is running, so Kiln forgets your {whose} key when it closes. To have it saved, start GNOME Keyring or KWallet."
            )
        };
        crate::modules::notify(crate::modules::Level::Warn, why);
    }
    let Some(f) = file() else { return };
    if let Err(e) = write_cfg(&f, &sealed) {
        crate::modules::notify(crate::modules::Level::Error, format!("Git Tracker's settings could not be saved: {e:#}"));
    }
}

/// Swaps the settings in. The file is only for this user, and one that cannot be read is kept beside it.
fn write_cfg(f: &Path, c: &Cfg) -> Result<()> {
    let folder = f.parent().context("There is no folder for them")?;
    std::fs::create_dir_all(folder)?;
    if std::fs::read(f).is_ok_and(|old| serde_json::from_slice::<Cfg>(&old).is_err()) {
        std::fs::rename(f, f.with_file_name("config-unreadable.json"))?;
    }
    // tempfile makes it readable for its owner alone from the start, which `files::save_file` does not.
    let mut temp = tempfile::NamedTempFile::new_in(folder)?;
    temp.write_all(&serde_json::to_vec_pretty(c)?)?;
    temp.as_file().sync_all()?;
    temp.persist(f).map_err(|e| e.error)?;
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/unit/platform/accounts/tests.rs"]
mod tests;
