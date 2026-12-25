// The chosen drive in the Drive panel: its range and keys, posing it, and the table of what it moves.
use super::*;
use crate::{gfx::rig2d::rig::drive::*, theme};

impl Rig2d {
    pub(super) fn drive_detail(&mut self, ui: &mut egui::Ui, id: u32) {
        let Some(d) = self.doc.as_ref().and_then(|d| d.ext.rigx.drive(id)).cloned() else { return };
        let v = self.drive_value(id);
        let mut changed = false;
        let mut committed = false;
        let mut nd = d.clone();
        ui.horizontal(|ui| {
            let r = ui.add(crate::theme::kit::TextEdit::singleline(&mut nd.name).desired_width(140.0));
            changed |= r.changed();
            committed |= r.lost_focus();
            let r = crate::theme::kit::switch(ui, &mut nd.two_d, "2D", "");
            if r.changed() {
                if nd.two_d && nd.ky.len() < 2 {
                    nd.ky = nd.kx.clone();
                    nd.min[1] = nd.min[0];
                    nd.max[1] = nd.max[0];
                    nd.def[1] = nd.def[0];
                }
                changed = true;
                committed = true;
            }
            let r = crate::theme::kit::switch(ui, &mut nd.on_canvas, "on canvas", "");
            if r.changed() {
                changed = true;
                committed = true;
                if nd.on_canvas {
                    self.dr.overlay = true;
                }
            }
        });
        for ax in 0..(if nd.two_d { 2 } else { 1 }) {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(if nd.two_d { if ax == 0 { "X" } else { "Y" } } else { "range" }).small());
                for (lbl, val) in [("min", &mut nd.min[ax]), ("default", &mut nd.def[ax]), ("max", &mut nd.max[ax])] {
                    let r = ui.add(crate::theme::drag_value(val).speed(0.02).prefix(format!("{lbl} ")).max_decimals(3));
                    changed |= r.changed();
                    committed |= r.drag_stopped() || r.lost_focus();
                }
            });
        }
        if nd.on_canvas {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("anchor").small());
                let an =
                    |d: &Doc, i: Option<usize>| i.and_then(|i| d.nodes.get(i)).map_or("(none: absolute)".to_string(), |n| n.name.clone());
                let cur = an(self.doc.as_ref().unwrap(), nd.anchor);
                crate::theme::kit::ComboBox::from_id_salt(("danc", id)).selected_text(cur).width(120.0).show_ui(ui, |ui| {
                    if crate::theme::kit::selectable_label(ui, nd.anchor.is_none(), "(none: absolute)").clicked() {
                        nd.anchor = None;
                        changed = true;
                        committed = true;
                    }
                    let list: Vec<(usize, String)> = self
                        .doc
                        .as_ref()
                        .unwrap()
                        .nodes
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| {
                            self.doc.as_ref().unwrap().roots.contains(i) || self.doc.as_ref().unwrap().nodes[*i].parent.is_some()
                        })
                        .map(|(i, n)| (i, n.name.clone()))
                        .collect();
                    for (i, n) in list {
                        if crate::theme::kit::selectable_label(ui, nd.anchor == Some(i), &n).clicked() {
                            nd.anchor = Some(i);
                            changed = true;
                            committed = true;
                        }
                    }
                });
                if let Sel::Node(s) = self.sel {
                    if crate::theme::small(ui, "selected").on_hover_text("Anchor near the selected layer").clicked() {
                        nd.anchor = Some(s);
                        changed = true;
                        committed = true;
                    }
                }
                for (ax, l) in ["dx", "dy"].iter().enumerate() {
                    let r = ui.add(crate::theme::drag_value(&mut nd.pos[ax]).speed(1.0).prefix(format!("{l} ")));
                    changed |= r.changed();
                    committed |= r.drag_stopped() || r.lost_focus();
                }
                let r = ui.add(crate::theme::drag_value(&mut nd.size).speed(1.0).range(20.0..=600.0).prefix("size "));
                changed |= r.changed();
                committed |= r.drag_stopped() || r.lost_focus();
            });
            crate::theme::note(
                ui,
                crate::theme::Tone::Gold,
                "Drag the title chip over the canvas to move the control; drag inside it to change the value.",
            );
        }
        ui.add_space(2.0);
        ui.label(egui::RichText::new("Key positions").strong().small());
        let mut goto: Option<[f32; 2]> = None;
        let mut rm: Option<(usize, usize)> = None;
        for ax in 0..(if nd.two_d { 2 } else { 1 }) {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(if nd.two_d { if ax == 0 { "X:" } else { "Y:" } } else { "at:" }).small());
                let keys = if ax == 0 { &nd.kx } else { &nd.ky };
                for (i, k) in keys.iter().enumerate() {
                    let on = (v[ax] - k).abs() < 1e-4;
                    let r = ui
                        .add(crate::theme::kit::Button::new(format!("{k:.2}")).small().selected(on))
                        .on_hover_text("Click: move the drive here. Right-click: remove this position (and its keyforms)");
                    if r.clicked() {
                        let mut t = v;
                        t[ax] = *k;
                        goto = Some(t);
                    }
                    if r.secondary_clicked() {
                        rm = Some((ax, i));
                    }
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            if crate::theme::btn_any(ui, "Add key position")
                .on_hover_text("Adds the current value of the drive as a key position (a column / row of the keyform grid)")
                .clicked()
            {
                nd.add_key_pos(0, v[0]);
                if nd.two_d {
                    nd.add_key_pos(1, v[1]);
                }
                changed = true;
                committed = true;
            }
            if crate::theme::btn(ui, "Grid 3x3").on_hover_text("Min / default / max on every axis. Clears what is bound so far.").clicked()
            {
                nd.kx = vec![nd.min[0], nd.def[0], nd.max[0]];
                nd.kx.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
                if nd.two_d {
                    nd.ky = vec![nd.min[1], nd.def[1], nd.max[1]];
                    nd.ky.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
                }
                nd.binds.clear();
                changed = true;
                committed = true;
            }
            if crate::theme::btn(ui, "Grid 5x5").on_hover_text("Five key positions per axis (clears the bindings)").clicked() {
                let five = |lo: f32, hi: f32| (0..5).map(|i| lo + (hi - lo) * i as f32 / 4.0).collect::<Vec<f32>>();
                nd.kx = five(nd.min[0], nd.max[0]);
                if nd.two_d {
                    nd.ky = five(nd.min[1], nd.max[1]);
                }
                nd.binds.clear();
                changed = true;
                committed = true;
            }
        });
        if let Some((ax, i)) = rm {
            nd.remove_key_pos(ax, i);
            changed = true;
            committed = true;
        }
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            if crate::theme::btn_any(ui, "Key drive value")
                .on_hover_text(
                    "Record the current value at the playhead (the clip then animates this drive; keys appear as a row in the dope sheet)",
                )
                .clicked()
            {
                if self.mode != Mode::Animate {
                    self.set_mode(Mode::Animate);
                }
                self.set_drive_value(id, v);
                self.commit();
                self.status = format!("drive '{}' keyed at {:.2}s", d.name, self.t);
            }
            if crate::theme::btn(ui, "Reset").clicked() {
                self.set_drive_value(id, d.def);
                self.commit();
            }
        });
        ui.separator();
        ui.label(egui::RichText::new("Authoring").strong().small());
        let posing = self.dr.neutral.as_ref().is_some_and(|x| x.0 == id);
        if !posing {
            crate::theme::note(
                ui,
                crate::theme::Tone::Gold,
                "1. Move the drive to a key position (or press Add key position).  2. Start posing.  3. Edit layers / bones / meshes in Setup.  4. Record.",
            );
            if crate::theme::btn_any(ui, "Start posing")
                .on_hover_text("Captures the neutral pose and hides this drive's own effect so you edit the raw layers / bones")
                .clicked()
            {
                self.start_posing(id);
            }
        } else {
            ui.horizontal_wrapped(|ui| {
                crate::forge_ui::toggle(
                    ui,
                    &mut self.dr.only_sel,
                    "selected only",
                    "Record only the selected layer / bone instead of everything touched since posing started",
                );
                if crate::theme::btn_any(ui, "Record binding")
                    .on_hover_text("Stores the deltas vs. the neutral pose at this key position, then puts the layers back to neutral")
                    .clicked()
                {
                    let o = self.dr.only_sel;
                    self.record_binding(id, o);
                }
            });
            ui.horizontal_wrapped(|ui| {
                if crate::theme::btn(ui, "Record binding for selected").clicked() {
                    self.record_binding(id, true);
                }
                if crate::theme::btn(ui, "Record all touched").clicked() {
                    self.record_binding(id, false);
                }
                if crate::theme::btn(ui, "Cancel posing").on_hover_text("Throw the edits away and restore the neutral pose").clicked() {
                    self.stop_posing(true);
                }
                if crate::theme::btn(ui, "Finish").on_hover_text("Stop posing (keeps the current base pose)").clicked() {
                    self.stop_posing(false);
                }
            });
            ui.label(
                egui::RichText::new(format!(
                    "posing at {}",
                    if nd.two_d { format!("({:.2}, {:.2})", v[0], v[1]) } else { format!("{:.2}", v[0]) }
                ))
                .small()
                .color(theme::ACCENT),
            );
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(format!("Bindings ({})", nd.binds.len())).strong().small());
            self.add_binding_menu(ui, &mut nd, &mut changed, &mut committed);
        });
        let mut kill: Option<usize> = None;
        let (ncell, two, kxs, kys) = (nd.nearest_cell(v), nd.two_d, nd.kx.clone(), nd.ky.clone());
        for (bi, b) in nd.binds.iter_mut().enumerate() {
            let label = b.prop.label(self.doc.as_ref().unwrap());
            crate::theme::kit::Fold::new(
                egui::RichText::new(format!("{label}  ({} keyform{})", b.pts.len(), if b.pts.len() == 1 { "" } else { "s" })).small(),
            )
            .id_salt((id, bi))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let before = b.interp;
                    crate::theme::kit::ComboBox::from_id_salt(("bint", id, bi))
                        .selected_text(if b.interp == Interp::Linear { "linear" } else { "bezier" })
                        .width(70.0)
                        .show_ui(ui, |ui| {
                            crate::theme::kit::selectable_value(ui, &mut b.interp, Interp::Linear, "linear");
                            crate::theme::kit::selectable_value(ui, &mut b.interp, Interp::Bezier, "bezier (ease)");
                        });
                    if before != b.interp {
                        changed = true;
                        committed = true;
                    }
                    if crate::theme::small(ui, crate::theme::danger("Remove binding")).clicked() {
                        kill = Some(bi);
                    }
                });
                let (ci, cj) = ncell;
                let mut rm_pt: Option<(usize, usize)> = None;
                for p in b.pts.iter_mut() {
                    ui.horizontal(|ui| {
                        let pos = if two {
                            format!("({:.2}, {:.2})", kxs.get(p.i).copied().unwrap_or(0.0), kys.get(p.j).copied().unwrap_or(0.0))
                        } else {
                            format!("at {:.2}", kxs.get(p.i).copied().unwrap_or(0.0))
                        };
                        ui.label(egui::RichText::new(pos).small().color(if p.i == ci && p.j == cj {
                            theme::ACCENT
                        } else {
                            theme::TEXT_SECONDARY
                        }));
                        if p.v.len() == 1 {
                            let r = ui.add(
                                crate::theme::drag_value(&mut p.v[0]).speed(if b.prop.discrete() { 1.0 } else { 0.05 }).max_decimals(3),
                            );
                            changed |= r.changed();
                            committed |= r.drag_stopped() || r.lost_focus();
                        } else {
                            ui.label(egui::RichText::new(format!("{} offsets", p.v.len() / 2)).small());
                            if crate::theme::small(ui, "x0.5").clicked() {
                                p.v.iter_mut().for_each(|x| *x *= 0.5);
                                changed = true;
                                committed = true;
                            }
                            if crate::theme::small(ui, "x2").clicked() {
                                p.v.iter_mut().for_each(|x| *x *= 2.0);
                                changed = true;
                                committed = true;
                            }
                        }
                        if crate::theme::icon_btn(ui, "close", "").on_hover_text("Delete this keyform").clicked() {
                            rm_pt = Some((p.i, p.j));
                        }
                    });
                }
                if let Some((i, j)) = rm_pt {
                    b.del_pt(i, j);
                    changed = true;
                    committed = true;
                }
                if crate::theme::small(ui, "+ keyform at current position").clicked() {
                    let init = match &b.prop {
                        Prop::Switch(_) | Prop::Visible(_) => vec![1.0],
                        Prop::Ffd(n) => {
                            let nv = self.doc.as_ref().and_then(|d| d.layer(*n)).map_or(0, |l| l.mesh.n_verts());
                            vec![0.0; nv * 2]
                        }
                        _ => vec![0.0],
                    };
                    if b.pt(ci, cj).is_none() {
                        b.set_pt(ci, cj, init);
                        changed = true;
                        committed = true;
                    }
                }
            });
        }
        if let Some(bi) = kill {
            nd.binds.remove(bi);
            changed = true;
            committed = true;
        }
        if changed && nd != d {
            if let Some(x) = self.doc.as_mut().and_then(|dd| dd.ext.rigx.drive_mut(id)) {
                *x = nd;
            }
            bump_rev();
            self.dirty = true;
            self.refresh_pose();
        }
        if committed {
            self.commit();
        }
        if let Some(t) = goto {
            self.set_drive_value(id, t);
            self.commit();
        }
    }
    pub(super) fn add_binding_menu(&mut self, ui: &mut egui::Ui, nd: &mut Drive, changed: &mut bool, committed: &mut bool) {
        let sel = self.sel;
        let Some(doc) = &self.doc else { return };
        crate::theme::kit::menu_button(ui, "+ Add binding", |ui| {
            let mut add: Option<Prop> = None;
            match sel {
                Sel::None => {
                    crate::theme::note(ui, crate::theme::Tone::Gold, "Select a layer, group or bone first");
                }
                Sel::Bone(b) => {
                    for c in &Chan::ALL[..5] {
                        if crate::ui::menu::item(ui, "", &format!("bone {}", c.label())).clicked() {
                            add = Some(Prop::Bone { id: b, ch: *c });
                        }
                    }
                }
                Sel::Node(n) => {
                    for c in Chan::ALL {
                        if crate::ui::menu::item(ui, "", &c.label()).clicked() {
                            add = Some(Prop::Node { id: n, ch: c });
                        }
                    }
                    if crate::ui::menu::item(ui, "eye", "Visible").clicked() {
                        add = Some(Prop::Visible(n));
                    }
                    if doc.is_switch(n) && crate::ui::menu::item(ui, "switch", "Switch option").clicked() {
                        add = Some(Prop::Switch(n));
                    }
                    if let Some(l) = doc.layer(n) {
                        if crate::ui::menu::item(ui, "mesh", "Mesh deform").clicked() {
                            add = Some(Prop::Ffd(n));
                        }
                        crate::ui::menu::sub(ui, "effect", "Effect parameter", |ui| {
                            for f in &l.fx {
                                let Some(def) = fx_def(&f.ty) else { continue };
                                ui.label(egui::RichText::new(def.label).small().weak());
                                if crate::ui::menu::item(ui, "", "amount").clicked() {
                                    add = Some(Prop::Fx { node: n, fx: f.id, key: "amount".into() });
                                    ui.close();
                                }
                                for p in def.params.iter().filter(|p| p.choice.is_empty()) {
                                    if crate::ui::menu::item(ui, "", &p.label).clicked() {
                                        add = Some(Prop::Fx { node: n, fx: f.id, key: p.key.into() });
                                        ui.close();
                                    }
                                }
                            }
                            if l.fx.is_empty() {
                                ui.weak("no effects on this layer");
                            }
                        });
                        if doc.ext.liquids.contains_key(&n) {
                            crate::ui::menu::sub(ui, "liquid", "Liquid parameter", |ui| {
                                for k in LIQUID_KEYS {
                                    if crate::ui::menu::item(ui, "", &k).clicked() {
                                        add = Some(Prop::Liquid { node: n, key: k.into() });
                                        ui.close();
                                    }
                                }
                            });
                        }
                    }
                    if let Some(e) = doc.fx.effect_layers.get(&n) {
                        crate::ui::menu::sub(ui, "filter", "Screen FX parameter", |ui| {
                            for it in &e.stack.items {
                                let Some(tp) = it.template() else { continue };
                                ui.label(egui::RichText::new(tp.label).small().weak());
                                if crate::ui::menu::item(ui, "", "amount").clicked() {
                                    add = Some(Prop::Effect(crate::screenfx::stack::FxStack::anim_name(
                                        &crate::screenfx::rigdoc::prefix(n),
                                        it.uid,
                                        "amount",
                                    )));
                                    ui.close();
                                }
                                for p in tp.params.iter().filter(|p| p.kind != crate::screenfx::lib::PKind::Color) {
                                    if crate::ui::menu::item(ui, "", &p.label).clicked() {
                                        add = Some(Prop::Effect(crate::screenfx::stack::FxStack::anim_name(
                                            &crate::screenfx::rigdoc::prefix(n),
                                            it.uid,
                                            p.key,
                                        )));
                                        ui.close();
                                    }
                                }
                            }
                        });
                    }
                }
            }
            if let Some(p) = add {
                if !nd.binds.iter().any(|b| b.prop == p) {
                    nd.binds.push(Binding { prop: p, interp: Interp::Linear, pts: vec![] });
                    *changed = true;
                    *committed = true;
                }
                ui.close();
            }
        });
    }
}
