//! Sound effects for the whole project: the sound bank (imported, split and edited sounds - saved in the project, listed in the
//! Library), one-shot playback, sound events on animation clips (Rig 2D and Animate), the timeline lane that edits them, the
//! Music > SOUNDS editor / splitter, and the Godot side (audio files + the event table the runtime script plays).
pub mod bank; pub mod fx; pub mod play; pub mod ui;
pub use bank::{bank, Pcm};
use serde::{Deserialize, Serialize};

/// Nanoseconds on one process-wide monotonic clock; the audio input and output callbacks stamp their buffers with it so a recording
/// can be lined up with what was playing (latency compensation).
pub fn now_ns() -> u64 { static T0: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new(); T0.get_or_init(std::time::Instant::now).elapsed().as_nanos() as u64 }

fn one() -> f32 { 1.0 }
/// A sound played at time `t` (seconds) of a clip. `vol` 0..2, `pitch` in semitones, `rand` = random pitch spread (+- semitones) per play.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SfxEvent { pub id: u32, pub t: f32, pub sound: u32, #[serde(default = "one")] pub vol: f32, #[serde(default)] pub pitch: f32, #[serde(default)] pub rand: f32 }

/// Events whose time lies in (from, to]; when `to < from` the clip wrapped around its end (`len`), so (from, len] and [0, to].
pub fn crossed<'a>(evs: &'a [SfxEvent], from: f32, to: f32, len: f32) -> impl Iterator<Item = &'a SfxEvent> {
    evs.iter().filter(move |e| if to >= from { e.t > from && e.t <= to } else { (e.t > from && e.t <= len + 1e-4) || e.t <= to })
}
/// Play every event crossed while the playhead moved from `from` to `to`.
pub fn trigger(evs: &[SfxEvent], from: f32, to: f32, len: f32) { for e in crossed(evs, from, to, len) { play::event(e); } }
/// Next free event id in a list.
pub fn next_id(evs: &[SfxEvent]) -> u32 { evs.iter().map(|e| e.id).max().unwrap_or(0) + 1 }

/// The Godot side of a set of clips: audio files (rendered with their edits, WAV) under `folder/`, and the table the runtime script reads
/// (`{"folder": .., "clips": {clip name: [{t, file, vol, pitch, rand}]}}`). `clips` = (exported animation name, events).
pub fn godot_table(clips: &[(String, &[SfxEvent])], folder: &str) -> Option<(serde_json::Value, Vec<(String, Vec<u8>)>)> {
    let mut files: Vec<(String, Vec<u8>)> = vec![]; let mut file_of: std::collections::HashMap<u32, String> = Default::default(); let mut out = serde_json::Map::new();
    let mut b = bank();
    for (name, evs) in clips { if evs.is_empty() { continue; } let mut list = vec![];
        for e in evs.iter() {
            let f = match file_of.get(&e.sound) { Some(f) => f.clone(), None => { let Some(p) = b.rendered(e.sound) else { continue }; let nm = b.get(e.sound).map(|s| s.name.clone()).unwrap_or_default();
                let f = format!("{}_{}.wav", slugify(&nm), e.sound); files.push((format!("{folder}/{f}"), bank::wav(&p))); file_of.insert(e.sound, f.clone()); f } };
            list.push(serde_json::json!({"t": e.t, "file": f, "vol": e.vol, "pitch": e.pitch, "rand": e.rand})); }
        if !list.is_empty() { out.insert(name.clone(), serde_json::Value::Array(list)); } }
    if out.is_empty() { None } else { Some((serde_json::json!({"folder": folder, "clips": out}), files)) }
}
pub fn slugify(s: &str) -> String { let r: String = s.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect(); let t = r.trim_matches('_').to_string(); if t.is_empty() { "sound".into() } else { t } }

#[cfg(test)]
mod tests {
    use super::*;
    fn ev(t: f32) -> SfxEvent { SfxEvent { id: 0, t, sound: 1, vol: 1.0, pitch: 0.0, rand: 0.0 } }
    #[test] fn crossing_and_wrap() {
        let e = vec![ev(0.0), ev(0.5), ev(1.0)];
        assert_eq!(crossed(&e, 0.4, 0.6, 1.0).count(), 1);
        assert_eq!(crossed(&e, 0.9, 0.1, 1.0).map(|x| x.t).collect::<Vec<_>>(), vec![0.0, 1.0]);   // wrapped: end and start both fire once
        assert_eq!(crossed(&e, -0.001, 0.0, 1.0).count(), 1);   // starting playback fires an event at 0
    }
}
