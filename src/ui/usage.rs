//! Feature usage: which buttons, menu entries and shortcuts are used in each module, and which are shown but never
//! used. Counted on this computer only, and only after the user said yes to the first-start question (owner,
//! 2026-12-20: local, plus an Export file a tester can send by hand; never uploaded). File > Feature usage shows it.
//!
//! Every egui widget reports its clicks as `OutputEvent::Clicked` with its label, so the shell's `collect` calls catch
//! every button without touching them. "Shown" comes from the kit's own buttons (`seen`), the only place a label is
//! known before it is clicked.

use eframe::egui;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The file in Kiln's data folder.
pub const FILE: &str = "usage.json";
/// The place for Kiln's own windows (Preferences, the palette, this dashboard), drawn on top of any module.
pub const KILN: &str = "kiln";
/// The place for the Home wall.
pub const HOME: &str = "home";
// Bounds the file: a module whose labels carry changing names (layers, files) stops adding new ones here.
const MAX_PER_PLACE: usize = 600;
const MAX_LABEL_CHARS: usize = 48;
// A longer gap between two frames means the user was away: it counts as this much at most.
const AWAY_AFTER: Duration = Duration::from_secs(30);
const SAVE_EVERY: Duration = Duration::from_secs(60);

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Data {
    /// When counting started (unix seconds).
    pub since: i64,
    /// Kiln's version that last wrote the file, so a merged report can say which betas it covers.
    pub version: String,
    /// By module id, `KILN` or `HOME`.
    pub places: BTreeMap<String, Place>,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Place {
    /// Times the user switched to it.
    pub opens: u64,
    /// Time spent looking at it, in seconds (gaps over `AWAY_AFTER` count as that).
    pub seconds: f64,
    /// Used features by label.
    pub used: BTreeMap<String, Count>,
    /// Labels of the kit's buttons that were shown here, used or not.
    pub seen: BTreeSet<String>,
}

#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq)]
#[serde(default)]
pub struct Count {
    pub clicks: u64,
    /// Runs from the keyboard (the tab's action keys).
    pub keys: u64,
    /// Last use (unix seconds).
    pub last: i64,
}

impl Count {
    pub fn total(&self) -> u64 {
        self.clicks + self.keys
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Click,
    Keys,
}

impl Place {
    /// Shown but never used, sorted.
    pub fn never_used(&self) -> Vec<&str> {
        self.seen.iter().filter(|l| !self.used.contains_key(*l)).map(String::as_str).collect()
    }

    fn has_room(&self, label: &str) -> bool {
        self.used.contains_key(label) || self.seen.contains(label) || self.used.len() + self.seen.len() < MAX_PER_PLACE
    }
}

impl Data {
    pub fn new(now: i64) -> Data {
        Data { since: now, version: crate::update::VERSION.to_string(), places: BTreeMap::new() }
    }

    pub fn place(&mut self, id: &str) -> &mut Place {
        self.places.entry(id.to_string()).or_default()
    }

    /// Counts one use; `label` must already be cleaned (`clean_label`).
    pub fn record(&mut self, place: &str, label: &str, how: How, now: i64) {
        let p = self.place(place);
        if !p.has_room(label) {
            return;
        }
        let c = p.used.entry(label.to_string()).or_default();
        match how {
            How::Click => c.clicks += 1,
            How::Keys => c.keys += 1,
        }
        c.last = c.last.max(now);
    }

    pub fn see(&mut self, place: &str, label: &str) {
        let p = self.place(place);
        if !p.seen.contains(label) && p.has_room(label) {
            p.seen.insert(label.to_string());
        }
    }

    /// Adds another report (a tester's export) to this one.
    pub fn merge(&mut self, other: &Data) {
        if self.since == 0 || (other.since != 0 && other.since < self.since) {
            self.since = other.since;
        }
        for (id, o) in &other.places {
            let p = self.place(id);
            p.opens += o.opens;
            p.seconds += o.seconds;
            for (label, c) in &o.used {
                let mine = p.used.entry(label.clone()).or_default();
                mine.clicks += c.clicks;
                mine.keys += c.keys;
                mine.last = mine.last.max(c.last);
            }
            p.seen.extend(o.seen.iter().cloned());
        }
    }
}

/// A widget label as a feature name: icon characters and shortcuts dropped, digits folded to `#` so "Layer 3" and
/// "Layer 12" are one feature. None when nothing readable is left.
pub fn clean_label(raw: &str) -> Option<String> {
    let (text, _) = crate::theme::split_keys(raw);
    let text = text.split(" (").next().unwrap_or(text);
    let mut out = String::new();
    let mut last_digit = false;
    for ch in text.chars() {
        // Private use area: KilnIcons glyphs inside a label.
        if ('\u{e000}'..='\u{f8ff}').contains(&ch) {
            continue;
        }
        if ch.is_ascii_digit() {
            if !last_digit {
                out.push('#');
            }
            last_digit = true;
            continue;
        }
        last_digit = false;
        if ch.is_whitespace() {
            if !out.ends_with(' ') {
                out.push(' ');
            }
        } else if !ch.is_control() {
            out.push(ch);
        }
    }
    let out: String = out.trim().chars().take(MAX_LABEL_CHARS).collect();
    out.chars().any(char::is_alphabetic).then_some(out)
}

struct Live {
    dir: Option<PathBuf>,
    data: Data,
    dirty: bool,
    saved: Instant,
    // Labels shown this pass, by viewport, until `collect` files them under a place.
    shown: HashMap<egui::ViewportId, BTreeSet<String>>,
    // Click events already counted in a viewport's current pass: (pass number, events read).
    read: HashMap<egui::ViewportId, (u64, usize)>,
    place: String,
    tick: Option<Instant>,
}

static ON: AtomicBool = AtomicBool::new(false);
static LIVE: Mutex<Option<Live>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Live) -> R) -> Option<R> {
    LIVE.lock().ok()?.as_mut().map(f)
}

/// Loads the counts from Kiln's data folder (none in test runs) and starts counting if `on`.
pub fn start(dir: Option<&Path>, on: bool) {
    let data = dir
        .and_then(|d| std::fs::read(d.join(FILE)).ok())
        .and_then(|b| serde_json::from_slice::<Data>(&b).ok())
        .unwrap_or_else(|| Data::new(crate::util::time::unix_now()));
    let live = Live {
        dir: dir.map(Path::to_path_buf),
        data,
        dirty: false,
        saved: Instant::now(),
        shown: HashMap::new(),
        read: HashMap::new(),
        place: String::new(),
        tick: None,
    };
    if let Ok(mut g) = LIVE.lock() {
        *g = Some(live);
    }
    ON.store(on && dir.is_some(), Ordering::Relaxed);
}

pub fn is_on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Turns counting on or off; what was counted stays until `reset`.
pub fn set_on(on: bool) {
    let has_dir = with(|l| {
        l.tick = None;
        l.dir.is_some()
    })
    .unwrap_or(false);
    ON.store(on && has_dir, Ordering::Relaxed);
}

/// Notes a kit button's label as shown (cheap when counting is off).
pub fn seen(ui: &egui::Ui, label: &str) {
    if !is_on() {
        return;
    }
    let Some(label) = clean_label(label) else { return };
    let vp = ui.ctx().viewport_id();
    with(|l| l.shown.entry(vp).or_default().insert(label));
}

/// Files this viewport's clicks and shown labels since the last call under `place`. The shell calls it after each
/// part of the window it draws, so clicks in Kiln's own windows do not count for the module under them.
pub fn collect(ctx: &egui::Context, place: &str) {
    if !is_on() {
        return;
    }
    let vp = ctx.viewport_id();
    let pass = ctx.cumulative_pass_nr();
    let now = crate::util::time::unix_now();
    // Events before `done` were counted by an earlier call in this pass.
    let done = with(|l| match l.read.get(&vp) {
        Some((p, n)) if *p == pass => *n,
        _ => 0,
    })
    .unwrap_or(0);
    let (labels, total) = ctx.output(|o| {
        let labels: Vec<String> = o
            .events
            .iter()
            .skip(done)
            .filter_map(|e| match e {
                egui::output::OutputEvent::Clicked(info) => Some(info.label.clone().unwrap_or_default()),
                _ => None,
            })
            .collect();
        (labels, o.events.len())
    });
    with(|l| {
        for raw in &labels {
            if let Some(label) = clean_label(raw) {
                l.data.record(place, &label, How::Click, now);
                l.dirty = true;
            }
        }
        l.read.insert(vp, (pass, total));
        if let Some(shown) = l.shown.remove(&vp) {
            for label in shown {
                l.data.see(place, &label);
            }
        }
    });
}

/// Counts an action run from its keys in `place`.
pub fn used_keys(place: &str, label: &str) {
    if !is_on() {
        return;
    }
    let Some(label) = clean_label(label) else { return };
    let now = crate::util::time::unix_now();
    with(|l| {
        l.data.record(place, &label, How::Keys, now);
        l.dirty = true;
    });
}

/// Once a frame from the main window: the user looks at `place`. Adds the time since the last frame while Kiln's
/// window has focus, counts a switch as an open, and saves now and then.
pub fn visit(ctx: &egui::Context, place: &str) {
    if !is_on() {
        return;
    }
    let focused = ctx.input(|i| i.focused);
    let now = Instant::now();
    with(|l| {
        if l.place != place {
            l.place = place.to_string();
            l.data.place(place).opens += 1;
            l.dirty = true;
        }
        if let Some(t) = l.tick.filter(|_| focused) {
            l.data.place(place).seconds += now.duration_since(t).min(AWAY_AFTER).as_secs_f64();
            l.dirty = true;
        }
        l.tick = Some(now);
    });
    if with(|l| l.dirty && l.saved.elapsed() >= SAVE_EVERY).unwrap_or(false) {
        save();
    }
}

/// Writes the counts to Kiln's data folder if anything changed.
pub fn save() {
    let job = with(|l| {
        if !l.dirty {
            return None;
        }
        l.dirty = false;
        l.saved = Instant::now();
        l.data.version = crate::update::VERSION.to_string();
        Some((l.dir.clone()?, serde_json::to_vec_pretty(&l.data).ok()?))
    })
    .flatten();
    if let Some((dir, bytes)) = job {
        if let Err(e) = crate::util::files::save_file(dir.join(FILE), bytes) {
            eprintln!("usage: {e}");
        }
    }
}

/// A copy of this computer's counts, for the dashboard and Export.
pub fn snapshot() -> Data {
    with(|l| l.data.clone()).unwrap_or_default()
}

/// Forgets everything counted on this computer.
pub fn reset() {
    with(|l| {
        l.data = Data::new(crate::util::time::unix_now());
        l.place.clear();
        l.dirty = true;
    });
    save();
}

#[cfg(test)]
#[path = "../../tests/unit/ui/usage/tests.rs"]
mod tests;
