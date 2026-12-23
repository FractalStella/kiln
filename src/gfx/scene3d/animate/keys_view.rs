//! The Animate mode's keys on the shared timeline (`ui::timeline`): a row for each object, and under it one for each
//! thing that is keyed.
use super::*;
use crate::ui::timeline::{Act, Key as LaneKey, On, Row, Setup, Shape};
use std::collections::BTreeMap;

/// A key of a channel; `all` when it stands for every key its object has at that time.
#[derive(Clone)]
struct Pick {
    key: KeyId,
    all: bool,
}

fn shape(e: Ease) -> Shape {
    match e {
        Ease::Step => Shape::Square,
        Ease::Bezier => Shape::Round,
        _ => Shape::Diamond,
    }
}

impl Animator {
    pub(super) fn keys_view(&mut self, ui: &mut egui::Ui, real: &mut BuildScene) {
        let Some(a) = self.anim(real).cloned() else {
            let rect = ui.available_rect_before_wrap();
            if crate::theme::empty_part(ui, rect, "No clip yet", "", &["New clip"]) == Some(0) {
                let n = format!("clip{}", real.anims.len() + 1);
                self.new_anim(real, &n);
            }
            return;
        };
        let (mut rows, mut keys) = (vec![], vec![]);
        let pinned = !a.markers.is_empty() as usize;
        if pinned > 0 {
            rows.push(Row { name: "Markers".into(), ..Default::default() });
        }
        let mut owners: Vec<Option<ObjId>> = vec![None; rows.len()];
        self.key_rows(real, &a, &mut rows, &mut owners, &mut keys);
        let setup = Setup { length: a.length, fps: a.fps, time: self.time, pinned, foot: crate::sfx::ui::LANE_H, locked: None };
        let out = self.tl.show(ui, &setup, &rows, &keys);
        for act in out.acts {
            self.timeline_act(act, real, &a, &owners);
        }
        let axis = out.axis;
        if pinned > 0 {
            let strip = Rect::from_min_size(out.lanes.min, vec2(out.lanes.width(), crate::theme::size::ROW));
            self.marker_flags(ui, real, strip, &|t| axis.x(t), &|x| axis.at(x));
            let guides = ui.painter_at(Rect::from_min_max(pos2(out.lanes.left(), strip.bottom()), out.lanes.max));
            for m in &a.markers {
                timeline::guide(&guides, &axis, strip.bottom(), out.lanes.bottom(), m.t);
            }
        }
        let mut sounds = a.sfx.clone();
        let o = crate::sfx::ui::lane(ui, out.foot, &|t| axis.x(t), &|x| axis.time(x), a.length, a.fps, &mut sounds, &mut self.sfx_lane);
        if o.changed
            && let Some(m) = self.anim_mut(real)
        {
            m.sfx = sounds;
        }
        if o.commit {
            self.commit(real);
        }
        let picked = self.selkeys.len();
        crate::ui::menu::right_click(&out.resp, |ui| self.keys_menu(ui, real, picked, true));
    }

    /// Rows for the animated objects and the selected ones, in the outliner's order.
    fn key_rows(&self, real: &BuildScene, a: &Anim, rows: &mut Vec<Row>, owners: &mut Vec<Option<ObjId>>, keys: &mut Vec<LaneKey<Pick>>) {
        let mut ids: Vec<ObjId> =
            a.tracks.keys().copied().chain(self.sel.objs.iter().copied()).filter(|i| real.obj(*i).is_some()).collect();
        ids.sort_by_key(|i| real.idx(*i));
        ids.dedup();
        for id in ids {
            let track = a.tracks.get(&id);
            let chans = track.map(|t| t.chans()).unwrap_or_default();
            let open = !self.tl_folded.contains(&id);
            let head = rows.len();
            rows.push(Row {
                name: real.obj(id).map(|o| o.name.clone()).unwrap_or_default(),
                selected: self.sel.objs.contains(&id),
                open: (!chans.is_empty()).then_some(open),
                ..Default::default()
            });
            owners.push(Some(id));
            // Every time the object has a key at: the first one, how many there are and how many are selected.
            let mut times: BTreeMap<i32, (f32, KeyId, usize, usize)> = BTreeMap::new();
            for chan in chans {
                let row = rows.len();
                if open {
                    rows.push(Row { name: chan.label().to_string(), indent: 2, ..Default::default() });
                    owners.push(Some(id));
                }
                for k in track.and_then(|t| t.chan(&chan)).into_iter().flatten() {
                    let key = KeyId { obj: id, chan: chan.clone(), ms: ms(k.t) };
                    let on = self.selkeys.contains(&key);
                    let at = times.entry(key.ms).or_insert((k.t, key.clone(), 0, 0));
                    at.2 += 1;
                    at.3 += on as usize;
                    if open {
                        let on = if on { On::All } else { On::No };
                        keys.push(LaneKey { row, time: k.t, id: Pick { key, all: false }, shape: shape(k.e), on, note: String::new() });
                    }
                }
            }
            for (time, key, n, picked) in times.into_values() {
                let on = match picked {
                    0 => On::No,
                    p if p == n => On::All,
                    _ => On::Some,
                };
                keys.push(LaneKey { row: head, time, id: Pick { key, all: true }, shape: Shape::Diamond, on, note: String::new() });
            }
        }
    }

    /// The keys a click on `pick` means: itself, or everything its object has at that time.
    fn keys_of(a: &Anim, pick: Pick) -> Vec<KeyId> {
        if !pick.all {
            return vec![pick.key];
        }
        let Some(t) = a.tracks.get(&pick.key.obj) else { return vec![] };
        t.chans()
            .into_iter()
            .filter(|c| t.chan(c).is_some_and(|keys| keys.iter().any(|k| ms(k.t) == pick.key.ms)))
            .map(|chan| KeyId { obj: pick.key.obj, chan, ms: pick.key.ms })
            .collect()
    }
    fn is_picked(&self, keys: &[KeyId]) -> bool {
        keys.iter().all(|k| self.selkeys.contains(k))
    }
    /// Selects only these keys; with `add` puts them in the selection, or takes them out when they are all in it.
    fn pick_keys(&mut self, keys: Vec<KeyId>, add: bool) {
        if add && self.is_picked(&keys) {
            self.selkeys.retain(|k| !keys.contains(k));
            return;
        }
        if !add {
            self.selkeys.clear();
        }
        self.selkeys.extend(keys);
    }

    fn timeline_act(&mut self, act: Act<Pick>, real: &mut BuildScene, a: &Anim, owners: &[Option<ObjId>]) {
        match act {
            Act::Time(t) => {
                self.time = t;
                self.playing = false;
            }
            Act::Click { key, add } => {
                self.time = key.key.ms as f32 / 1000.0;
                self.playing = false;
                self.pick_keys(Self::keys_of(a, key), add);
            }
            Act::Grab { key, .. } | Act::Menu(key) if self.is_picked(&Self::keys_of(a, key.clone())) => {}
            Act::Grab { key, add } => self.pick_keys(Self::keys_of(a, key), add),
            Act::Menu(key) => self.pick_keys(Self::keys_of(a, key), false),
            Act::Move(by) => {
                let picked = self.selkeys.clone();
                if let Some(an) = self.anim_mut(real) {
                    let now = an.move_keys(&picked, by);
                    self.selkeys = now;
                }
                self.time = self.tl.moved(by).min(a.length);
                self.playing = false;
                self.touch(real);
                self.pending_commit = true;
            }
            Act::Box { keys, add } => {
                if !add {
                    self.selkeys.clear();
                }
                for key in keys {
                    self.selkeys.extend(Self::keys_of(a, key));
                }
            }
            Act::Empty { add } => {
                if !add {
                    self.selkeys.clear();
                }
            }
            Act::Row { row, add } => {
                let Some(id) = owners[row] else { return };
                let mut chosen = if add { self.sel.objs.clone() } else { vec![] };
                match chosen.iter().position(|x| *x == id) {
                    Some(at) => {
                        chosen.remove(at);
                    }
                    None => chosen.push(id),
                }
                self.sel.set_objs(chosen, real);
            }
            Act::Fold(row) => {
                if let Some(id) = owners[row]
                    && !self.tl_folded.remove(&id)
                {
                    self.tl_folded.insert(id);
                }
            }
            Act::Length(length) => {
                if let Some(an) = self.anim_mut(real) {
                    an.length = length;
                }
                self.time = self.time.min(length);
                self.touch(real);
                self.pending_commit = true;
            }
            // `pending_commit` makes the undo step once the button is up.
            Act::Drop | Act::LengthDone | Act::Locked => {}
        }
    }
}
