//! Timeline rows for the keyed global environment (wind / gravity): they live in `Anim::params` under names `env:*` and are shown in the dope sheet
//! next to the Effects rows (the Effects key code in `fx_tracks` edits any `Anim::params` name, so move / delete / ease work for them too).
use super::{fx_tracks::FxRow, *};
use crate::rig::scene::{env_info, ENV_KEYS};

/// One row per keyed environment value of the current clip (nothing when none is keyed).
pub fn rows(app: &Rig2d) -> Vec<FxRow> {
    let Some(a) = app.cur_anim() else { return vec![] };
    ENV_KEYS.iter().filter(|k| a.params.get(k.1).is_some_and(|ks| !ks.is_empty())).map(|k| FxRow { label: format!("Scene: {}", k.2), name: Some(k.1.to_string()) }).collect()
}
/// label / range of an `env:*` name (used by the curve view)
pub fn info(name: &str) -> Option<(String, f32, f32)> { env_info(name).map(|(l, lo, hi)| (format!("Scene: {l}"), lo, hi)) }
