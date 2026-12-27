use super::{fx_tracks::FxRow, *};
use crate::gfx::rig2d::rig::scene::{ENV_KEYS, env_info};

pub fn rows(app: &Rig2d) -> Vec<FxRow> {
    let Some(a) = app.cur_anim() else { return vec![] };
    ENV_KEYS
        .iter()
        .filter(|k| a.params.get(k.1).is_some_and(|ks| !ks.is_empty()))
        .map(|k| FxRow { label: format!("Scene: {}", k.2), name: Some(k.1.to_string()), open: None })
        .collect()
}
pub fn info(name: &str) -> Option<(String, f32, f32)> {
    env_info(name).map(|(l, lo, hi)| (format!("Scene: {l}"), lo, hi))
}
