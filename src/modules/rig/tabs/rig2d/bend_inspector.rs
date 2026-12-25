// The inspector's part for the holes and bends of a layer.
use super::bend::{self, Bend, Curve, Portal};
use super::*;

impl Rig2d {
    pub(super) fn bend_inspector(&mut self, ui: &mut egui::Ui, id: Id) {
        let mine = self.bends_here();
        let has_layers = !self.layers_under(&[id]).is_empty();
        if mine.is_empty() {
            if !has_layers {
                return;
            }
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Hole").strong().color(accent()));
                if crate::theme::btn_any(ui, "Make a hole (J)")
                    .on_hover_text("Pick the Hole tool, then drag where the opening is: this object bends into it")
                    .clicked()
                {
                    self.tool = Tool::Hole;
                }
                if crate::theme::small(ui, "bend path only").on_hover_text("A path this object follows, without an opening").clicked() {
                    self.bend_template(id, false);
                }
            });
            return;
        }
        let show = self.show_anim();
        let mut del: Option<u32> = None;
        let mut conv: Option<(u32, Id, V2, V2)> = None;
        let mut want_sel: Option<Sel> = None;
        for b0 in mine {
            let mut b = b0.clone();
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(&b.name).strong().color(accent()));
                crate::forge_ui::toggle(ui, &mut b.enabled, "on", "");
                if crate::theme::small(ui, "delete").clicked() {
                    del = Some(b.id);
                }
            });
            if b.attract {
                let (mut moved, mut done) = (false, false);
                if let Some(lv) = self.doc.as_ref().zip(self.pose.as_ref()).and_then(|(d, ps)| b.live_in(d, ps)) {
                    ui.weak(if lv.w <= 0.0 {
                        "Out of reach: move the object's tip toward the hole.".to_string()
                    } else if Bend::depth(&lv) > 0.0 {
                        format!("Inside: {:.0} px deep", Bend::depth(&lv))
                    } else {
                        format!("Attracted {:.0}%", lv.w * 100.0)
                    });
                }
                macro_rules! sa {
                    ($ui:expr, $f:expr, $r:expr, $t:expr, $tip:expr) => {{
                        let r = $ui.add(crate::theme::slider(&mut $f, $r).text($t)).on_hover_text($tip);
                        moved |= r.changed();
                        done |= r.drag_stopped() || r.lost_focus();
                    }};
                }
                if let (Some(doc), Some(pose)) = (self.doc.as_ref(), self.pose.as_ref()) {
                    let p = b.portal.as_ref();
                    let (an, ab) = (p.and_then(|p| p.anchor), p.and_then(|p| p.anchor_bone));
                    let tgt = b.target;
                    let layer_name = |i: usize| doc.nodes.get(i).map_or("?".to_string(), |n| n.name.clone());
                    let cur = match (ab, an) {
                        (Some(bn), _) => format!("bone  {}", doc.bones.iter().find(|x| x.id == bn).map_or("?", |x| x.name.as_str())),
                        (None, Some(i)) => format!("layer  {}", layer_name(i)),
                        _ => "nothing (fixed in the scene)".to_string(),
                    };
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Attached to").strong());
                        ui.label(egui::RichText::new(&cur).color(if an.is_some() || ab.is_some() {
                            accent()
                        } else {
                            crate::theme::TEXT_MUTED
                        }));
                        if let (None, Some(i)) = (ab, an) {
                            if crate::theme::small(ui, "select").on_hover_text("Select the layer the hole is on").clicked() {
                                want_sel = Some(Sel::Node(i));
                            }
                        }
                        if let Some(bn) = ab {
                            if crate::theme::small(ui, "select").on_hover_text("Select the bone the hole is on").clicked() {
                                want_sel = Some(Sel::Bone(bn));
                            }
                        }
                    });
                    let layers: Vec<(usize, String)> = (0..doc.nodes.len())
                        .filter(|i| doc.is_live(*i) && !doc.fx.is_effect(*i) && !bend::in_subtree(doc, *i, tgt))
                        .map(|i| (i, doc.nodes[i].name.clone()))
                        .collect();
                    ui.horizontal(|ui| {
                        let mut pick: Option<(Option<usize>, Option<u32>)> = None;
                        crate::theme::kit::ComboBox::from_id_salt(("holeon_layer", b.id))
                            .selected_text("layer…")
                            .width(110.0)
                            .height(300.0)
                            .show_ui(ui, |ui| {
                                for (i, n) in &layers {
                                    if crate::theme::kit::selectable_label(ui, ab.is_none() && an == Some(*i), n).clicked() {
                                        pick = Some((Some(*i), None));
                                    }
                                }
                            });
                        if !doc.bones.is_empty() {
                            crate::theme::kit::ComboBox::from_id_salt(("holeon_bone", b.id))
                                .selected_text("bone…")
                                .width(110.0)
                                .height(300.0)
                                .show_ui(ui, |ui| {
                                    for bn in &doc.bones {
                                        if crate::theme::kit::selectable_label(ui, ab == Some(bn.id), &bn.name).clicked() {
                                            pick = Some((None, Some(bn.id)));
                                        }
                                    }
                                });
                        }
                        if (an.is_some() || ab.is_some())
                            && crate::theme::small(ui, "detach")
                                .on_hover_text("Keep the hole where it is but stop it following anything")
                                .clicked()
                        {
                            pick = Some((None, None));
                        }
                        if let Some((n, bo)) = pick {
                            b.reattach(Some(doc), pose, n, bo);
                            moved = true;
                            done = true;
                        }
                    });
                    crate::theme::note(ui, crate::theme::Tone::Gold, "The hole follows the bone or layer it is attached to.");
                }
                if let (Some(lv), Some(p)) =
                    (self.doc.as_ref().zip(self.pose.as_ref()).and_then(|(d, ps)| b.live_in(d, ps)), b.portal.as_ref())
                {
                    if crate::theme::small(ui, "re-fit to the object").on_hover_text("Measure the object again (its visible pixels) and rebuild the hole at the same spot - use this if it bends from the wrong place").clicked() {
                    conv = Some((b.id, b.target, lv.c, [lv.c[0] + lv.n[1] * p.rx, lv.c[1] - lv.n[0] * p.rx])); }
                }
                let ol = self
                    .doc
                    .as_ref()
                    .zip(self.pose.as_ref())
                    .and_then(|(d, ps)| b.live_in(d, ps))
                    .map_or(b.object_len(), |lv| lv.len)
                    .max(b.range * 0.5)
                    .max(10.0);
                sa!(ui, b.range, 1.0..=ol * 2.0, "reach px", "How far from the hole the tip starts bending toward it");
                sa!(ui, b.fit, 0.0..=1.0, "fit to the hole", "How much it narrows to the hole's width as it enters");
                if let Some(mut p) = b.portal.take() {
                    moved |= crate::forge_ui::toggle(ui, &mut p.hide, "Hidden inside", "");
                    let rx0 = p.rx;
                    sa!(ui, p.rx, 3.0..=600.0, "hole width", "Half width of the opening (also the pink rim handle)");
                    if p.rx != rx0 {
                        p.ry = (p.ry * p.rx / rx0.max(1e-3)).max(2.0);
                    }
                    let surf = p.body.or(p.anchor);
                    if surf.is_none() {
                        let tgt = b.target;
                        let others: Vec<(Id, String)> = self
                            .doc
                            .as_ref()
                            .map(|d| {
                                (0..d.nodes.len())
                                    .filter(|i| {
                                        d.layer(*i).is_some() && d.is_live(*i) && !d.fx.is_effect(*i) && !bend::in_subtree(d, *i, tgt)
                                    })
                                    .map(|i| (i, d.nodes[i].name.clone()))
                                    .collect()
                            })
                            .unwrap_or_default();
                        ui.horizontal(|ui| {
                            ui.label("Surface");
                            crate::theme::kit::ComboBox::from_id_salt(("holesurf", b.id)).selected_text("pick a layer").show_ui(ui, |ui| {
                                for (i, n) in &others {
                                    if crate::theme::kit::selectable_label(ui, false, n).clicked() {
                                        p.body = Some(*i);
                                        moved = true;
                                        done = true;
                                    }
                                }
                            });
                        });
                    }
                    let mut give = p.dimple;
                    let r = ui
                        .add_enabled(surf.is_some() || p.body.is_some(), crate::theme::slider(&mut give, 0.0..=120.0).text("Surface give"))
                        .on_hover_text("How much the surface around the hole stretches and sinks as it goes in")
                        .on_disabled_hover_text("The hole is not on a layer: pick the surface layer above to let it stretch and sink");
                    if r.changed() {
                        let f = if p.dimple.abs() > 1e-3 { give / p.dimple } else { 1.0 };
                        p.dimple = give;
                        p.push = if p.push.abs() > 1e-3 { p.push * f } else { give * 0.7 };
                        if give > 0.0 {
                            p.body = p.body.or(p.anchor);
                        }
                        moved = true;
                    }
                    done |= r.drag_stopped();
                    crate::theme::kit::Fold::new("Fine tuning").id_salt(("holefine", b.id)).show(ui, |ui| {
                        sa!(ui, p.push_r, 10.0..=800.0, "give radius", "");
                        sa!(ui, p.ripple, 0.0..=40.0, "ripple", "");
                        sa!(ui, p.depth_scale, 10.0..=800.0, "full give at depth", "");
                        sa!(ui, b.thick, 2.0..=400.0, "object half thickness", "Used for the fit");
                        moved |= crate::forge_ui::toggle(ui, &mut b.flip, "Other end is the tip", "");
                    });
                    b.portal = Some(p);
                }
                if b != b0 {
                    if let Some(x) = self.doc.as_mut().and_then(|d| d.ext.bends.iter_mut().find(|x| x.id == b.id)) {
                        *x = b.clone();
                    }
                    bump_rev();
                    self.dirty = true;
                    self.refresh_pose();
                }
                if done {
                    self.commit();
                }
                continue;
            }
            if let Some(p) = &b.portal {
                if ui.add(crate::theme::kit::Button::new(egui::RichText::new("Switch to an attracting hole (no path)").strong())).on_hover_text("Old path-style hole: replace it with one that pulls the object in when you move it near, and only hides what is inside the hole").clicked() {
                let (sn, cs) = p.rot.to_radians().sin_cos(); conv = Some((b.id, b.target, p.c, [p.c[0] + cs * p.rx, p.c[1] + sn * p.rx])); }
            }
            let (mut moved, mut done) = (false, false);
            let plen = b.path_len();
            let max_ins = plen + b.object_len() * 1.5;
            macro_rules! sl {
                ($ui:expr, $f:expr, $r:expr, $t:expr) => {{
                    let r = $ui.add(crate::theme::slider(&mut $f, $r).text($t));
                    moved |= r.changed();
                    done |= r.drag_stopped() || r.lost_focus();
                }};
            }
            let keyed = |a: Option<&Anim>, w: &str| a.is_some_and(|a| a.params.get(&bend::key(b0.id, w)).is_some_and(|k| !k.is_empty()));
            let cur = self.cur_anim().cloned();
            let mut key_ins = None;
            let mut key_swell = None;
            let mut key_pts = false;
            ui.horizontal(|ui| {
                let st = b.state(if show { cur.as_ref() } else { None }, self.t);
                let mut v = st.insertion - b.pulse_amp * (std::f32::consts::TAU * b.pulse_hz * self.t).sin();
                let r = ui
                    .add(crate::theme::slider(&mut v, 0.0..=max_ins).text("Depth"))
                    .on_hover_text("How far it is pushed along the path (same as dragging its glowing tip on the canvas)");
                if r.changed() {
                    if show {
                        key_ins = Some(v);
                    } else {
                        b.insertion = v;
                        moved = true;
                    }
                }
                if r.drag_stopped() {
                    done = true;
                }
                if crate::theme::icon_text_button(ui, "key", "", keyed(cur.as_ref(), "insertion"), "Key the depth at the playhead")
                    .clicked()
                {
                    key_ins = Some(v);
                    done = true;
                }
            });
            crate::theme::note(ui, crate::theme::Tone::Gold, "Tip pushes in. Pink moves the hole. Green bends.");
            let mut rm_portal = false;
            if let Some(mut p) = b.portal.take() {
                ui.horizontal(|ui| {
                    moved |= crate::forge_ui::toggle(ui, &mut p.hide, "Hidden inside the hole", "");
                    let mut give = p.dimple;
                    let r = ui
                        .add(crate::theme::slider(&mut give, 0.0..=120.0).text("Body give"))
                        .on_hover_text("How much the surface around the hole stretches and sinks as it goes in");
                    if r.changed() {
                        let f = if p.dimple.abs() > 1e-3 { give / p.dimple } else { 1.0 };
                        p.dimple = give;
                        p.push = if p.push.abs() > 1e-3 { p.push * f } else { give * 0.7 };
                        moved = true;
                    }
                    done |= r.drag_stopped();
                });
                crate::theme::kit::Fold::new("Fine tuning").id_salt(("bendfine", b.id)).show(ui, |ui| {
                    sl!(ui, p.feather, 0.0..=80.0, "Rim softness");
                    sl!(ui, p.rx, 4.0..=600.0, "Hole width");
                    sl!(ui, p.ry, 3.0..=600.0, "Hole depth");
                    sl!(ui, p.rot, -180.0..=180.0, "Hole tilt");
                    let others: Vec<(Id, String)> = self
                        .doc
                        .as_ref()
                        .unwrap()
                        .nodes
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| {
                            self.doc.as_ref().is_some_and(|d| {
                                (d.roots.contains(i) || d.nodes[*i].parent.is_some()) && !bend::in_subtree(d, *i, b.target)
                            })
                        })
                        .map(|(i, n)| (i, n.name.clone()))
                        .collect();
                    ui.horizontal(|ui| {
                        ui.label("Surface");
                        crate::theme::kit::ComboBox::from_id_salt(("bodyl", b.id))
                            .selected_text(
                                p.body.and_then(|x| others.iter().find(|o| o.0 == x)).map_or("none".to_string(), |o| o.1.clone()),
                            )
                            .show_ui(ui, |ui| {
                                if crate::theme::kit::selectable_label(ui, p.body.is_none(), "none").clicked() {
                                    p.body = None;
                                    moved = true;
                                    done = true;
                                }
                                for (i, n) in &others {
                                    if crate::theme::kit::selectable_label(ui, p.body == Some(*i), n).clicked() {
                                        p.body = Some(*i);
                                        moved = true;
                                        done = true;
                                    }
                                }
                            });
                    });
                    sl!(ui, p.push_r, 10.0..=800.0, "Give radius");
                    sl!(ui, p.ripple, 0.0..=40.0, "Ripple");
                    sl!(ui, p.ripple_freq, 0.01..=0.6, "Ripple frequency");
                    sl!(ui, p.depth_scale, 10.0..=800.0, "Full give at depth");
                    if crate::theme::small(ui, "remove the hole (keep the bend)").clicked() {
                        rm_portal = true;
                    }
                });
                b.portal = Some(p);
            } else if crate::theme::btn(ui, "+ hole at the end of the path").clicked() {
                let curve = Curve::new(&b.path, b.smooth);
                let (pc, tg) = curve.at(b.object_len() * 1.2);
                b.portal = Some(Portal { c: pc, rot: (tg[0]).atan2(-tg[1]).to_degrees(), ..Default::default() });
                moved = true;
                done = true;
            }
            crate::theme::kit::Fold::new("Shape & motion").id_salt(("bendshape", b.id)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let mut v = b.bulge;
                    let r = ui.add(crate::theme::slider(&mut v, -0.8..=2.0).text("Swelling"));
                    if r.changed() {
                        if show {
                            key_swell = Some(v);
                        } else {
                            b.bulge = v;
                            moved = true;
                        }
                    }
                    if r.drag_stopped() {
                        done = true;
                    }
                    if crate::theme::icon_text_button(ui, "key", "", keyed(cur.as_ref(), "swell"), "Key the swell at the playhead")
                        .clicked()
                    {
                        key_swell = Some(v);
                        done = true;
                    }
                });
                sl!(ui, b.bulge_w, 5.0..=300.0, "Swelling width");
                sl!(ui, b.bulge_pos, -200.0..=max_ins, "Swelling position");
                sl!(ui, b.bulge_speed, -600.0..=600.0, "Swelling travel px/s");
                sl!(ui, b.pulse_amp, 0.0..=120.0, "In-out pulse px");
                sl!(ui, b.pulse_hz, 0.0..=6.0, "Pulse Hz");
                let ol3 = b.object_len() * 3.0;
                sl!(ui, b.length, 0.0..=ol3, "Length on path (0 = own)");
                sl!(ui, b.preserve, 0.0..=1.0, "Keep volume");
                sl!(ui, b.twist, -720.0..=720.0, "Twist");
                sl!(ui, b.squeeze, 0.0..=0.9, "Squeeze at the rim");
                sl!(ui, b.squeeze_w, 5.0..=300.0, "Squeeze width");
                ui.horizontal_wrapped(|ui| {
                    moved |= crate::forge_ui::toggle(ui, &mut b.smooth, "Smooth path", "");
                    moved |= crate::forge_ui::toggle(ui, &mut b.flip, "Other end first", "");
                    if crate::theme::btn(ui, "key path").on_hover_text("Key all path points at the playhead (Animate mode)").clicked() {
                        key_pts = true;
                        done = true;
                    }
                    if crate::theme::btn(ui, "+ point").clicked() {
                        let n = b.path.len();
                        let l = b.path.last().copied().unwrap_or([0.0; 2]);
                        let p = if n >= 2 { b.path[n - 2] } else { [l[0] - 50.0, l[1]] };
                        b.path.push([l[0] + (l[0] - p[0]), l[1] + (l[1] - p[1])]);
                        moved = true;
                        done = true;
                    }
                    if b.path.len() > 2 && crate::theme::btn(ui, "- point").clicked() {
                        b.path.pop();
                        moved = true;
                        done = true;
                    }
                    if crate::theme::btn_any(ui, "more mesh detail")
                        .on_hover_text("Give the bent layers enough grid cells along their axis (<= 14 px) to curve smoothly")
                        .clicked()
                    {
                        self.auto_subdivide(b.id);
                        self.dirty = true;
                        done = true;
                    }
                });
            });
            if rm_portal {
                b.portal = None;
                moved = true;
                done = true;
            }
            if b != b0 {
                if let Some(x) = self.doc.as_mut().and_then(|d| d.ext.bends.iter_mut().find(|x| x.id == b.id)) {
                    *x = b.clone();
                }
                self.sync_bend_masks();
                bump_rev();
                self.dirty = true;
                self.refresh_pose();
            }
            if let Some(v) = key_ins {
                self.key_bend(b.id, "insertion", v);
            }
            if let Some(v) = key_swell {
                self.key_bend(b.id, "swell", v);
            }
            if key_pts {
                for (i, p) in b.path.clone().iter().enumerate() {
                    self.key_bend(b.id, &format!("p{i}x"), p[0]);
                    self.key_bend(b.id, &format!("p{i}y"), p[1]);
                }
            }
            if done || (moved && false) {
                self.commit();
            }
        }
        if let Some(sl) = want_sel {
            self.sel_only(sl);
        }
        if let Some((bid, tgt, c, rim)) = conv {
            if let Some(d) = self.doc.as_mut() {
                if let Some(m) = d.ext.bends.iter().find(|b| b.id == bid).and_then(|b| b.mask_id) {
                    d.ext.masks.retain(|x| x.id != m);
                }
                d.ext.bends.retain(|b| b.id != bid);
            }
            bump_rev();
            self.refresh_pose();
            self.make_hole(tgt, c, Some(rim));
            return;
        }
        if let Some(bid) = del {
            if let Some(d) = self.doc.as_mut() {
                if let Some(m) = d.ext.bends.iter().find(|b| b.id == bid).and_then(|b| b.mask_id) {
                    d.ext.masks.retain(|x| x.id != m);
                }
                d.ext.bends.retain(|b| b.id != bid);
            }
            self.ext_ui.x2.sel_bend = None;
            bump_rev();
            self.dirty = true;
            self.commit();
        }
    }
}
