use std::{collections::BTreeMap, path::PathBuf, sync::Mutex};

pub type PoseV = Vec<[f32; 3]>;
pub type Keys = Vec<(f32, PoseV)>;

#[derive(Default, Clone)]
pub struct ClipState { pub loaded: bool, pub poses: BTreeMap<String, PoseV>, pub clips: BTreeMap<String, Keys>, pub name: String, pub keys: Keys, pub t: f32, pub clip_name: String, pub msg: String, pub copied: Option<PoseV> }

pub static STATE: Mutex<Option<ClipState>> = Mutex::new(None);

fn dir() -> Option<PathBuf> { crate::shell::data_dir(cfg!(test)).or_else(|| if cfg!(test) { Some(std::env::temp_dir().join("kiln-pose-test")) } else { None }).map(|d| d.join("pose")) }

pub fn load_all() -> (BTreeMap<String, PoseV>, BTreeMap<String, Keys>) {
    let d = dir(); let rd = |f: &str| d.as_ref().and_then(|d| std::fs::read_to_string(d.join(f)).ok());
    (rd("library.json").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default(), rd("clips.json").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default())
}
pub fn save_all(poses: &BTreeMap<String, PoseV>, clips: &BTreeMap<String, Keys>) -> Result<(), String> {
    let d = dir().ok_or("No data folder")?; std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    std::fs::write(d.join("library.json"), serde_json::to_string_pretty(poses).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    std::fs::write(d.join("clips.json"), serde_json::to_string_pretty(clips).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// Keys sorted by time with equal times merged; at least one key is needed.
pub fn clean(keys: &Keys) -> Keys { let mut k = keys.clone(); k.sort_by(|a, b| a.0.total_cmp(&b.0)); k.dedup_by(|b, a| (a.0 - b.0).abs() < 1e-4); k }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn library_roundtrip_and_clean() {
        let mut poses = BTreeMap::new(); poses.insert("wave".to_string(), vec![[1.0, 2.0, 3.0]; 17]); let mut clips = BTreeMap::new(); clips.insert("c".to_string(), vec![(0.5, vec![[0.0; 3]; 17]), (0.0, vec![[1.0; 3]; 17])]);
        save_all(&poses, &clips).unwrap(); let (p, c) = load_all(); assert_eq!(p["wave"][3], [1.0, 2.0, 3.0]); assert_eq!(c["c"].len(), 2);
        let k = clean(&vec![(1.0, vec![]), (0.0, vec![]), (1.00001, vec![])]); assert_eq!(k.len(), 2); assert!(k[0].0 < k[1].0);
    }
}
