//! Rig's keys on the shared timeline (`ui::timeline`): which rows and keys there are, and what a click or a drag on
//! them does to the clip.
use super::{keyops::*, visib::XSel, *};
use crate::theme;
use crate::ui::timeline::{Act, Key, On, Row, Setup, Shape};

/// What a key on the timeline stands for.
#[derive(Clone, Debug)]
enum Pick {
    One(KSel),
    /// Every key of a bone or layer at this time; of the whole clip when `whole`.
    Group {
        t: i64,
        keys: Vec<KSel>,
        whole: bool,
    },
    /// A key of Visible, Switch or a control.
    Extra(XSel),
    /// A key of an effect or of the scene.
    Fx(String, i64),
}

/// The sorts of keys, which move by their own rules: a drag moves one sort.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Kind {
    #[default]
    Tracks,
    Extra,
    Fx,
}

/// What a row does when its name or its arrow is clicked.
#[derive(Clone, Copy)]
enum Lead {
    Target(Target),
    Effects,
    None,
}

#[derive(Default)]
struct Lanes {
    rows: Vec<Row>,
    leads: Vec<Lead>,
    keys: Vec<Key<Pick>>,
}

impl Lanes {
    fn row(&mut self, row: Row, lead: Lead) -> usize {
        self.rows.push(row);
        self.leads.push(lead);
        self.rows.len() - 1
    }
    fn key(&mut self, row: usize, t: i64, id: Pick, shape: Shape, on: On) {
        self.keys.push(Key { row, time: t as f32 / 1e4, id, shape, on, note: String::new() });
    }
}

fn shape(e: Ease) -> Shape {
    match e {
        Ease::Step => Shape::Square,
        Ease::Bezier => Shape::Round,
        _ => Shape::Diamond,
    }
}
fn all_or_none(on: bool) -> On {
    if on { On::All } else { On::No }
}

/// Every time with a key in the clip, with the bone and layer keys there.
pub(super) fn frames(a: &Anim) -> Vec<(i64, Vec<KSel>)> {
    key_groups(select_all(a, &all_targets(a)), &extra_times(a))
}

/// The `shown` bones, then the `shown` layers, in the order of their own lists; with how many shown ones each is inside.
fn outline(doc: &Doc, shown: &HashSet<Target>) -> Vec<(Target, usize)> {
    let known = |id: u32| doc.bones.iter().any(|b| b.id == id);
    // Taken from the end: the bones first, and the top layer before the ones under it.
    let mut todo: Vec<(Target, usize)> = doc.roots.iter().map(|i| (Target::Node(*i), 0)).collect();
    todo.extend(doc.bones.iter().rev().filter(|b| !b.parent.is_some_and(known)).map(|b| (Target::Bone(b.id), 0)));
    let mut rows = vec![];
    while let Some((target, depth)) = todo.pop() {
        let here = shown.contains(&target);
        if here {
            rows.push((target, depth));
        }
        let depth = depth + here as usize;
        match target {
            Target::Node(i) => todo.extend(doc.children(i).iter().map(|c| (Target::Node(*c), depth))),
            Target::Bone(b) => todo.extend(doc.bones.iter().rev().filter(|x| x.parent == Some(b)).map(|x| (Target::Bone(x.id), depth))),
        }
    }
    rows
}

impl Rig2d {
    pub(super) fn dope(&mut self, ui: &mut egui::Ui) {
        let Some(a) = self.cur_anim().cloned() else {
            ui.add_space(theme::size::GAP_M);
            ui.vertical_centered(|ui| {
                crate::theme::empty_note(ui, "dope", "No animation yet", "Move something in Animate (Tab), or start with an empty clip.");
                theme::enabled_group(ui, self.doc.is_some(), "Open a file first", |ui| {
                    if theme::icon_text_button(ui, "plus", "New clip", false, "").clicked() {
                        self.new_clip();
                    }
                });
            });
            return;
        };
        let lanes = self.lanes(&a);
        let setup = Setup {
            length: a.length,
            fps: a.fps,
            time: self.t,
            pinned: 1,
            foot: crate::sfx::ui::LANE_H,
            locked: (self.mode == Mode::Setup).then_some("Setup edits the rest pose. Press Tab to animate"),
        };
        let out = self.x.tl.show(ui, &setup, &lanes.rows, &lanes.keys);
        let painter = ui.painter_at(out.resp.rect);
        for (row, at) in &out.marks {
            let (Lead::Target(tg), Some(doc)) = (lanes.leads[*row], &self.doc) else { continue };
            let icon = match tg {
                Target::Bone(_) => "bone",
                Target::Node(i) => lists::node_glyph(doc, i),
            };
            theme::glyph(&painter, icon, *at, if lanes.rows[*row].selected { theme::TEXT } else { theme::TEXT_SECONDARY });
        }
        for act in out.acts {
            self.timeline_act(act, &lanes.leads);
        }
        if let Some(Lead::Target(Target::Node(i))) = out.eye.map(|row| lanes.leads[row]) {
            self.set_visible(i, !self.own_visible(i));
        }
        crate::ui::menu::right_click(&out.resp, |ui| self.keys_menu(ui));
        if setup.locked.is_some() {
            return;
        }
        if out.resp.hovered() {
            fx_tracks::delete_over(self, ui);
        }
        let mut sounds = a.sfx.clone();
        let axis = out.axis;
        let o = crate::sfx::ui::lane(ui, out.foot, &|t| axis.x(t), &|x| axis.time(x), a.length, a.fps, &mut sounds, &mut self.x.sfx_lane);
        self.set_sounds(sounds, o);
    }

    fn lanes(&self, a: &Anim) -> Lanes {
        let mut l = Lanes::default();
        let picked: HashSet<KSel> = self.x.ksel.iter().copied().collect();
        // Several keys at one time look as they all do, or as a plain key when they differ.
        let shape_of = |keys: &[KSel]| {
            let mut shapes = keys.iter().filter_map(|k| ease_at(a, k)).map(shape);
            shapes.next().filter(|first| shapes.all(|s| s == *first)).unwrap_or(Shape::Diamond)
        };
        let groups = |l: &mut Lanes, row: usize, groups: Vec<(i64, Vec<KSel>)>, whole: bool| {
            for (t, keys) in groups {
                let n = keys.iter().filter(|k| picked.contains(k)).count();
                let all = (whole && self.x.frames.contains(&t)) || (!keys.is_empty() && n == keys.len());
                let on = if n > 0 && !all { On::Some } else { all_or_none(all) };
                let shape = shape_of(&keys);
                l.key(row, t, Pick::Group { t, keys, whole }, shape, on);
            }
        };
        let row = l.row(Row { name: "All keys".into(), ..Default::default() }, Lead::None);
        groups(&mut l, row, frames(a), true);
        if let Some(doc) = self.doc.as_ref().filter(|_| self.x.tl_all) {
            let (nodes, bones) = self.sel_items();
            let chosen: HashSet<Target> = nodes.into_iter().map(Target::Node).chain(bones.into_iter().map(Target::Bone)).collect();
            // Every bone, keys or not: no row comes or goes with what is picked.
            let shown = all_targets(a).into_iter().chain(doc.bones.iter().map(|b| Target::Bone(b.id))).collect();
            for (tg, indent) in outline(doc, &shown) {
                let keyed = track_of(a, tg).is_some_and(|tr| Chan::ALL.iter().any(|c| !tr.chan(*c).is_empty()) || !tr.ffd.is_empty());
                let open = self.x.tl_open.contains(&tg);
                let (name, selected) = (self.target_name(tg), chosen.contains(&tg));
                let eye = match tg {
                    // Of a swap set one layer shows at a time, picked in the Layers list.
                    Target::Node(i) if !doc.nodes[i].parent.is_some_and(|p| doc.is_switch(p)) => Some(self.own_visible(i)),
                    _ => None,
                };
                let row = l.row(Row { name, indent, selected, open: keyed.then_some(open), mark: true, eye }, Lead::Target(tg));
                groups(&mut l, row, key_groups(select_all(a, &[tg]), &[]), false);
                if let Some(tr) = track_of(a, tg).filter(|_| open) {
                    for c in Chan::ALL.into_iter().filter(|c| !tr.chan(*c).is_empty()) {
                        self.track_row(&mut l, a, tg, Some(c), c.label().to_string(), indent + 2, &picked);
                    }
                    if !tr.ffd.is_empty() {
                        self.track_row(&mut l, a, tg, None, "Deform".into(), indent + 2, &picked);
                    }
                }
            }
        } else if let Some(tg) = self.sel_target() {
            let name = self.target_name(tg);
            let camera = matches!(tg, Target::Node(i) if self.doc.as_ref().is_some_and(|d| d.ext.scene.cameras.contains_key(&i)));
            let chans: &[Chan] = if matches!(tg, Target::Bone(_)) { &Chan::ALL[..5] } else { &Chan::ALL };
            for c in chans {
                let chan = if camera && *c == Chan::Sx { "Zoom (1/ScaleX)" } else { c.label() };
                self.track_row(&mut l, a, tg, Some(*c), format!("{name} · {chan}"), 0, &picked);
            }
            if matches!(tg, Target::Node(_)) {
                self.track_row(&mut l, a, tg, None, format!("{name} · Deform"), 0, &picked);
            }
        }
        for x in self.xrows(a) {
            let row = l.row(Row { name: x.label, ..Default::default() }, Lead::None);
            // Visible and Switch hold their value until the next key.
            let shape = if matches!(x.kind, visib::XKind::Drv(..)) { Shape::Diamond } else { Shape::Square };
            for (t, note) in x.keys {
                let id = XSel { kind: x.kind, t: tq(t) };
                l.key(row, id.t, Pick::Extra(id), shape, all_or_none(self.dr.xsel.contains(&id)));
                if let (Some(note), Some(key)) = (note, l.keys.last_mut()) {
                    key.note = note;
                }
            }
        }
        for r in fx_tracks::rows(self) {
            let lead = if r.open.is_some() { Lead::Effects } else { Lead::None };
            let row = l.row(Row { name: r.label, indent: r.open.is_none() as usize, open: r.open, ..Default::default() }, lead);
            let Some(name) = r.name else { continue };
            for k in a.params.get(&name).into_iter().flatten() {
                let t = tq(k.t);
                l.key(row, t, Pick::Fx(name.clone(), t), shape(k.e), all_or_none(fx_tracks::picked(&name, t)));
            }
        }
        l
    }

    /// The row of one channel, or of the mesh when `ch` is None.
    #[allow(clippy::too_many_arguments)]
    fn track_row(&self, l: &mut Lanes, a: &Anim, target: Target, ch: Option<Chan>, name: String, indent: usize, picked: &HashSet<KSel>) {
        // Without the row of its item above it, the rows are the selection's own, and pressing one selects nothing.
        let lead = if self.x.tl_all { Lead::Target(target) } else { Lead::None };
        let row = l.row(Row { name, indent, ..Default::default() }, lead);
        let Some(tr) = track_of(a, target) else { return };
        let keys: Vec<(f32, Ease)> = match ch {
            Some(c) => tr.chan(c).iter().map(|k| (k.t, k.e)).collect(),
            None => tr.ffd.iter().map(|k| (k.t, k.e)).collect(),
        };
        for (t, e) in keys {
            let id = KSel { target, ch, t: tq(t) };
            l.key(row, id.t, Pick::One(id), shape(e), all_or_none(picked.contains(&id)));
        }
    }

    fn is_picked(&self, id: &Pick) -> bool {
        match id {
            Pick::One(k) => self.x.ksel.contains(k),
            Pick::Group { t, whole: true, .. } => self.x.frames.contains(t),
            Pick::Group { keys, .. } => !keys.is_empty() && keys.iter().all(|k| self.x.ksel.contains(k)),
            Pick::Extra(k) => self.dr.xsel.contains(k),
            Pick::Fx(name, t) => fx_tracks::picked(name, *t),
        }
    }
    /// No key of any kind stays selected.
    pub(super) fn unpick_all(&mut self) {
        self.x.ksel.clear();
        self.x.frames.clear();
        self.dr.xsel.clear();
        fx_tracks::unpick();
    }
    /// Selects only this key; with `add` puts it in the selection, or takes it out.
    fn pick_key(&mut self, id: Pick, add: bool) {
        let out = add && self.is_picked(&id);
        if !add {
            self.unpick_all();
        }
        match id {
            Pick::One(k) if out => self.x.ksel.retain(|x| *x != k),
            Pick::One(k) => self.x.ksel.push(k),
            Pick::Group { t, keys, .. } if out => {
                self.x.ksel.retain(|k| !keys.contains(k));
                self.x.frames.retain(|f| *f != t);
            }
            Pick::Group { t, keys, whole } => {
                self.add_keys(keys);
                if whole && !self.x.frames.contains(&t) {
                    self.x.frames.push(t);
                }
            }
            // These are not picked together with bone and layer keys.
            Pick::Extra(k) => {
                self.x.ksel.clear();
                self.x.frames.clear();
                if out { self.dr.xsel.retain(|x| *x != k) } else { self.dr.xsel.push(k) }
            }
            Pick::Fx(name, t) => {
                self.x.ksel.clear();
                self.x.frames.clear();
                fx_tracks::select((name, t), add);
            }
        }
    }
    fn add_keys(&mut self, keys: Vec<KSel>) {
        for k in keys {
            if !self.x.ksel.contains(&k) {
                self.x.ksel.push(k);
            }
        }
    }

    fn timeline_act(&mut self, act: Act<Pick>, leads: &[Lead]) {
        match act {
            Act::Time(t) => self.set_playhead(t),
            Act::Click { key, add } => {
                let t = match &key {
                    Pick::One(k) => k.t,
                    Pick::Group { t, .. } | Pick::Fx(_, t) => *t,
                    Pick::Extra(k) => k.t,
                };
                self.pick_key(key, add);
                self.count_picked();
                self.set_playhead(t as f32 / 1e4);
            }
            Act::Menu(key) => {
                if !self.is_picked(&key) {
                    self.pick_key(key, false);
                }
            }
            Act::Grab { key, add } => {
                self.x.tl_held = match key {
                    Pick::One(_) | Pick::Group { .. } => Kind::Tracks,
                    Pick::Extra(_) => Kind::Extra,
                    Pick::Fx(..) => Kind::Fx,
                };
                if !self.is_picked(&key) {
                    self.pick_key(key, add);
                }
            }
            Act::Move(by) => {
                let applied = match self.x.tl_held {
                    Kind::Tracks => self.move_tracks(by),
                    Kind::Extra => self.xkey_move(by),
                    Kind::Fx => fx_tracks::apply_move(self, by),
                };
                bump_rev();
                let t = self.x.tl.moved(applied);
                self.set_playhead(t);
            }
            Act::Drop | Act::LengthDone => {
                bump_rev();
                self.commit();
            }
            Act::Box { keys, add } => {
                if !add {
                    self.unpick_all();
                }
                let (tracks, others): (Vec<Pick>, Vec<Pick>) =
                    keys.into_iter().partition(|k| matches!(k, Pick::One(_) | Pick::Group { .. }));
                // Bone and layer keys come first: the other sorts are only taken when the box holds nothing else.
                for id in if tracks.is_empty() { others } else { tracks } {
                    if !self.is_picked(&id) {
                        self.pick_key(id, true);
                    }
                }
                self.count_picked();
            }
            Act::Empty { add } => {
                if !add {
                    self.unpick_all();
                }
            }
            Act::Row { row, add } => {
                if let Lead::Target(tg) = leads[row] {
                    let item = match tg {
                        Target::Node(i) => Sel::Node(i),
                        Target::Bone(b) => Sel::Bone(b),
                    };
                    if add { self.sel_toggle(item) } else { self.sel_only(item) }
                }
            }
            Act::Fold(row) => match leads[row] {
                Lead::Target(tg) => {
                    if !self.x.tl_open.remove(&tg) {
                        self.x.tl_open.insert(tg);
                    }
                }
                Lead::Effects => fx_tracks::fold(),
                Lead::None => {}
            },
            Act::Length(length) => {
                if let Some(an) = self.anim_mut() {
                    an.length = length;
                }
                bump_rev();
                self.t = self.t.min(length);
                self.dirty = true;
                self.refresh_pose();
            }
            Act::Locked => {
                self.playhead_locked();
            }
        }
    }
    pub(super) fn set_playhead(&mut self, t: f32) {
        self.goto(t);
        self.refresh_pose();
    }
    fn count_picked(&mut self) {
        self.status = crate::pl(if self.x.frames.is_empty() {
            format!("{} key(s) selected", self.x.ksel.len() + self.dr.xsel.len())
        } else {
            format!("{} frame(s) selected", self.x.frames.len())
        });
    }
    /// Moves the picked bone and layer keys, and with a whole frame everything else on it; returns how far they went.
    fn move_tracks(&mut self, by: f32) -> f32 {
        let mut applied = 0.0;
        let mut frames = std::mem::take(&mut self.x.frames);
        self.edit_keys_quiet(|a, sel| {
            if frames.is_empty() {
                applied = move_keys(a, sel, by);
                return;
            }
            let step = reach(a, frames.iter().copied().chain(sel.iter().map(|k| k.t)), by);
            if step != 0 {
                move_keys(a, sel, step as f32 / 1e4);
                shift_extras(a, &frames, step);
                for f in &mut frames {
                    *f += step;
                }
            }
            applied = step as f32 / 1e4;
        });
        self.x.frames = frames;
        applied
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/rig/tabs/rig2d/dope/tests.rs"]
mod tests;
