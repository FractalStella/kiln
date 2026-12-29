//! The saved poses a cutscene can use: `library.json` in the project's pose library, a name for the turns of the bones
//! in `BONES`, in degrees.
use std::{collections::BTreeMap, path::Path, path::PathBuf};

pub type Pose = Vec<[f32; 3]>;

fn folder() -> Option<PathBuf> {
    let shared = crate::shell::data_dir(cfg!(test)).map(|data| data.join("pose"));
    crate::workspace::library_dir(shared, "pose")
}

pub fn saved() -> BTreeMap<String, Pose> {
    folder().map(|folder| read(&folder)).unwrap_or_default()
}

fn read(folder: &Path) -> BTreeMap<String, Pose> {
    std::fs::read_to_string(folder.join("library.json")).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/gfx3d/humanoid/poses/tests.rs"]
mod tests;
