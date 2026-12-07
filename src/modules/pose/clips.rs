use std::{collections::BTreeMap, path::PathBuf, sync::Mutex};

pub type PoseV = Vec<[f32; 3]>;
pub type Keys = Vec<(f32, PoseV)>;

#[derive(Default, Clone)]
pub struct ClipState {
    pub loaded: bool,
    pub from: Option<PathBuf>,
    pub poses: BTreeMap<String, PoseV>,
    pub clips: BTreeMap<String, Keys>,
    pub name: String,
    pub keys: Keys,
    pub t: f32,
    pub clip_name: String,
    pub msg: String,
    pub copied: Option<PoseV>,
    pub playing: bool,
}

pub fn pose_at(keys: &Keys, at: f32) -> Option<PoseV> {
    use glam::{EulerRot, Quat};
    let keys = clean(keys);
    let last = keys.last()?;
    if at >= last.0 {
        return Some(last.1.clone());
    }
    let next = keys.iter().position(|k| k.0 > at).unwrap_or(0);
    if next == 0 {
        return Some(keys[0].1.clone());
    }
    let (a, b) = (&keys[next - 1], &keys[next]);
    let share = ((at - a.0) / (b.0 - a.0).max(1e-6)).clamp(0.0, 1.0);
    let turn = |d: [f32; 3]| Quat::from_euler(EulerRot::YXZ, d[1].to_radians(), d[0].to_radians(), d[2].to_radians());
    Some(
        (0..a.1.len().max(b.1.len()))
            .map(|joint| {
                let from = turn(a.1.get(joint).copied().unwrap_or_default());
                let to = turn(b.1.get(joint).copied().unwrap_or_default());
                let (y, x, z) = from.slerp(to, share).to_euler(EulerRot::YXZ);
                [x.to_degrees(), y.to_degrees(), z.to_degrees()]
            })
            .collect(),
    )
}

pub fn with_character(mut file: serde_json::Value, state: Option<&ClipState>) -> serde_json::Value {
    if let Some(state) = state {
        file["poses"] = serde_json::to_value(&state.poses).unwrap_or_default();
        file["clips"] = serde_json::to_value(&state.clips).unwrap_or_default();
    }
    file
}

pub fn take_from_character(file: &serde_json::Value, state: &mut ClipState) -> usize {
    let mut added = 0;
    if let Ok(poses) = serde_json::from_value::<BTreeMap<String, PoseV>>(file["poses"].clone()) {
        for (name, pose) in poses {
            added += usize::from(state.poses.entry(name).or_insert(pose.clone()) == &pose);
        }
    }
    if let Ok(clips) = serde_json::from_value::<BTreeMap<String, Keys>>(file["clips"].clone()) {
        for (name, keys) in clips {
            added += usize::from(state.clips.entry(name).or_insert(keys.clone()) == &keys);
        }
    }
    added
}

pub static STATE: Mutex<Option<ClipState>> = Mutex::new(None);

fn dir() -> Option<PathBuf> {
    let shared = crate::shell::data_dir(cfg!(test))
        .or_else(|| if cfg!(test) { Some(std::env::temp_dir().join("kiln-pose-test")) } else { None })
        .map(|d| d.join("pose"));
    crate::workspace::library_dir(shared, "pose")
}

pub fn forget_if_moved() {
    if let Ok(mut held) = STATE.lock()
        && held.as_ref().is_some_and(|s| s.from != dir())
    {
        *held = None;
    }
}

pub fn library_folder() -> Option<PathBuf> {
    dir()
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
    crate::util::files::save_file(d.join("library.json"), serde_json::to_string_pretty(poses).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    crate::util::files::save_file(d.join("clips.json"), serde_json::to_string_pretty(clips).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}

/// Keys resampled at a fixed frame rate; `smooth` eases in and out between the original keys.
pub fn sample(keys: &Keys, fps: u32, smooth: bool) -> Keys {
    let k = clean(keys);
    let (Some(first), Some(last)) = (k.first(), k.last()) else { return k };
    if k.len() < 2 {
        return k;
    }
    let step = 1.0 / fps.clamp(1, 240) as f32;
    let mut out = vec![];
    let mut t = first.0;
    loop {
        let at = if smooth {
            let next = k.iter().position(|x| x.0 >= t).unwrap_or(k.len() - 1).max(1);
            let (t0, t1) = (k[next - 1].0, k[next].0);
            let f = ((t - t0) / (t1 - t0).max(1e-6)).clamp(0.0, 1.0);
            t0 + f * f * (3.0 - 2.0 * f) * (t1 - t0)
        } else {
            t
        };
        if let Some(p) = pose_at(&k, at) {
            out.push((t, p));
        }
        if t >= last.0 {
            break;
        }
        t = (t + step).min(last.0);
    }
    out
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
