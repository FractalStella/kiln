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
        let r = theme::eye_toggle(ui, on);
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
        let node_row = |id: Id, always: bool, named: bool, rows: &mut Vec<XRow>| {
            let Some(tr) = a.nodes.get(&id) else {
                if always {
                    rows.push(XRow {
                        label: if named { format!("{} Visible", d.nodes[id].name) } else { "Visible".into() },
                        kind: XKind::Vis(id),
                        keys: vec![],
                    });
                    if d.is_switch(id) {
                        rows.push(XRow {
                            label: if named { format!("{} Switch", d.nodes[id].name) } else { "Switch".into() },
                            kind: XKind::Sw(id),
                            keys: vec![],
                        });
                    }
                }
                return;
            };
            if always || !tr.vis.is_empty() {
                rows.push(XRow {
                    label: if named { format!("{} Visible", d.nodes[id].name) } else { "Visible".into() },
                    kind: XKind::Vis(id),
                    keys: tr.vis.iter().map(|k| (k.t, None)).collect(),
                });
            }
            if (always && d.is_switch(id)) || !tr.sw.is_empty() {
                rows.push(XRow {
                    label: if named { format!("{} Switch", d.nodes[id].name) } else { "Switch".into() },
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
                node_row(id, false, true, &mut rows);
            }
        } else if let Sel::Node(id) = self.sel {
            if id < d.nodes.len() {
                node_row(id, true, false, &mut rows);
            }
        }
        for dr in &d.ext.rigx.drives {
            for ax in 0..(if dr.two_d { 2 } else { 1 }) {
                let keys = a.params.get(&param_name(dr.id, ax));
                let has = keys.is_some_and(|k| !k.is_empty());
                if has || self.dr.sel == Some(dr.id) {
                    rows.push(XRow {
                        label: format!("{}{}", dr.name, if dr.two_d { if ax == 0 { " X" } else { " Y" } } else { "" }),
                        kind: XKind::Drv(dr.id, ax),
                        keys: keys.map_or(vec![], |k| k.iter().map(|k| (k.t, None)).collect()),
                    });
                }
            }
        }
        rows
    }
    pub(super) fn xkey_hit(&self, p: Pos2, keys: &[(Pos2, XSel)], row_h: f32) -> Option<XSel> {
        keys.iter()
            .filter(|(k, _)| (k.x - p.x).abs() < 8.0 && (k.y - p.y).abs() < row_h / 2.0)
            .min_by(|a, b| (a.0.x - p.x).abs().total_cmp(&(b.0.x - p.x).abs()))
            .map(|(_, s)| *s)
    }
    pub(super) fn xkey_click(&mut self, p: Pos2, keys: &[(Pos2, XSel)], row_h: f32, shift: bool) -> bool {
        match self.xkey_hit(p, keys, row_h) {
            Some(s) => {
                if shift {
                    if let Some(i) = self.dr.xsel.iter().position(|x| *x == s) {
                        self.dr.xsel.remove(i);
                    } else {
                        self.dr.xsel.push(s);
                    }
                } else {
                    self.dr.xsel = vec![s];
                }
                self.x.ksel.clear();
                self.t = s.t as f32 / 1e4;
                true
            }
            None => {
                if !shift {
                    self.dr.xsel.clear();
                }
                false
            }
        }
    }
    pub(super) fn xkey_start(&mut self, s: XSel, shift: bool) {
        if !self.dr.xsel.contains(&s) {
            if shift {
                self.dr.xsel.push(s);
            } else {
                self.dr.xsel = vec![s];
            }
        }
        self.x.ksel.clear();
        self.dr.xdrag = Some(s.t as f32 / 1e4);
    }
    pub(super) fn xkey_drag(&mut self, t: f32, fps: f32) {
        let Some(anchor) = self.dr.xdrag else { return };
        let want = (t * fps).round() / fps;
        let dt = want - anchor;
        if dt.abs() < 1e-5 {
            return;
        }
        let mut sel = std::mem::take(&mut self.dr.xsel);
        let mut applied = 0.0;
        if let Some(a) = self.anim_mut() {
            applied = move_xkeys(a, &mut sel, dt);
        }
        self.dr.xsel = sel;
        self.dr.xdrag = Some(anchor + applied);
        self.t = (anchor + applied).max(0.0);
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
    }
    pub(super) fn xkey_end(&mut self) -> bool {
        if self.dr.xdrag.take().is_some() {
            bump_rev();
            self.commit();
            true
        } else {
            false
        }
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

pub fn draw_row(
    painter: &egui::Painter,
    row: &XRow,
    y: f32,
    row_h: f32,
    t2x: &dyn Fn(f32) -> f32,
    sel: &[XSel],
    out: &mut Vec<(Pos2, XSel)>,
) {
    for (t, label) in &row.keys {
        let p = pos2(t2x(*t), y + row_h / 2.0);
        let ks = XSel { kind: row.kind, t: tq(*t) };
        let on = sel.contains(&ks);
        let step = !matches!(row.kind, XKind::Drv(..));
        let col = if on {
            theme::ACCENT
        } else if matches!(row.kind, XKind::Drv(..)) {
            theme::Track::Value.colour()
        } else if matches!(row.kind, XKind::Sw(_)) {
            theme::Track::Event.colour()
        } else {
            theme::Track::Animation.colour()
        };
        let stroke = Stroke::new(1.0, if on { theme::TEXT } else { theme::BACKGROUND });
        if step {
            painter.rect(Rect::from_center_size(p, vec2(9.0, 9.0)), 0.0, col, stroke, egui::StrokeKind::Inside);
        } else {
            painter.add(egui::Shape::convex_polygon(
                vec![p + vec2(0.0, -5.0), p + vec2(5.0, 0.0), p + vec2(0.0, 5.0), p + vec2(-5.0, 0.0)],
                col,
                stroke,
            ));
        }
        if let Some(l) = label {
            painter.text(
                p + vec2(7.0, 0.0),
                egui::Align2::LEFT_CENTER,
                l,
                egui::FontId::proportional(crate::theme::text::SMALL),
                theme::TEXT,
            );
        }
        out.push((p, ks));
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/rig/tabs/rig2d/visib/tests.rs"]
mod tests;
