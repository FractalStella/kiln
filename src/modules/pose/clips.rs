use std::{collections::BTreeMap, path::PathBuf, sync::Mutex};

pub type PoseV = Vec<[f32; 3]>;
pub type Keys = Vec<(f32, PoseV)>;

#[derive(Default, Clone)]
pub struct ClipState {
    pub loaded: bool,
    pub poses: BTreeMap<String, PoseV>,
    pub clips: BTreeMap<String, Keys>,
    pub name: String,
    pub keys: Keys,
    pub t: f32,
    pub clip_name: String,
    pub msg: String,
    pub copied: Option<PoseV>,
}

pub static STATE: Mutex<Option<ClipState>> = Mutex::new(None);

fn dir() -> Option<PathBuf> {
    crate::shell::data_dir(cfg!(test))
        .or_else(|| if cfg!(test) { Some(std::env::temp_dir().join("kiln-pose-test")) } else { None })
        .map(|d| d.join("pose"))
}

pub fn load_all() -> (BTreeMap<String, PoseV>, BTreeMap<String, Keys>) {
    let d = dir();
    let rd = |f: &str| d.as_ref().and_then(|d| std::fs::read_to_string(d.join(f)).ok());
    (
        rd("library.json").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default(),
        rd("clips.json").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default(),
    )
}
pub fn save_all(poses: &BTreeMap<String, PoseV>, clips: &BTreeMap<String, Keys>) -> Result<(), String> {
    let d = dir().ok_or("No data folder")?;
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    crate::util::save_file(d.join("library.json"), serde_json::to_string_pretty(poses).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    crate::util::save_file(d.join("clips.json"), serde_json::to_string_pretty(clips).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// Keys sorted by time with equal times merged; at least one key is needed.
pub fn clean(keys: &Keys) -> Keys {
    let mut k = keys.clone();
    k.sort_by(|a, b| a.0.total_cmp(&b.0));
    k.dedup_by(|b, a| (a.0 - b.0).abs() < 1e-4);
    k
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/pose/clips/tests.rs"]
mod tests;
