//! Feature usage: which buttons, menu entries and shortcuts are used in each module, and which are shown but never
//! used. Counted on this computer only, and only after the user said yes to the first-start question (owner,
//! 2026-12-20: local, plus an Export file a tester can send by hand; never uploaded). File > Feature usage shows it.
//!
//! Everything is hooked here, so no control has to opt in:
//! - Used: every egui widget reports a click as `OutputEvent::Clicked` and a new value (slider, field, drop-down) as
//!   `ValueChanged`, with its label; the shell's `collect` calls file them under the part of the window they came from.
//! - Shown: while counting is on, egui's accessibility tree is built every frame; `Shown` reads every control in it,
//!   with its name, the way the screen-reader names in `ui::a11y` do.
//! - Keys: `modules::run_pressed_actions` calls `used_keys`.
//!
//! Names are Kiln's own words only (owner, 2026-12-21): a control named after the user's things (a layer, file or
//! scene) counts under a generic name, "Row (your names)", so counts and exports never hold them. Rows that do the
//! same thing can be counted as one feature with `as_one("Layer row", ...)` around them.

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
// Changes to one control closer together than this are one use: a drag or a typed word, not one per frame or key.
const CHANGE_GAP: Duration = Duration::from_secs(3);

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
    /// Labels of the controls that were shown here, used or not.
    pub seen: BTreeSet<String>,
}

#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq)]
#[serde(default)]
pub struct Count {
    pub clicks: u64,
    /// Runs from the keyboard (the tab's action keys).
    pub keys: u64,
    /// Values changed (a slider drag, an edit in a field, a drop-down pick); one per `CHANGE_GAP`.
    pub changes: u64,
    /// Last use (unix seconds).
    pub last: i64,
}

impl Count {
    pub fn total(&self) -> u64 {
        self.clicks + self.keys + self.changes
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Click,
    Keys,
    Change,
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
            How::Change => c.changes += 1,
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
                mine.changes += c.changes;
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
    // The module each window shows, for the controls `Shown` finds in it (Kiln's own windows aside).
    module_of: HashMap<egui::ViewportId, String>,
    // Last value change per place and label, for `CHANGE_GAP`.
    changed: HashMap<(String, String), Instant>,
    // Titles of Kiln's own windows: controls inside them are shown in `KILN`, not in the module under them.
    kiln_windows: Vec<String>,
    // Controls of each window's last frame for the names overlay: (area, name; empty when it has none).
    named: HashMap<egui::ViewportId, Vec<(egui::Rect, String)>>,
    // Whether accessibility was turned on by counting (so turning counting off turns it off again).
    tree_ours: bool,
    // Click events already counted in a viewport's current pass: (pass number, events read).
    read: HashMap<egui::ViewportId, (u64, usize)>,
    // `as_one` features: by the clicked label (events carry no id) and by widget id (the accessibility tree).
    alias_label: HashMap<String, String>,
    alias_id: HashMap<egui::accesskit::NodeId, String>,
    place: String,
    tick: Option<Instant>,
}

static ON: AtomicBool = AtomicBool::new(false);
// Control names overlay (palette or Preferences > Debug, betas only): every control's name painted over it, for checking names by eye.
static NAMES: AtomicBool = AtomicBool::new(false);
// The overlay's label text size and padding; it sits on the debug layer, so it never moves the layout.
const NAME_TEXT: f32 = crate::theme::text::SMALL;
const NAME_PAD: f32 = crate::theme::SPACE_XS;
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
        module_of: HashMap::new(),
        changed: HashMap::new(),
        kiln_windows: Vec::new(),
        tree_ours: false,
        named: HashMap::new(),
        read: HashMap::new(),
        alias_label: HashMap::new(),
        alias_id: HashMap::new(),
        place: String::new(),
        tick: None,
    };
    if let Ok(mut g) = LIVE.lock() {
        *g = Some(live);
    }
    ON.store(on && dir.is_some(), Ordering::Relaxed);
}

/// Shows or hides the control names overlay; returns whether it is now shown.
pub fn toggle_names() -> bool {
    !NAMES.fetch_xor(true, Ordering::Relaxed)
}

/// Whether the control names overlay is shown.
pub fn names_shown() -> bool {
    NAMES.load(Ordering::Relaxed)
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

/// Names Kiln's own windows (by title), so the controls in them are shown under `KILN`.
pub fn set_kiln_windows(titles: &[&str]) {
    with(|l| l.kiln_windows = titles.iter().map(|t| t.to_string()).collect());
}

/// Hooks the shown-controls reader into egui; once, at start.
pub fn install(ctx: &egui::Context) {
    ctx.add_plugin(Shown);
}

/// Files this viewport's clicks and value changes since the last call under `place`. The shell calls it after each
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
    let (events, total) = ctx.output(|o| {
        let events: Vec<(How, String, &'static str)> = o
            .events
            .iter()
            .skip(done)
            .filter_map(|e| match e {
                egui::output::OutputEvent::Clicked(info) => {
                    Some((How::Click, info.label.clone().unwrap_or_default(), kind_of_role(info.role)))
                }
                egui::output::OutputEvent::ValueChanged(info) => {
                    Some((How::Change, info.label.clone().unwrap_or_default(), kind_of_role(info.role)))
                }
                _ => None,
            })
            .collect();
        (events, o.events.len())
    });
    let at = Instant::now();
    with(|l| {
        for (how, raw, kind) in &events {
            let Some(label) = feature_name(l.alias_label.get(raw).map(String::as_str), raw, kind) else { continue };
            if *how == How::Change {
                let last = l.changed.insert((place.to_string(), label.clone()), at);
                if last.is_some_and(|t| at.duration_since(t) < CHANGE_GAP) {
                    continue;
                }
            }
            l.data.record(place, &label, *how, now);
            l.dirty = true;
        }
        l.read.insert(vp, (pass, total));
        if place != KILN {
            l.module_of.insert(vp, place.to_string());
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

// Reads the controls of each finished frame from egui's accessibility tree, which counting turns on.
struct Shown;

impl egui::Plugin for Shown {
    fn debug_name(&self) -> &'static str {
        "kiln_feature_usage"
    }

    fn on_begin_pass(&mut self, ui: &mut egui::Ui) {
        let on = is_on() || names_shown();
        let ctx = ui.ctx().clone();
        let flip = with(|l| {
            let flip = on != l.tree_ours;
            l.tree_ours = on;
            flip
        })
        .unwrap_or(false);
        if flip && on {
            ctx.enable_accesskit();
        }
        // With screen-reader support built in, egui-winit turns the tree on and off for the screen reader: leave it.
        #[cfg(not(feature = "accesskit"))]
        if flip && !on {
            ctx.disable_accesskit();
        }
    }

    fn on_end_pass(&mut self, ui: &mut egui::Ui) {
        if !names_shown() {
            return;
        }
        let ctx = ui.ctx().clone();
        let Some(named) = with(|l| l.named.get(&ctx.viewport_id()).cloned()) else { return };
        paint_names(&ctx, &named.unwrap_or_default());
    }

    fn output_hook(&mut self, ctx: &egui::Context, output: &mut egui::FullOutput) {
        let Some(update) = output.platform_output.accesskit_update.as_ref() else { return };
        let vp = ctx.viewport_id();
        if names_shown() {
            let named = named_areas(&update.nodes);
            with(|l| l.named.insert(vp, named));
        }
        if !is_on() {
            return;
        }
        let Some((module, kiln_windows)) = with(|l| (l.module_of.get(&vp).cloned(), l.kiln_windows.clone())) else { return };
        let module = module.unwrap_or_else(|| HOME.to_string());
        let found = shown_controls(&update.nodes, &kiln_windows);
        with(|l| {
            for (in_kiln, id, role, raw) in found {
                if let Some(label) = feature_name(l.alias_id.get(&id).map(String::as_str), &raw, kind_of_role(role)) {
                    l.data.see(if in_kiln { KILN } else { &module }, &label);
                }
            }
        });
    }
}

// Each control's name in a small plate at its top-left corner, on the debug layer above everything. Controls with
// an empty name get a red outline instead, so they are easy to find.
fn paint_names(ctx: &egui::Context, named: &[(egui::Rect, String)]) {
    use crate::theme;
    let p = ctx.layer_painter(egui::LayerId::debug());
    let font = egui::FontId::proportional(NAME_TEXT);
    for (rect, name) in named {
        if name.trim().is_empty() {
            p.rect_stroke(*rect, 0.0, egui::Stroke::new(theme::BORDER_WIDTH, theme::DANGER), egui::StrokeKind::Inside);
            continue;
        }
        let galley = p.layout_no_wrap(name.clone(), font.clone(), theme::TEXT);
        let plate = egui::Rect::from_min_size(rect.min, galley.size() + egui::vec2(NAME_PAD * 2.0, 0.0));
        p.rect_filled(plate, NAME_PAD, theme::a(theme::BACKGROUND, theme::CHROME_ALPHA));
        p.galley(plate.min + egui::vec2(NAME_PAD, 0.0), galley, theme::TEXT);
    }
}

/// Every control of a frame's accessibility tree with its area and name (empty when it has none).
pub fn named_areas(nodes: &[(egui::accesskit::NodeId, egui::accesskit::Node)]) -> Vec<(egui::Rect, String)> {
    nodes
        .iter()
        .filter(|(_, n)| is_control(n.role()))
        .filter_map(|(_, n)| {
            let b = n.bounds()?;
            let rect = egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32));
            Some((rect, n.label().unwrap_or_default().to_string()))
        })
        .collect()
}

fn is_control(role: egui::accesskit::Role) -> bool {
    use egui::accesskit::Role;
    matches!(
        role,
        Role::Button
            | Role::CheckBox
            | Role::RadioButton
            | Role::Switch
            | Role::Tab
            | Role::MenuItem
            | Role::MenuItemCheckBox
            | Role::MenuItemRadio
            | Role::ComboBox
            | Role::Slider
            | Role::SpinButton
            | Role::TextInput
            | Role::MultilineTextInput
            | Role::ColorWell
            | Role::Link
    )
}

/// The named controls of a frame's accessibility tree, each with whether it sits in one of Kiln's own windows.
pub fn shown_controls(
    nodes: &[(egui::accesskit::NodeId, egui::accesskit::Node)],
    kiln_windows: &[String],
) -> Vec<(bool, egui::accesskit::NodeId, egui::accesskit::Role, String)> {
    let by_id: HashMap<egui::accesskit::NodeId, &egui::accesskit::Node> = nodes.iter().map(|(id, n)| (*id, n)).collect();
    let mut in_kiln: std::collections::HashSet<egui::accesskit::NodeId> = std::collections::HashSet::new();
    let mut stack: Vec<egui::accesskit::NodeId> = nodes
        .iter()
        .filter(|(_, n)| n.role() == egui::accesskit::Role::Window && n.label().is_some_and(|t| kiln_windows.iter().any(|k| k == t)))
        .map(|(id, _)| *id)
        .collect();
    while let Some(id) = stack.pop() {
        if in_kiln.insert(id) {
            if let Some(n) = by_id.get(&id) {
                stack.extend(n.children().iter().copied());
            }
        }
    }
    nodes
        .iter()
        .filter(|(_, n)| is_control(n.role()))
        .filter_map(|(id, n)| Some((in_kiln.contains(id), *id, n.role(), n.label()?.to_string())))
        .collect()
}

/// The name a control counts under: its `as_one` feature, else its own name when that is Kiln's wording, else
/// `kind` with "(your names)", so the user's names never reach the counts.
pub fn feature_name(alias: Option<&str>, raw: &str, kind: &str) -> Option<String> {
    if let Some(a) = alias {
        return Some(a.to_string());
    }
    let label = clean_label(raw)?;
    Some(if is_kiln_wording(&label) { label } else { format!("{kind} (your names)") })
}

/// Whether a cleaned name is Kiln's own: a string written in Kiln's code (the build lists them all) or a Godot class
/// or property name, as the Forge inspector shows them.
pub fn is_kiln_wording(label: &str) -> bool {
    static OWN: std::sync::OnceLock<std::collections::HashSet<String>> = std::sync::OnceLock::new();
    let own = OWN.get_or_init(|| {
        let ours = include_str!(concat!(env!("OUT_DIR"), "/kiln_labels.txt")).lines().filter_map(clean_label);
        let classes = include_str!(concat!(env!("OUT_DIR"), "/godot_api/classes.txt")).lines().map(str::to_string);
        let members = include_str!(concat!(env!("OUT_DIR"), "/godot_api/members.txt"))
            .lines()
            .filter_map(|l| l.rsplit(':').next())
            .map(|m| m.replace('_', " "));
        ours.chain(classes).chain(members).map(|s| s.to_lowercase()).collect()
    });
    own.contains(&label.to_lowercase())
}

fn kind_of_role(r: egui::accesskit::Role) -> &'static str {
    use egui::accesskit::Role;
    match r {
        Role::Button | Role::Switch | Role::MenuItem => "Button",
        Role::Tab | Role::MenuItemCheckBox | Role::MenuItemRadio => "Row",
        Role::CheckBox => "Check box",
        Role::RadioButton => "Choice",
        Role::ComboBox => "Drop-down",
        Role::Slider | Role::SpinButton => "Number",
        Role::TextInput | Role::MultilineTextInput => "Text field",
        Role::Link => "Link",
        _ => "Control",
    }
}

thread_local! {
    static GROUP: std::cell::RefCell<Vec<&'static str>> = const { std::cell::RefCell::new(Vec::new()) };
}
// Bounds the alias maps; they are rebuilt as rows are drawn again.
const MAX_ALIASES: usize = 4096;

/// Counts every control drawn inside `add` as one feature, `name` (Kiln's wording, e.g. "Layer row"), whatever
/// each is called: rows that do the same thing add up, and their own names (the user's) stay out of the counts.
pub fn as_one<R>(name: &'static str, add: impl FnOnce() -> R) -> R {
    GROUP.with(|g| g.borrow_mut().push(name));
    let r = add();
    GROUP.with(|g| g.borrow_mut().pop());
    r
}

/// Called by `theme::kit` for every control right after it is drawn: inside `as_one`, remembers which feature the
/// control and its click (the event it just added) belong to.
pub fn note(ctx: &egui::Context, resp: &egui::Response) {
    if !is_on() {
        return;
    }
    let Some(name) = GROUP.with(|g| g.borrow().last().copied()) else { return };
    let label = (resp.clicked() || resp.changed())
        .then(|| {
            ctx.output(|o| match o.events.last() {
                Some(egui::output::OutputEvent::Clicked(i) | egui::output::OutputEvent::ValueChanged(i)) => i.label.clone(),
                _ => None,
            })
        })
        .flatten();
    with(|l| {
        if l.alias_id.len() > MAX_ALIASES {
            l.alias_id.clear();
        }
        if l.alias_label.len() > MAX_ALIASES {
            l.alias_label.clear();
        }
        l.alias_id.insert(resp.id.accesskit_id(), name.to_string());
        if let Some(label) = label {
            l.alias_label.insert(label, name.to_string());
        }
    });
}

#[cfg(test)]
#[path = "../../tests/unit/ui/usage/tests.rs"]
mod tests;
