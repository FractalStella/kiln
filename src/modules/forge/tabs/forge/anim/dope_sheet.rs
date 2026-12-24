//! An animation as Forge shows it (tracks, keys, easing), and what the Animation panel remembers between frames.
use super::*;
use crate::ui::timeline::{Shape, Timeline};
use std::collections::BTreeSet;

pub const EASES: [(&str, f32); 6] = [
    ("Step (hold the value)", 0.0),
    ("Linear", 1.0),
    ("Ease in", 2.0),
    ("Ease out", 0.5),
    ("Ease in and out", -2.0),
    ("Ease out and in", -0.5),
];

/// Godot's track types that this panel treats differently (`Animation.TrackType`).
pub mod kind {
    pub const VALUE: i64 = 0;
    pub const POSITION: i64 = 1;
    pub const ROTATION: i64 = 2;
    pub const SCALE: i64 = 3;
    pub const BLEND_SHAPE: i64 = 4;
    pub const METHOD: i64 = 5;
    pub const BEZIER: i64 = 6;
    pub const SOUND: i64 = 7;
    pub const ANIMATION: i64 = 8;
}

/// What an animation does when it ends (`Animation.LoopMode`).
pub mod ending {
    pub const ONCE: i64 = 0;
    pub const LOOP: i64 = 1;
    pub const PING_PONG: i64 = 2;
}

/// Frames per second of an animation without a step of its own.
const FPS_WITHOUT_STEP: f32 = 60.0;
const FPS_MOST: f32 = 240.0;

/// How far along the way to the next key's value `t` of the way in time is (Godot's `ease`).
pub fn ease_curve(t: f32, curve: f32) -> f32 {
    let x: f32 = t.clamp(0.0, 1.0);
    if curve == 0.0 {
        return 0.0;
    }
    if curve > 0.0 {
        if curve < 1.0 { 1.0 - (1.0 - x).powf(1.0 / curve) } else { x.powf(curve) }
    } else if x < 0.5 {
        (x * 2.0).powf(-curve) * 0.5
    } else {
        (1.0 - (1.0 - (x - 0.5) * 2.0).powf(-curve)) * 0.5 + 0.5
    }
}

pub fn ms(time: f32) -> i32 {
    (time * 1000.0).round() as i32
}

/// A key by its track and its time in thousandths of a second: unlike its number, that stays when others are added.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct KeyId {
    pub track: usize,
    pub ms: i32,
}

#[derive(Clone, Debug, Default)]
pub struct Key {
    pub time: f32,
    /// The value as Godot writes it.
    pub text: String,
    pub ease: f32,
    /// A bezier key's handles from the key: in (time, value), then out.
    pub handles: [f32; 4],
}

#[derive(Clone, Debug, Default)]
pub struct Track {
    /// The node from the player's root and the property, as Godot writes them.
    pub path: String,
    pub kind: i64,
    pub on: bool,
    pub interp: i64,
    pub update: i64,
    pub keys: Vec<Key>,
}

impl Track {
    fn read(track: &Value) -> Track {
        let number = |v: &Value| v.as_f64().unwrap_or(0.0) as f32;
        let keys = track["k"].as_array().into_iter().flatten().enumerate();
        let keys = keys.map(|(i, time)| Key {
            time: number(time),
            text: match track["s"][i].as_str() {
                Some(text) => text.to_string(),
                None => track["kv"][i].as_f64().map(|v| v.to_string()).unwrap_or_default(),
            },
            ease: track["kt"][i].as_f64().unwrap_or(1.0) as f32,
            handles: [0, 1, 2, 3].map(|part| number(&track["h"][i][part])),
        });
        Track {
            path: track["p"].as_str().unwrap_or("").to_string(),
            kind: track["t"].as_i64().unwrap_or(0),
            on: track["on"].as_bool() != Some(false),
            interp: track["interp"].as_i64().unwrap_or(1),
            update: track["update"].as_i64().unwrap_or(0),
            keys: keys.collect(),
        }
    }

    /// The node it moves, from the player's root.
    pub fn node(&self) -> &str {
        self.path.split(':').next().unwrap_or("")
    }

    /// A key of it calls or plays something, so its value has to be given.
    pub fn asks(&self) -> bool {
        matches!(self.kind, kind::METHOD | kind::SOUND | kind::ANIMATION)
    }

    /// Its value jumps at each key instead of moving there.
    pub fn jumps(&self) -> bool {
        self.kind != kind::BEZIER && (self.interp == 0 || (self.kind == kind::VALUE && self.update == 1))
    }

    pub fn shape(&self, key: &Key) -> Shape {
        match self.kind {
            kind::BEZIER => Shape::Round,
            _ if self.asks() || self.jumps() || key.ease == 0.0 => Shape::Square,
            _ => Shape::Diamond,
        }
    }

    pub fn find(&self, ms_at: i32) -> Option<usize> {
        self.keys.iter().position(|key| ms(key.time) == ms_at)
    }

    /// Its keys as numbers with the name of their type, when every key has the same parts.
    pub fn numbers(&self) -> Option<(String, Vec<Vec<f32>>)> {
        let all: Option<Vec<(String, Vec<f32>)>> = self.keys.iter().map(|key| parts_of(&key.text)).collect();
        let all = all?;
        let (head, first) = all.first()?.clone();
        let same = all.iter().all(|(name, parts)| *name == head && parts.len() == first.len());
        same.then(|| (head, all.into_iter().map(|(_, parts)| parts).collect()))
    }
}

#[derive(Clone, Debug, Default)]
pub struct Clip {
    pub name: String,
    pub length: f32,
    pub fps: f32,
    pub ending: i64,
    pub tracks: Vec<Track>,
}

impl Clip {
    /// Whether the tracks both have are the same ones, so a track's place still means that track.
    fn continues(&self, before: &Clip) -> bool {
        let same = |(now, was): (&Track, &Track)| now.path == was.path && now.kind == was.kind;
        self.tracks.iter().zip(&before.tracks).all(same)
    }

    /// The places of the tracks of the same node before and after the one at `index`, whatever stands between them.
    pub fn beside(&self, index: usize) -> (Option<usize>, Option<usize>) {
        let same = |at: &usize| self.tracks[*at].node() == self.tracks[index].node();
        ((0..index).rev().find(same), (index + 1..self.tracks.len()).find(same))
    }

    /// Whether any of `keys` has an easing: only a value that moves to the next key's does, and a bezier track has handles.
    pub fn eases(&self, keys: &BTreeSet<KeyId>) -> bool {
        let eases = |track: &Track| !track.asks() && track.kind != kind::BEZIER;
        keys.iter().any(|id| self.tracks.get(id.track).is_some_and(eases))
    }

    pub fn read(animation: &Value) -> Clip {
        let step = animation["step"].as_f64().unwrap_or(0.0) as f32;
        Clip {
            name: animation["n"].as_str().unwrap_or("").to_string(),
            length: animation["len"].as_f64().unwrap_or(1.0) as f32,
            fps: if step > 0.0 { (1.0 / step).clamp(1.0, FPS_MOST) } else { FPS_WITHOUT_STEP },
            ending: animation["loop_mode"].as_i64().unwrap_or(0),
            tracks: animation["tracks"].as_array().into_iter().flatten().map(Track::read).collect(),
        }
    }

    pub fn key(&self, id: KeyId) -> Option<&Key> {
        let track = self.tracks.get(id.track)?;
        track.keys.get(track.find(id.ms)?)
    }

    /// The times of its keys, in order.
    pub fn times(&self) -> Vec<f32> {
        let mut times: Vec<f32> = self.tracks.iter().flat_map(|track| track.keys.iter().map(|key| key.time)).collect();
        times.sort_by(f32::total_cmp);
        times.dedup();
        times
    }

    /// The keys as the engine counts them: `[[track, key], ...]`.
    pub fn places(&self, keys: &BTreeSet<KeyId>) -> Value {
        let place = |id: &KeyId| Some(json!([id.track, self.tracks.get(id.track)?.find(id.ms)?]));
        Value::Array(keys.iter().filter_map(place).collect())
    }

    /// `keys` after a move of `by` seconds.
    pub fn after(&self, keys: &BTreeSet<KeyId>, by: f32) -> BTreeSet<KeyId> {
        keys.iter().filter_map(|id| Some(KeyId { ms: ms(self.key(*id)?.time + by), ..*id })).collect()
    }

    /// How far of `by` seconds `keys` can move together and stay inside the clip.
    pub fn room(&self, keys: &BTreeSet<KeyId>, by: f32) -> f32 {
        let times = || keys.iter().filter_map(|id| self.key(*id)).map(|key| key.time);
        let first = times().fold(f32::MAX, f32::min);
        let last = times().fold(f32::MIN, f32::max);
        if first > last {
            return 0.0;
        }
        // A key beyond the end, of a clip that was made shorter, can only come back.
        by.min((self.length - last).max(0.0)).max(-first)
    }

    /// The time `dt` seconds after `time` while it plays, whether it then plays backwards, and whether it goes on.
    pub fn play_on(&self, time: f32, back: bool, dt: f32) -> (f32, bool, bool) {
        let length = self.length.max(0.001);
        match self.ending {
            ending::PING_PONG => {
                let next = if back { time - dt } else { time + dt };
                if next > length {
                    ((2.0 * length - next).max(0.0), true, true)
                } else if next < 0.0 {
                    ((-next).min(length), false, true)
                } else {
                    (next, back, true)
                }
            }
            ending::LOOP => ((time + dt) % length, false, true),
            _ if time + dt >= length => (length, false, false),
            _ => (time + dt, false, true),
        }
    }
}

/// Splits a value as Godot writes it into its type and its numbers: `Vector2(1, 2)`, or a bare number.
pub fn parts_of(text: &str) -> Option<(String, Vec<f32>)> {
    let text = text.trim();
    if let Ok(number) = text.parse::<f32>() {
        return Some((String::new(), vec![number]));
    }
    let (head, rest) = text.split_once('(')?;
    if !matches!(head, "Vector2" | "Vector3" | "Vector4" | "Vector2i" | "Vector3i" | "Color") {
        return None;
    }
    let numbers: Option<Vec<f32>> = rest.strip_suffix(')')?.split(',').map(|part| part.trim().parse::<f32>().ok()).collect();
    let numbers = numbers?;
    if numbers.is_empty() || numbers.len() > 4 {
        return None;
    }
    Some((head.to_string(), numbers))
}

/// The reverse of `parts_of`.
pub fn text_of(head: &str, numbers: &[f32]) -> String {
    let show = |v: &f32| -> String {
        let text = format!("{v:.4}");
        let text = text.trim_end_matches('0').trim_end_matches('.');
        if text.is_empty() || text == "-" || text == "-0" { "0".into() } else { text.to_string() }
    };
    if head.is_empty() {
        return numbers.first().map(show).unwrap_or_default();
    }
    let whole = head.ends_with('i');
    let parts: Vec<String> = numbers.iter().map(|v| if whole { format!("{}", v.round() as i64) } else { show(v) }).collect();
    format!("{head}({})", parts.join(", "))
}

pub fn part_name(head: &str, index: usize) -> &'static str {
    match head {
        "" => "Value",
        "Color" => ["R", "G", "B", "A"][index.min(3)],
        _ => ["X", "Y", "Z", "W"][index.min(3)],
    }
}

/// What a track changes, in words.
pub fn track_name(track: &Track) -> String {
    let property = track.path.split_once(':').map_or("", |(_, property)| property);
    let of_bone = |what: &str| if property.is_empty() { format!("{what} (3D)") } else { format!("{property} {what}") };
    match track.kind {
        kind::METHOD => "call a method".to_string(),
        kind::SOUND => "play sound".to_string(),
        kind::ANIMATION => "play animation".to_string(),
        kind::POSITION => of_bone("position"),
        kind::ROTATION => of_bone("rotation"),
        kind::SCALE => of_bone("size"),
        kind::BEZIER => format!("{property} (bezier)"),
        _ => property.to_string(),
    }
}

/// The scene path of a node a track names from the parent of `player`.
pub fn from_root(player: &str, relative: &str) -> String {
    let mut parts: Vec<&str> = player.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    parts.pop();
    for piece in relative.split('/') {
        match piece {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    if parts.is_empty() { ".".into() } else { parts.join("/") }
}

/// A move of the selected keys, shown before the engine has made it.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Moving {
    pub by: f32,
    pub sent: bool,
}

/// The clip's length, speed and end while they are being changed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Draft {
    pub length: f32,
    pub fps: f32,
    pub ending: i64,
    pub sent: bool,
}

/// A part of the curves that is being dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Held {
    /// One number of a key's value.
    Value { key: KeyId, part: usize, value: f32 },
    /// A bezier key's handle, `(time, value)` from the key.
    Handle { key: KeyId, out: bool, at: (f32, f32) },
}

/// What the timeline was right-clicked on.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub enum Clicked {
    #[default]
    Nothing,
    Keys,
    Track(usize),
}

pub struct Dope {
    pub timeline: Timeline,
    pub picked: BTreeSet<KeyId>,
    pub moving: Option<Moving>,
    pub draft: Option<Draft>,
    pub held: Option<Held>,
    /// Playing backwards, on the way back of a ping-pong.
    pub back: bool,
    pub curves: bool,
    /// Auto-key: moving, turning or resizing a node keys it.
    pub record: bool,
    /// The chosen track, and the selected node it was chosen with: selecting another node lets go of it.
    pub track: Option<(usize, String)>,
    /// The nodes whose tracks are folded away.
    pub folded: HashSet<String>,
    pub find: String,
    pub owns_delete: bool,
    pub new_name: String,
    /// The selected key's fields while they are edited: which key and value they are for, its time and its numbers.
    pub edit: Option<(String, f32, Vec<f32>)>,
    /// The track a key is being added to that needs a value, and the value.
    pub asking: Option<(usize, String)>,
    /// The animation being renamed, and its new name.
    pub renaming: Option<(String, String)>,
    pub clicked: Clicked,
    /// The animation shown was just made or renamed, and the engine's list does not have it yet.
    pub awaited: bool,
}

impl Default for Dope {
    fn default() -> Self {
        Dope {
            timeline: Timeline::new("forge_timeline"),
            picked: BTreeSet::new(),
            moving: None,
            draft: None,
            held: None,
            back: false,
            curves: false,
            record: false,
            track: None,
            folded: HashSet::new(),
            find: String::new(),
            owns_delete: false,
            new_name: String::new(),
            edit: None,
            asking: None,
            renaming: None,
            clicked: Clicked::Nothing,
            awaited: false,
        }
    }
}

impl Dope {
    /// Another animation is shown, or its tracks changed places: nothing is selected or half done in it.
    pub fn let_go(&mut self) {
        self.picked.clear();
        (self.moving, self.draft, self.held, self.track, self.edit, self.asking) = (None, None, None, None, None, None);
    }

    /// The engine sent the animation again, as `clip`: what was sent is in it, and keys that are gone are not selected.
    pub fn settle(&mut self, before: Option<&Clip>, clip: Option<&Clip>) {
        self.awaited = false;
        // Keys and tracks are known by their place, so an undo that moved or removed a track lets go of them. New tracks come last.
        if let (Some(before), Some(clip)) = (before, clip)
            && !clip.continues(before)
        {
            self.let_go();
        }
        if let Some(moving) = self.moving.filter(|moving| moving.sent) {
            if let Some(before) = before {
                self.picked = before.after(&self.picked, moving.by);
            }
            self.moving = None;
        }
        self.draft = self.draft.filter(|draft| !draft.sent);
        self.picked.retain(|id| clip.is_some_and(|clip| clip.key(*id).is_some()));
    }

    /// Selects only `keys`; with `add` puts them in the selection, or takes them out when they are all in it.
    pub fn pick(&mut self, keys: Vec<KeyId>, add: bool) {
        if add && self.has(&keys) {
            self.picked.retain(|id| !keys.contains(id));
            return;
        }
        if !add {
            self.picked.clear();
        }
        self.picked.extend(keys);
    }

    pub fn has(&self, keys: &[KeyId]) -> bool {
        keys.iter().all(|id| self.picked.contains(id))
    }

    /// Where `key` is shown: moved along while the selected keys are dragged.
    pub fn time(&self, id: KeyId, key: &Key) -> f32 {
        let by = self.moving.filter(|_| self.picked.contains(&id)).map_or(0.0, |moving| moving.by);
        key.time + by
    }
}

impl Engine {
    /// The animation shown, as the engine last sent it.
    pub(super) fn anim_clip(&self) -> Option<Clip> {
        self.anims.as_array()?.iter().find(|a| a["n"].as_str() == Some(&self.anim_cur)).map(Clip::read)
    }

    /// The engine's list of animations came.
    pub(super) fn anims_came(&mut self, anims: Value) {
        let before = self.anim_clip();
        self.anims = anims;
        let now = self.anim_clip();
        self.xf.x.dope.settle(before.as_ref(), now.as_ref());
    }

    /// Moves the playhead while the animation plays in the view.
    pub(super) fn anim_tick(&mut self, ctx: &egui::Context) {
        const SEEK_EVERY: Duration = Duration::from_millis(30);
        if !self.anim_play {
            return;
        }
        let Some(clip) = self.anim_clip() else {
            self.anim_play = false;
            return;
        };
        let dt = ctx.input(|i| i.stable_dt);
        let (time, back, on) = clip.play_on(self.anim_time, self.xf.x.dope.back, dt);
        (self.anim_time, self.xf.x.dope.back, self.anim_play) = (time, back, on);
        if !on || self.anim_sent.elapsed() > SEEK_EVERY {
            self.anim_sent = Instant::now();
            self.call("anim_seek", json!([self.anim_for, self.anim_cur, time]), Rk::Quiet);
        }
        ctx.request_repaint();
    }

    /// The property the tool in hand changes.
    pub(super) fn tool_property(&self) -> &'static str {
        match self.xf.tool {
            2 => "rotation",
            3 => "scale",
            _ => "position",
        }
    }

    pub(super) fn record_keys(&mut self) {
        if !self.xf.x.dope.record || self.anim_for.is_empty() || self.anim_cur.is_empty() {
            return;
        }
        let (player, animation, property) = (self.anim_for.clone(), self.anim_cur.clone(), self.tool_property());
        for target in self.selected_paths().into_iter().filter(|target| *target != player) {
            self.call("anim_key", json!([player, animation, target, property, self.anim_time]), Rk::Quiet);
        }
        self.call("anims", json!([player]), Rk::Anims);
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/anim/dope_sheet/tests.rs"]
mod tests;
