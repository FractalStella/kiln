use super::*;
use crate::{rig::drive::*, theme};

fn first_layer(d: &Doc, id: Id, depth: usize) -> Option<Id> {
    if d.layer(id).is_some() {
        return Some(id);
    }
    if depth > 8 {
        return None;
    }
    d.children(id).iter().find_map(|c| first_layer(d, *c, depth + 1))
}

impl Rig2d {
    pub(super) fn new_switch(&mut self, siblings: bool) {
        let Some(doc) = self.doc.as_mut() else { return };
        let (parent, sel) = match self.sel {
            Sel::Node(i) if i < doc.nodes.len() => (doc.nodes[i].parent, Some(i)),
            _ => (None, None),
        };
        let list: Vec<Id> = match parent {
            Some(p) => doc.children(p).to_vec(),
            None => doc.roots.clone(),
        };
        let members: Vec<Id> = match sel {
            Some(_) if siblings => list.iter().copied().filter(|i| !doc.fx.is_effect(*i)).collect(),
            Some(s) => vec![s],
            None => vec![],
        };
        let id = doc.nodes.len();
        let n = doc.ext.rigx.switches.len() + 1;
        doc.nodes.push(Node {
            name: format!("Switch {n}"),
            parent,
            hidden: false,
            xf: Xf::default(),
            kind: Kind::Group { children: members.clone() },
        });
        let sib = match parent {
            Some(p) => {
                if let Kind::Group { children } = &mut doc.nodes[p].kind {
                    children
                } else {
                    return;
                }
            }
            None => &mut doc.roots,
        };
        let at = members.first().and_then(|m| sib.iter().position(|x| x == m)).unwrap_or(sib.len());
        sib.retain(|x| !members.contains(x));
        sib.insert(at.min(sib.len()), id);
        for m in &members {
            doc.nodes[*m].parent = Some(id);
        }
        doc.make_switch(id);
        if let (Some(s), Some(sw)) = (sel, doc.ext.rigx.switches.get_mut(&id)) {
            sw.active = sw.states.iter().position(|x| *x == s).unwrap_or(0);
        }
        self.sel = Sel::Node(id);
        self.dirty = true;
        bump_rev();
        self.refresh_pose();
        self.commit();
        self.status = if members.is_empty() {
            "Empty swap set: drag layers onto it in the layer list to add options".into()
        } else {
            crate::pl(format!("Swap set with {} option(s)", members.len()))
        };
    }
    pub(super) fn set_switch(&mut self, sw: Id, idx: usize) {
        if self.mode == Mode::Animate {
            let Some(aid) = self.ensure_anim() else { return };
            let t = self.t;
            if let Some(a) = self.doc.as_mut().and_then(|d| d.anims.iter_mut().find(|a| a.id == aid)) {
                set_step_key(&mut a.nodes.entry(sw).or_default().sw, t, idx as f32);
            }
        } else if let Some(s) = self.doc.as_mut().and_then(|d| d.ext.rigx.switches.get_mut(&sw)) {
            s.active = idx;
        }
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
        self.commit();
    }
    pub(super) fn set_switch_node(&mut self, sw: Id, node: Id) {
        if let Some(i) = self.doc.as_ref().and_then(|d| d.ext.rigx.switches.get(&sw)).and_then(|s| s.states.iter().position(|x| *x == node))
        {
            self.set_switch(sw, i);
        }
    }
    pub(super) fn switch_now(&self, sw: Id) -> usize {
        let Some(d) = &self.doc else { return 0 };
        let anim = if self.show_anim() { self.cur_anim() } else { None };
        let drv = d.drive_eval(anim, self.t);
        d.switch_active(sw, anim, self.t, &drv)
    }
    pub(super) fn quick_switch(&mut self, n: usize) -> bool {
        let Sel::Node(id) = self.sel else { return false };
        let Some(d) = &self.doc else { return false };
        if id >= d.nodes.len() {
            return false;
        }
        let sw = if d.is_switch(id) {
            id
        } else {
            match d.nodes[id].parent.filter(|p| d.is_switch(*p)) {
                Some(p) => p,
                None => return false,
            }
        };
        let cnt = d.ext.rigx.switches[&sw].states.len();
        if n == 0 || n > cnt {
            return true;
        }
        self.set_switch(sw, n - 1);
        self.status = format!("switch '{}' -> option {n}", self.doc.as_ref().unwrap().nodes[sw].name);
        true
    }
    fn sw_thumb(&mut self, id: Id) -> Option<(egui::TextureId, egui::Vec2)> {
        let d = self.doc.as_ref()?;
        let lid = first_layer(d, id, 0)?;
        let l = d.layer(lid)?;
        let (w, h) = (l.w, l.h);
        let cached = self.dr.thumbs.get(&id).copied().filter(|c| c.1 == w && c.2 == h);
        let tid = match cached {
            Some(c) => c.0,
            None => {
                let t = self.rs.renderer.write().register_native_texture(&self.gpu.device, &l.color.view, wgpu::FilterMode::Linear);
                self.dr.thumbs.insert(id, (t, w, h));
                t
            }
        };
        let k = (56.0 / w.max(1) as f32).min(56.0 / h.max(1) as f32);
        Some((tid, vec2(w as f32 * k, h as f32 * k)))
    }
    pub(super) fn swap_option_row(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(d) = &self.doc else { return };
        if id >= d.nodes.len() {
            return;
        }
        let Some(p) = d.nodes[id].parent.filter(|p| d.is_switch(*p)) else { return };
        let name = d.nodes[p].name.clone();
        let shown =
            self.switch_now(p) == d.ext.rigx.switches.get(&p).and_then(|s| s.states.iter().position(|x| *x == id)).unwrap_or(usize::MAX);
        ui.horizontal(|ui| {
            theme::switch_icon(ui, theme::EMBER_HI);
            ui.label(egui::RichText::new(format!("Option of '{name}'{}", if shown { " (shown)" } else { "" })).small().color(theme::BONE2));
            if !shown && crate::theme::small(ui, "Show").on_hover_text("Make this the shown option (Animate: a step key)").clicked() {
                self.set_switch_node(p, id);
            }
            if crate::theme::small(ui, "Select set").clicked() {
                self.sel_only(Sel::Node(p));
            }
        });
    }
    pub(super) fn make_swap_set(&mut self, id: Id) {
        if self.doc.as_ref().is_some_and(|d| {
            d.ext.scene.cameras.contains_key(&id)
                || d.is_switch(id)
                || !matches!(d.nodes.get(id).map(|n| &n.kind), Some(Kind::Group { .. }))
        }) {
            return;
        }
        if let Some(d) = self.doc.as_mut() {
            d.make_switch(id);
        }
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
        self.commit();
        self.status = "Swap set: every child is now an option, exactly one is shown (keys 1-9 pick)".into();
    }
    pub(super) fn swap_set_card(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(d) = &self.doc else { return };
        if id >= d.nodes.len() || !d.is_switch(id) || d.ext.scene.cameras.contains_key(&id) {
            return;
        }
        if !chrome::sec(ui, "swapset", "Swap set", true) {
            return;
        }
        let (states, names): (Vec<Id>, Vec<String>) = {
            let d = self.doc.as_ref().unwrap();
            let s = &d.ext.rigx.switches[&id];
            (s.states.clone(), s.states.iter().map(|n| d.nodes.get(*n).map_or("?".into(), |x| x.name.clone())).collect())
        };
        if states.is_empty() {
            crate::forge_ui::empty(
                ui,
                "plus",
                "No options yet",
                "drag layers onto this set in the layer list (or right-click > Move to group).",
            );
        }
        let cur = self.switch_now(id);
        let mut pick: Option<usize> = None;
        egui::ComboBox::from_id_salt(("swopt", id)).selected_text(names.get(cur).cloned().unwrap_or_else(|| "(none)".into())).show_ui(
            ui,
            |ui| {
                for (i, n) in names.iter().enumerate() {
                    if ui.selectable_label(i == cur, format!("{}  {n}", i + 1)).clicked() {
                        pick = Some(i);
                    }
                }
            },
        );
        ui.horizontal_wrapped(|ui| {
            for (i, sid) in states.iter().enumerate() {
                let th = self.sw_thumb(*sid);
                let sz = th.map_or(vec2(56.0, 40.0), |t| t.1) + vec2(8.0, 18.0);
                let (rect, r) = ui.allocate_exact_size(vec2(sz.x.max(60.0), sz.y), egui::Sense::click());
                let p = ui.painter();
                p.rect_filled(rect, 0.0, if i == cur { theme::INK3 } else { theme::INK1 });
                p.rect_stroke(
                    rect,
                    0.0,
                    Stroke::new(
                        if i == cur { 2.0 } else { 1.0 },
                        if i == cur {
                            theme::EMBER_HI
                        } else if r.hovered() {
                            theme::BONE3
                        } else {
                            theme::LINE
                        },
                    ),
                    egui::StrokeKind::Inside,
                );
                if let Some((tid, s)) = th {
                    p.image(
                        tid,
                        Rect::from_center_size(rect.center_top() + vec2(0.0, 4.0 + s.y / 2.0), s),
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else {
                    p.text(
                        rect.center() - vec2(0.0, 6.0),
                        egui::Align2::CENTER_CENTER,
                        "group",
                        egui::FontId::proportional(10.0),
                        theme::BONE3,
                    );
                }
                p.text(
                    rect.center_bottom() - vec2(0.0, 7.0),
                    egui::Align2::CENTER_CENTER,
                    format!("{} {}", i + 1, names[i].chars().take(9).collect::<String>()),
                    egui::FontId::proportional(10.0),
                    if i == cur { theme::EMBER_HI } else { theme::BONE2 },
                );
                if r.on_hover_text(format!("{} (key {})", names[i], i + 1)).clicked() {
                    pick = Some(i);
                }
            }
        });
        if let Some(i) = pick {
            self.set_switch(id, i);
        }
        ui.horizontal_wrapped(|ui| {
            if crate::theme::icon_btn_if(ui, cur > 0, "left", "").on_hover_text("Move the shown option earlier in the list").clicked() {
                if let Some(d) = self.doc.as_mut() {
                    d.move_state(id, cur, cur - 1);
                }
                bump_rev();
                self.dirty = true;
                self.refresh_pose();
                self.commit();
            }
            if crate::theme::icon_btn_if(ui, cur + 1 < states.len(), "right", "")
                .on_hover_text("Move the shown option later in the list")
                .clicked()
            {
                if let Some(d) = self.doc.as_mut() {
                    d.move_state(id, cur, cur + 1);
                }
                bump_rev();
                self.dirty = true;
                self.refresh_pose();
                self.commit();
            }
            if let Some(&sid) = states.get(cur) {
                let mut nm = names[cur].clone();
                let r = ui.add(egui::TextEdit::singleline(&mut nm).desired_width(110.0).hint_text("option name"));
                if r.changed() {
                    if let Some(d) = self.doc.as_mut() {
                        d.nodes[sid].name = nm;
                    }
                }
                if r.lost_focus() {
                    self.commit();
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            if crate::theme::small(ui, "Key switch").on_hover_text("Record the shown option as a stepped key at the playhead").clicked() { if self.mode != Mode::Animate { self.set_mode(Mode::Animate); } self.set_switch(id, cur); self.status = format!("switch key at {:.2}s", self.t); }
            if crate::theme::small(ui, "Refresh options").on_hover_text("Re-read the set's children: new layers become options, removed ones disappear (keys follow their option)").clicked() { if let Some(d) = self.doc.as_mut() { d.sync_switches(); } bump_rev(); self.dirty = true; self.refresh_pose(); self.commit(); }
            if crate::theme::small(ui, "Bind options to bones").on_hover_text("Skin every option layer to the same bones (the ones ticked in a layer's Rig section, else all) so the set follows the skeleton whichever option is shown").clicked() { self.bind_switch_options(id); }
            if crate::theme::small(ui, "To group").on_hover_text("Back to a plain group (shows every child)").clicked() { if let Some(d) = self.doc.as_mut() { d.unmake_switch(id); } bump_rev(); self.dirty = true; self.refresh_pose(); self.commit(); }
        });
        crate::forge_ui::callout(ui, crate::forge_ui::Tone::Gold, "Keys 1-9 pick an option (Animate: records a step key).");
    }
    fn bind_switch_options(&mut self, sw: Id) {
        let set: Vec<u32> = match &self.doc {
            Some(d) => d.bones.iter().map(|b| b.id).filter(|b| self.bind_set.is_empty() || self.bind_set.contains(b)).collect(),
            None => return,
        };
        if set.is_empty() {
            self.status = "Draw bones first".into();
            return;
        }
        let sharp = self.sharp;
        let mut n = 0;
        if let Some(d) = self.doc.as_mut() {
            let states = d.ext.rigx.switches.get(&sw).map(|s| s.states.clone()).unwrap_or_default();
            fn layers(d: &Doc, id: Id, out: &mut Vec<Id>, depth: usize) {
                if d.layer(id).is_some() {
                    out.push(id);
                } else if depth < 8 {
                    for c in d.children(id) {
                        layers(d, *c, out, depth + 1);
                    }
                }
            }
            let mut ls = vec![];
            for s in states {
                layers(d, s, &mut ls, 0);
            }
            for l in ls {
                d.auto_bind(l, &set, sharp);
                n += 1;
            }
        }
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
        self.commit();
        self.status = crate::pl(format!("{n} option layer(s) skinned to {} bone(s)", set.len()));
    }
}
