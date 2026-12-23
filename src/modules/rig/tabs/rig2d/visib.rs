use super::{keyops::tq, *};
use crate::{gfx::rig2d::rig::drive::*, theme};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum XKind {
    Vis(Id),
    Sw(Id),
    Drv(u32, usize),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct XSel {
    pub kind: XKind,
    pub t: i64,
}
pub struct XRow {
    pub label: String,
    pub kind: XKind,
    pub keys: Vec<(f32, Option<String>)>,
}

pub fn xkeys_mut(a: &mut Anim, k: XKind) -> Option<&mut Vec<Key>> {
    match k {
        XKind::Vis(i) => a.nodes.get_mut(&i).map(|t| &mut t.vis),
        XKind::Sw(i) => a.nodes.get_mut(&i).map(|t| &mut t.sw),
        XKind::Drv(d, ax) => a.params.get_mut(&param_name(d, ax)),
    }
}
#[cfg(test)]
pub fn xkeys(a: &Anim, k: XKind) -> &[Key] {
    match k {
        XKind::Vis(i) => a.nodes.get(&i).map_or(&[][..], |t| &t.vis),
        XKind::Sw(i) => a.nodes.get(&i).map_or(&[][..], |t| &t.sw),
        XKind::Drv(d, ax) => a.params.get(&param_name(d, ax)).map_or(&[][..], |v| v),
    }
}
pub fn move_xkeys(a: &mut Anim, sel: &mut Vec<XSel>, dt: f32) -> f32 {
    if sel.is_empty() {
        return 0.0;
    }
    let (mn, mx) = sel.iter().fold((i64::MAX, i64::MIN), |(lo, hi), s| (lo.min(s.t), hi.max(s.t)));
    let dq = tq(dt).max(-mn).min(tq(a.length) - mx).max(-mn);
    if dq == 0 {
        return 0.0;
    }
    let mut kinds: Vec<XKind> = vec![];
    for s in sel.iter() {
        if !kinds.contains(&s.kind) {
            kinds.push(s.kind);
        }
    }
    for k in kinds {
        let times: Vec<i64> = sel.iter().filter(|s| s.kind == k).map(|s| s.t).collect();
        let Some(v) = xkeys_mut(a, k) else { continue };
        let moved: Vec<bool> = v.iter().map(|x| times.contains(&tq(x.t))).collect();
        for (x, m) in v.iter_mut().zip(&moved) {
            if *m {
                x.t = (tq(x.t) + dq) as f32 / 10000.0;
            }
        }
        let dest: Vec<i64> = v.iter().zip(&moved).filter(|(_, m)| **m).map(|(x, _)| tq(x.t)).collect();
        let mut i = 0;
        v.retain(|x| {
            let keep = moved[i] || !dest.contains(&tq(x.t));
            i += 1;
            keep
        });
        v.sort_by(|p, q| p.t.total_cmp(&q.t));
    }
    for s in sel.iter_mut() {
        s.t += dq;
    }
    dq as f32 / 10000.0
}
pub fn delete_xkeys(a: &mut Anim, sel: &[XSel]) -> usize {
    let mut n = 0;
    for s in sel {
        if let Some(v) = xkeys_mut(a, s.kind) {
            let b = v.len();
            v.retain(|k| tq(k.t) != s.t);
            n += b - v.len();
        }
    }
    n
}

impl Rig2d {
    pub(super) fn own_visible(&self, id: Id) -> bool {
        let Some(d) = &self.doc else { return true };
        if id >= d.nodes.len() {
            return true;
        }
        let anim = if self.show_anim() { self.cur_anim() } else { None };
        let drv = d.drive_eval(anim, self.t);
        !d.own_hidden(id, anim, self.t, &drv)
    }
    pub(super) fn has_vis_keys(&self, id: Id) -> bool {
        self.cur_anim().is_some_and(|a| a.nodes.get(&id).is_some_and(|t| !t.vis.is_empty()))
    }
    pub(super) fn set_visible(&mut self, id: Id, visible: bool) {
        if self.mode == Mode::Animate {
            let Some(aid) = self.ensure_anim() else { return };
            let t = self.t;
            if let Some(a) = self.doc.as_mut().and_then(|d| d.anims.iter_mut().find(|a| a.id == aid)) {
                set_step_key(&mut a.nodes.entry(id).or_default().vis, t, if visible { 1.0 } else { 0.0 });
            }
        } else if let Some(d) = self.doc.as_mut() {
            d.nodes[id].hidden = !visible;
        }
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
        self.commit();
    }
    pub(super) fn set_visible_many(&mut self, ids: &[Id], visible: bool) {
        let aid = if self.mode == Mode::Animate { self.ensure_anim() } else { None };
        let t = self.t;
        if let Some(d) = self.doc.as_mut() {
            for &id in ids {
                if id >= d.nodes.len() {
                    continue;
                }
                if self.mode == Mode::Animate {
                    if let Some(a) = aid.and_then(|aid| d.anims.iter_mut().find(|a| a.id == aid)) {
                        set_step_key(&mut a.nodes.entry(id).or_default().vis, t, if visible { 1.0 } else { 0.0 });
                    }
                } else {
                    d.nodes[id].hidden = !visible;
                }
            }
        }
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
        self.commit();
    }
    pub(super) fn tree_eye(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(d) = &self.doc else { return };
        let parent_sw = d.nodes[id].parent.filter(|p| d.is_switch(*p));
        if let Some(p) = parent_sw {
            let anim = if self.show_anim() { self.cur_anim() } else { None };
            let on = d.switch_shown(p, anim, self.t) == Some(id);
            let r = theme::radio_eye(ui, on);
            if r.clicked() && !on {
                self.set_switch_node(p, id);
            }
            return;
        }
        let on = self.own_visible(id);
        let keyed = self.has_vis_keys(id) && self.mode == Mode::Animate;
        let r = theme::eye_toggle(ui, on, "Show / hide");
        if keyed {
            let c = r.rect.right_bottom() - vec2(3.0, 3.0);
            ui.painter().rect_filled(Rect::from_center_size(c, vec2(5.0, 5.0)), 0.0, theme::ACCENT);
        }
        if r.on_hover_text(if self.mode == Mode::Animate {
            "Show / hide (records a step key at the playhead)"
        } else {
            "Show / hide (base visibility)"
        })
        .clicked()
        {
            self.set_visible(id, !on);
        }
    }
    pub(super) fn xrows(&self, a: &Anim) -> Vec<XRow> {
        let Some(d) = &self.doc else { return vec![] };
        let mut rows: Vec<XRow> = vec![];
        let sw_label = |id: Id, v: f32| {
            d.ext
                .rigx
                .switches
                .get(&id)
                .and_then(|s| s.states.get(v.round().max(0.0) as usize))
                .and_then(|n| d.nodes.get(*n))
                .map(|n| n.name.clone())
        };
        let node_row = |id: Id, always: bool, rows: &mut Vec<XRow>| {
            let Some(tr) = a.nodes.get(&id) else {
                if always {
                    rows.push(XRow { label: format!("{} · Visible", d.nodes[id].name), kind: XKind::Vis(id), keys: vec![] });
                    if d.is_switch(id) {
                        rows.push(XRow { label: format!("{} · Switch", d.nodes[id].name), kind: XKind::Sw(id), keys: vec![] });
                    }
                }
                return;
            };
            if always || !tr.vis.is_empty() {
                rows.push(XRow {
                    label: format!("{} · Visible", d.nodes[id].name),
                    kind: XKind::Vis(id),
                    keys: tr.vis.iter().map(|k| (k.t, None)).collect(),
                });
            }
            if (always && d.is_switch(id)) || !tr.sw.is_empty() {
                rows.push(XRow {
                    label: format!("{} · Switch", d.nodes[id].name),
                    kind: XKind::Sw(id),
                    keys: tr.sw.iter().map(|k| (k.t, sw_label(id, k.v))).collect(),
                });
            }
        };
        if self.x.tl_all {
            let mut ids: Vec<Id> = a
                .nodes
                .iter()
                .filter(|(_, t)| !t.vis.is_empty() || !t.sw.is_empty())
                .map(|(k, _)| *k)
                .filter(|k| *k < d.nodes.len())
                .collect();
            ids.sort();
            for id in ids {
                node_row(id, false, &mut rows);
            }
        } else if let Sel::Node(id) = self.sel {
            if id < d.nodes.len() {
                node_row(id, true, &mut rows);
            }
        }
        for dr in &d.ext.rigx.drives {
            for ax in 0..(if dr.two_d { 2 } else { 1 }) {
                let keys = a.params.get(&param_name(dr.id, ax));
                let has = keys.is_some_and(|k| !k.is_empty());
                if has || self.dr.sel == Some(dr.id) {
                    rows.push(XRow {
                        label: format!("{}{}", dr.name, if dr.two_d { if ax == 0 { " · X" } else { " · Y" } } else { "" }),
                        kind: XKind::Drv(dr.id, ax),
                        keys: keys.map_or(vec![], |k| k.iter().map(|k| (k.t, None)).collect()),
                    });
                }
            }
        }
        rows
    }
    /// Moves the picked keys by `dt`; returns how far they went.
    pub(super) fn xkey_move(&mut self, dt: f32) -> f32 {
        let mut sel = std::mem::take(&mut self.dr.xsel);
        let applied = self.anim_mut().map_or(0.0, |a| move_xkeys(a, &mut sel, dt));
        self.dr.xsel = sel;
        applied
    }
    pub(super) fn xkey_delete(&mut self) -> bool {
        if self.dr.xsel.is_empty() {
            return false;
        }
        let sel = std::mem::take(&mut self.dr.xsel);
        let n = self.anim_mut().map_or(0, |a| delete_xkeys(a, &sel));
        if n > 0 {
            bump_rev();
            self.commit();
            self.dirty = true;
            self.refresh_pose();
            self.status = crate::pl(format!("{n} key(s) deleted"));
        }
        true
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/rig/tabs/rig2d/visib/tests.rs"]
mod tests;
