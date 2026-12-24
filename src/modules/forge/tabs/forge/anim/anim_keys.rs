//! Forge's animation on the shared timeline (`ui::timeline`): a row for each node, and under it one for each of its
//! tracks. What is done to the keys goes to the engine once it is finished.
use super::anim_ed::TrackChange;
use super::dope_sheet::{Clicked, Clip, Draft, KeyId, Moving, ending, kind, ms, track_name};
use super::*;
use crate::theme::{Slots, size};
use crate::ui::timeline::{self, Act as Did, Key as LaneKey, On, Row, Setup, Shape};
use eframe::egui::{Align2, FontId, Rect, pos2, vec2};
use std::collections::BTreeMap;

/// The part of a tall panel the curves take, and the least they do.
const CURVES_SHARE: f32 = 0.6;
const CURVES_LEAST: f32 = 96.0;
/// The width from which onion skin and snapping are in the bar; below it they are in its menu.
const ROOMY: f32 = 1000.0;
/// The width of the list of animations in the bar.
const PICKER_W: f32 = 120.0;
/// How many notes at most a key shows of what it calls.
const NOTE_CHARS: usize = 24;

/// What a key on the timeline stands for: one key, or on a node's row every key the node has at that time.
#[derive(Clone, Debug, PartialEq)]
pub struct Pick {
    pub tracks: Vec<usize>,
    pub ms: i32,
}

impl Pick {
    fn keys(&self) -> Vec<KeyId> {
        self.tracks.iter().map(|track| KeyId { track: *track, ms: self.ms }).collect()
    }
}

/// What a row of the timeline is.
#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    /// A node, from the player's root.
    Node(String),
    Track(usize),
}

/// The rows of `clip`, tracks of one node together, in the order the tracks have.
fn lines(clip: &Clip, find: &str, folded: &HashSet<String>) -> Vec<Line> {
    let find = find.trim().to_lowercase();
    let mut nodes: Vec<(&str, Vec<usize>)> = vec![];
    for (index, track) in clip.tracks.iter().enumerate().filter(|(_, track)| track.path.to_lowercase().contains(&find)) {
        match nodes.iter_mut().find(|(node, _)| *node == track.node()) {
            Some((_, tracks)) => tracks.push(index),
            None => nodes.push((track.node(), vec![index])),
        }
    }
    let mut out = vec![];
    for (node, tracks) in nodes {
        out.push(Line::Node(node.to_string()));
        if !folded.contains(node) {
            out.extend(tracks.into_iter().map(Line::Track));
        }
    }
    out
}

/// What a key that calls or plays something shows after it.
fn note(text: &str, kind_of: i64) -> String {
    let short = match kind_of {
        kind::METHOD => text.split(' ').next().unwrap_or(""),
        kind::SOUND => text.rsplit('/').next().unwrap_or(""),
        _ => text,
    };
    short.chars().take(NOTE_CHARS).collect()
}

impl Engine {
    /// The keys on `lines`: each track's own, and on a node's row one for every time its tracks have keys at.
    fn lane_keys(&self, clip: &Clip, lines: &[Line]) -> Vec<LaneKey<Pick>> {
        let dope = &self.xf.x.dope;
        let mut keys = vec![];
        for (row, line) in lines.iter().enumerate() {
            match line {
                Line::Track(index) => {
                    let track = &clip.tracks[*index];
                    keys.extend(track.keys.iter().map(|key| {
                        let id = KeyId { track: *index, ms: ms(key.time) };
                        LaneKey {
                            row,
                            time: dope.time(id, key),
                            id: Pick { tracks: vec![*index], ms: id.ms },
                            shape: track.shape(key),
                            on: if dope.picked.contains(&id) { On::All } else { On::No },
                            note: if track.asks() { note(&key.text, track.kind) } else { String::new() },
                        }
                    }));
                }
                Line::Node(node) => {
                    // Selected keys move away from the others of their node while they are dragged.
                    let mut times: BTreeMap<(i32, bool), (f32, Vec<usize>, usize)> = BTreeMap::new();
                    for (index, track) in clip.tracks.iter().enumerate().filter(|(_, track)| track.node() == node) {
                        for key in &track.keys {
                            let id = KeyId { track: index, ms: ms(key.time) };
                            let on = dope.picked.contains(&id);
                            let at = times.entry((id.ms, on && dope.moving.is_some())).or_insert((dope.time(id, key), vec![], 0));
                            at.1.push(index);
                            at.2 += usize::from(on);
                        }
                    }
                    keys.extend(times.into_iter().map(|((ms, _), (time, tracks, picked))| LaneKey {
                        row,
                        time,
                        on: match picked {
                            0 => On::No,
                            all if all == tracks.len() => On::All,
                            _ => On::Some,
                        },
                        id: Pick { tracks, ms },
                        shape: Shape::Diamond,
                        note: String::new(),
                    }));
                }
            }
        }
        keys
    }

    /// The scene path of the node a track or a node's row belongs to.
    fn line_node(&self, clip: &Clip, line: &Line) -> String {
        let node = match line {
            Line::Node(node) => node.as_str(),
            Line::Track(index) => clip.tracks[*index].node(),
        };
        dope_sheet::from_root(&self.anim_for, node)
    }

    fn lane_rows(&self, clip: &Clip, lines: &[Line]) -> Vec<Row> {
        let chosen = self.chosen_track(clip);
        let row = |line: &Line| match line {
            Line::Node(node) => {
                let path = self.line_node(clip, line);
                Row {
                    name: self.node_info(&path).map_or_else(|| node.clone(), |(name, _)| name),
                    selected: chosen.is_none() && self.sel == path,
                    open: Some(!self.xf.x.dope.folded.contains(node)),
                    mark: true,
                    ..Default::default()
                }
            }
            Line::Track(index) => Row {
                name: track_name(&clip.tracks[*index]),
                indent: 2,
                selected: chosen == Some(*index),
                eye: Some(clip.tracks[*index].on),
                ..Default::default()
            },
        };
        lines.iter().map(row).collect()
    }

    /// The track that was chosen, while the node it was chosen with is still selected.
    pub(super) fn chosen_track(&self, clip: &Clip) -> Option<usize> {
        let (track, with) = self.xf.x.dope.track.as_ref()?;
        (*with == self.sel && *track < clip.tracks.len()).then_some(*track)
    }

    /// Chooses a track, and selects its node in the scene.
    fn choose_track(&mut self, clip: &Clip, index: usize, acts: &mut Vec<Act>) {
        let node = self.line_node(clip, &Line::Track(index));
        let with = if self.node_info(&node).is_some() { node } else { self.sel.clone() };
        if with != self.sel {
            acts.push(Act::Select(with.clone()));
        }
        self.xf.x.dope.track = Some((index, with));
    }

    /// The timeline of `clip`, and its curves under it when they are shown.
    pub(super) fn anim_keys(&mut self, ui: &mut egui::Ui, clip: &Clip, acts: &mut Vec<Act>) {
        let lines = lines(clip, &self.xf.x.dope.find, &self.xf.x.dope.folded);
        let (rows, keys) = (self.lane_rows(clip, &lines), self.lane_keys(clip, &lines));
        let foot = if self.xf.x.dope.curves { (ui.available_height() * CURVES_SHARE).max(CURVES_LEAST) } else { 0.0 };
        let Draft { length, fps, .. } = self.anim_draft(clip);
        let setup = Setup { length, fps, time: self.anim_time, pinned: 0, foot, locked: None };
        let out = self.xf.x.dope.timeline.show(ui, &setup, &rows, &keys);
        if out.resp.secondary_clicked() {
            self.xf.x.dope.clicked = Clicked::Nothing;
        }
        for (row, at) in &out.marks {
            let class = self.node_info(&self.line_node(clip, &lines[*row])).map(|(_, class)| class).unwrap_or_default();
            let colour = super::kinds::thing_of(&class).colour();
            super::kind_glyphs::paint(&ui.painter_at(out.resp.rect), *at, super::kinds::glyph_of(&class), colour);
        }
        for act in out.acts {
            self.anim_did(act, clip, &lines, acts);
        }
        if let Some(Line::Track(index)) = out.eye.map(|row| &lines[row]) {
            self.track_change(acts, &clip.name, *index, TrackChange::On(!clip.tracks[*index].on));
        }
        if let Some(Line::Track(index)) = out.menu_row.map(|row| &lines[row]) {
            self.xf.x.dope.clicked = Clicked::Track(*index);
        }
        crate::ui::menu::right_click(&out.resp, |ui| match self.xf.x.dope.clicked {
            Clicked::Track(index) if index < clip.tracks.len() => self.track_menu(ui, acts, clip, index),
            Clicked::Keys => self.keys_menu(ui, acts, clip),
            _ => {
                if crate::ui::menu::item(ui, "key", "Set key").clicked() {
                    self.set_key(clip, acts);
                }
                if crate::ui::menu::item(ui, "fit", "Show the whole animation").clicked() {
                    self.xf.x.dope.timeline.view.fit();
                }
            }
        });
        if clip.tracks.is_empty() {
            theme::text_fit(
                ui.painter(),
                out.lanes.center(),
                Align2::CENTER_CENTER,
                "Select a node and press Set key",
                FontId::proportional(theme::text::BODY),
                theme::TEXT_MUTED,
                out.lanes.width() - 2.0 * size::INSET,
                false,
            );
        }
        let corner = Rect::from_min_max(out.resp.rect.min, pos2(out.ruler.left(), out.ruler.bottom()));
        self.track_corner(ui, corner, clip, acts);
        if self.xf.x.dope.curves {
            self.anim_curves(ui, out.foot, out.lanes, &out.axis, clip, acts);
        }
    }

    /// The search field over the names, and the button that adds a track.
    fn track_corner(&mut self, ui: &mut egui::Ui, corner: Rect, clip: &Clip, acts: &mut Vec<Act>) {
        let place = corner.shrink2(vec2(size::GAP_S, 0.0));
        let layout = egui::Layout::right_to_left(egui::Align::Center);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(place).layout(layout).id_salt("anim_corner"));
        child.spacing_mut().item_spacing.x = size::GAP_S;
        crate::ui::menu::icon(&mut child, "plus", "Add a track: a property, a sound or a method", |ui| self.add_track(ui, acts, clip));
        let room = child.available_size();
        child.add_sized(room, theme::kit::TextEdit::search(&mut self.xf.x.dope.find, "Find a track"));
    }

    fn anim_did(&mut self, did: Did<Pick>, clip: &Clip, lines: &[Line], acts: &mut Vec<Act>) {
        match did {
            Did::Time(time) => self.anim_seek_to(time, acts),
            Did::Click { key, add } => {
                self.anim_seek_to(key.ms as f32 / 1000.0, acts);
                if let ([track], false) = (key.tracks.as_slice(), add) {
                    self.choose_track(clip, *track, acts);
                }
                self.xf.x.dope.pick(key.keys(), add);
            }
            Did::Grab { key, add } => {
                if !self.xf.x.dope.has(&key.keys()) {
                    self.xf.x.dope.pick(key.keys(), add);
                }
            }
            Did::Menu(key) => {
                self.xf.x.dope.clicked = Clicked::Keys;
                if !self.xf.x.dope.has(&key.keys()) {
                    self.xf.x.dope.pick(key.keys(), false);
                }
            }
            Did::Move(by) => {
                let dope = &mut self.xf.x.dope;
                let so_far = dope.moving.filter(|moving| !moving.sent).map_or(0.0, |moving| moving.by);
                let now = clip.room(&dope.picked, so_far + by);
                dope.timeline.moved(now - so_far);
                dope.moving = Some(Moving { by: now, sent: false });
            }
            Did::Drop => {
                if let Some(moving) = self.xf.x.dope.moving.filter(|moving| !moving.sent) {
                    self.move_keys(clip, moving.by, false, acts);
                }
            }
            Did::Box { keys, add } => {
                let keys: Vec<KeyId> = keys.iter().flat_map(Pick::keys).collect();
                if !add {
                    self.xf.x.dope.picked.clear();
                }
                self.xf.x.dope.picked.extend(keys);
            }
            Did::Empty { add } => {
                if !add {
                    self.xf.x.dope.picked.clear();
                }
            }
            Did::Row { row, .. } => match &lines[row] {
                Line::Track(index) => self.choose_track(clip, *index, acts),
                line => {
                    let node = self.line_node(clip, line);
                    self.xf.x.dope.track = None;
                    if self.node_info(&node).is_some() {
                        acts.push(Act::Select(node));
                    }
                }
            },
            Did::Fold(row) => {
                if let Line::Node(node) = &lines[row]
                    && !self.xf.x.dope.folded.remove(node)
                {
                    self.xf.x.dope.folded.insert(node.clone());
                }
            }
            Did::Length(length) => self.xf.x.dope.draft = Some(Draft { length, sent: false, ..self.anim_draft(clip) }),
            Did::LengthDone => self.send_draft(clip, acts),
            Did::Locked => {}
        }
    }

    /// Puts the playhead at `time` and stops playing.
    pub(super) fn anim_seek_to(&mut self, time: f32, acts: &mut Vec<Act>) {
        self.anim_time = time;
        self.anim_play = false;
        acts.push(Act::Call("anim_seek", json!([self.anim_for, self.anim_cur, time]), Rk::Quiet));
    }

    fn keys_call(&self, call: &'static str, clip: &Clip, rest: &[Value], acts: &mut Vec<Act>) {
        let mut args = vec![json!(self.anim_for), json!(clip.name), clip.places(&self.xf.x.dope.picked)];
        args.extend_from_slice(rest);
        acts.push(Act::Call(call, Value::Array(args), Rk::Toast));
        self.anim_reload(acts);
    }

    /// Moves the selected keys, or copies them there, by `by` seconds: one undo step.
    pub(super) fn move_keys(&mut self, clip: &Clip, by: f32, copy: bool, acts: &mut Vec<Act>) {
        let by = clip.room(&self.xf.x.dope.picked, by);
        if ms(by) == 0 {
            self.xf.x.dope.moving = None;
            return;
        }
        self.keys_call("anim_keys_move", clip, &[json!(by), json!(copy)], acts);
        self.xf.x.dope.moving = Some(Moving { by, sent: true });
    }

    /// Copies the selected keys one frame later, or before when they are at the end.
    pub(super) fn copy_keys(&mut self, clip: &Clip, acts: &mut Vec<Act>) {
        let frame = 1.0 / clip.fps;
        let by = clip.room(&self.xf.x.dope.picked, frame);
        self.move_keys(clip, if ms(by) == ms(frame) { by } else { -frame }, true, acts);
    }

    pub(super) fn ease_keys(&mut self, clip: &Clip, ease: f32, acts: &mut Vec<Act>) {
        self.keys_call("anim_keys_ease", clip, &[json!(ease)], acts);
    }

    pub(super) fn delete_keys(&mut self, clip: &Clip, acts: &mut Vec<Act>) {
        self.keys_call("anim_keys_del", clip, &[], acts);
        self.xf.x.dope.picked.clear();
    }

    /// Keys the chosen track at the playhead, else the tracks of the selected node, else what the tool in hand changes.
    pub(super) fn set_key(&mut self, clip: &Clip, acts: &mut Vec<Act>) {
        if let Some(index) = self.chosen_track(clip).filter(|index| clip.tracks[*index].asks()) {
            self.xf.x.dope.asking = Some((index, String::new()));
            return;
        }
        let of_node =
            |index: &usize| !clip.tracks[*index].asks() && self.line_node(clip, &Line::Track(*index)) == self.sel && clip.tracks[*index].on;
        let tracks: Vec<usize> = match self.chosen_track(clip) {
            Some(index) => vec![index],
            None => (0..clip.tracks.len()).filter(of_node).collect(),
        };
        if !tracks.is_empty() {
            self.insert_keys(clip, &tracks, "", acts);
            return;
        }
        let targets: Vec<String> = self.selected_paths().into_iter().filter(|path| *path != self.anim_for && !path.is_empty()).collect();
        if targets.is_empty() {
            crate::modules::notify_brief("Select the node to key first");
            return;
        }
        let property = self.tool_property();
        for target in targets {
            acts.push(Act::Call("anim_key", json!([self.anim_for, clip.name, target, property, self.anim_time]), Rk::Toast));
        }
        self.anim_reload(acts);
    }

    /// Adds a key at the playhead to each of `tracks`: `value` as Godot writes it, or what the node has now when empty.
    pub(super) fn insert_keys(&mut self, clip: &Clip, tracks: &[usize], value: &str, acts: &mut Vec<Act>) {
        acts.push(Act::Call("anim_insert", json!([self.anim_for, clip.name, tracks, self.anim_time, value]), Rk::Toast));
        self.anim_reload(acts);
        self.xf.x.dope.picked = tracks.iter().map(|track| KeyId { track: *track, ms: ms(self.anim_time) }).collect();
    }

    /// The bar over the timeline: the animation at the left, playing in the middle, keys at the right.
    pub(super) fn anim_bar(&mut self, ui: &mut egui::Ui, clip: &Clip, key_menu: bool, acts: &mut Vec<Act>) {
        let width = ui.available_width();
        let (roomy, short) = (width >= ROOMY, width < size::LAPTOP);
        let this = std::cell::RefCell::new((self, acts));
        let slots = Slots {
            left: Some(Box::new(|ui| {
                let (this, acts) = &mut *this.borrow_mut();
                this.bar_clip(ui, clip, roomy, acts)
            })),
            centre: Some(Box::new(|ui| {
                let (this, acts) = &mut *this.borrow_mut();
                this.bar_play(ui, clip, short, acts)
            })),
            right: Some(Box::new(|ui| {
                let (this, acts) = &mut *this.borrow_mut();
                this.bar_keys(ui, clip, roomy, key_menu, acts)
            })),
        };
        theme::bar(ui, "forge_anim_bar", size::BAR, slots);
    }

    fn bar_clip(&mut self, ui: &mut egui::Ui, clip: &Clip, roomy: bool, acts: &mut Vec<Act>) {
        let names: Vec<String> = self.anims.as_array().into_iter().flatten().filter_map(|a| a["n"].as_str().map(String::from)).collect();
        theme::kit::ComboBox::from_id_salt("eng_anim").width(PICKER_W).truncate().selected_text(clip.name.as_str()).show_ui(ui, |ui| {
            for name in &names {
                let starts = if self.xf.x.anim.autoplay == *name { "  (plays on start)" } else { "" };
                if theme::kit::selectable_label(ui, *name == clip.name, format!("{name}{starts}")).clicked() {
                    self.anim_pick(name);
                }
            }
        });
        crate::ui::menu::icon(ui, "plus", "New animation", |ui| self.anim_create(ui, acts));
        crate::ui::menu::icon(ui, "dots", "This animation: name, copy, delete, how it plays", |ui| {
            self.anim_menu(ui, clip, roomy, acts);
        });
        let views =
            [(false, "Keys", "Keys on a lane for each track"), (true, "Curves", "The chosen track's values over time, with handles")];
        theme::segmented(ui, &mut self.xf.x.dope.curves, &views);
        let on = self.xf.x.dope.record;
        let tip = "Moving, turning or resizing a node in the view keys it at the playhead";
        if theme::icon_text_button(ui, "record", if roomy { "Auto-key" } else { "" }, on, tip).clicked() {
            self.xf.x.dope.record = !on;
        }
    }

    fn bar_play(&mut self, ui: &mut egui::Ui, clip: &Clip, short: bool, acts: &mut Vec<Act>) {
        let mut time = self.anim_time;
        let mut draft = self.anim_draft(clip);
        let mut looped = draft.ending != ending::ONCE;
        let (length, fps) = (draft.length, draft.fps);
        let hints = timeline::Hints::default();
        let mut moved = timeline::play_buttons(ui, &mut time, self.anim_play, (length, fps), Some(&clip.times()), &hints);
        let fields = timeline::Clip { length: &mut draft.length, fps: &mut draft.fps, looped: &mut looped };
        moved = moved.and(timeline::clip_fields(ui, &mut time, fields, None, short));
        if moved.time {
            self.anim_seek_to(time.min(length), acts);
        }
        if moved.play {
            self.anim_play = !self.anim_play;
            self.xf.x.dope.back = false;
            if self.anim_play && self.anim_time >= length - 1e-4 {
                self.anim_time = 0.0;
            }
        }
        if moved.clip {
            if looped != (draft.ending != ending::ONCE) {
                draft.ending = if looped { ending::LOOP } else { ending::ONCE };
            }
            // A step that is no whole number of frames stays as it is until the field is used.
            if draft.fps != fps {
                draft.fps = draft.fps.round().max(1.0);
            }
            self.xf.x.dope.draft = Some(Draft { sent: false, ..draft });
        }
        if moved.done {
            self.send_draft(clip, acts);
        }
    }

    /// Laid out from the right end.
    fn bar_keys(&mut self, ui: &mut egui::Ui, clip: &Clip, roomy: bool, key_menu: bool, acts: &mut Vec<Act>) {
        timeline::zoom_slider(ui, &mut self.xf.x.dope.timeline.view);
        if roomy {
            let mut snap = !self.xf.x.dope.timeline.free;
            if theme::icon_toggle(ui, &mut snap, "snap", "Keys and the playhead stop on whole frames").changed() {
                self.xf.x.dope.timeline.free = !snap;
            }
            let tip = "Onion skin: faint pictures of the frames before (red) and after (blue)";
            theme::icon_toggle(ui, &mut self.xf.x.anim.onion, "onion", tip);
        }
        if key_menu {
            theme::enabled_group(ui, !self.xf.x.dope.picked.is_empty(), "Select a key first", |ui| {
                crate::ui::menu::icon(ui, "sliders", "The selected keys: time, value and easing", |ui| {
                    ui.set_min_width(size::DOCK_NARROW.default);
                    self.key_fields(ui, clip, acts);
                });
            });
        }
        let tip = "Key the chosen track, or the selected node, at the playhead";
        if theme::icon_text_button(ui, "key", "Set key", false, tip).clicked() {
            self.set_key(clip, acts);
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/anim/anim_keys/tests.rs"]
mod tests;
