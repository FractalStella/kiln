use super::{selection::top_level, *};
use crate::{gfx::rig2d::rig::scene::Attach, theme};

pub const ATTACH_TIP: &str = "Pinned fixes the whole layer (or group) rigidly to one bone: it moves, rotates and scales with the bone like a sprite parented to a bone in Spine / Moho. No mesh deformation, no weights; the layer keeps its current position on screen and you can still move / key it relative to the bone.\nBIND (Mesh & skin) is different: automatic-weight skinning, the mesh bends between several bones.";
pub const BIND_TIP: &str = "Skinned = auto-weight skinning: every point follows its nearest bones, so the layer bends (arms, tails, hair). Use Pinned instead to move a whole layer rigidly with one bone.";

impl Rig2d {
    pub(super) fn bone_name(&self, id: u32) -> String {
        self.doc
            .as_ref()
            .and_then(|d| d.bones.iter().find(|b| b.id == id))
            .map_or("?".into(), |b| crate::gfx::rig2d::rig::display_name(&b.name).to_string())
    }
    pub(super) fn attach_nodes(&mut self, nodes: &[Id], to: Option<Attach>) {
        let Some(doc) = self.doc.as_mut() else { return };
        let ids = {
            let d = &*doc;
            top_level(nodes, |i| d.nodes.get(i).and_then(|n| n.parent))
        };
        let (n, skipped) = doc.set_attach(&ids, to.clone());
        let what = match &to {
            Some(a) => format!("attached to bone '{}'", self.bone_name(a.bone)),
            None => "detached from its bone".into(),
        };
        self.status = if n == 0 && skipped.is_empty() {
            "Nothing to change".into()
        } else {
            crate::pl(format!(
                "{n} item(s) {what}{}",
                if skipped.is_empty() { String::new() } else { format!(" · skipped: {}", skipped.join("; ")) }
            ))
        };
        self.dirty = true;
        self.refresh_pose();
        self.commit();
    }
    pub(super) fn bind_nodes_to_chain(&mut self, nodes: &[Id], bone: u32) {
        let Some(doc) = self.doc.as_ref() else { return };
        let mut set = vec![bone];
        set.extend(doc.bone_descendants(bone).into_iter().map(|(b, _)| b));
        self.bind_nodes_to_bones(nodes, set);
    }
    pub(super) fn bind_nodes_to_bones(&mut self, nodes: &[Id], mut set: Vec<u32>) {
        let sharp = self.sharp;
        let Some(doc) = self.doc.as_mut() else { return };
        set.sort();
        set.dedup();
        if set.is_empty() {
            return;
        }
        let mut layers: Vec<Id> = vec![];
        let mut stack: Vec<Id> = nodes.to_vec();
        while let Some(i) = stack.pop() {
            if i >= doc.nodes.len() {
                continue;
            }
            match &doc.nodes[i].kind {
                Kind::Layer(_) => {
                    if !layers.contains(&i) && !doc.fx.is_effect(i) {
                        layers.push(i)
                    }
                }
                Kind::Group { children } => stack.extend(children.iter().copied()),
            }
        }
        let mut n = 0;
        let mut skipped = 0;
        for l in layers {
            if doc.ext.scene.attach.contains_key(&l) {
                skipped += 1;
                continue;
            }
            doc.auto_bind(l, &set, sharp);
            n += 1;
        }
        let names: Vec<String> = set
            .iter()
            .filter_map(|b| doc.bones.iter().find(|x| x.id == *b))
            .map(|b| crate::gfx::rig2d::rig::display_name(&b.name).to_string())
            .collect();
        self.bind_set = set.iter().copied().collect();
        self.status = crate::pl(format!(
            "{n} layer(s) skinned to {} with automatic weights{} - refine with the Weights tool (W), or untick bones under Rig in the inspector",
            names.join(", "),
            if skipped > 0 { format!(" ({skipped} attached layer(s) skipped: detach them first)") } else { String::new() }
        ));
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
        self.commit();
    }

    pub(super) fn nearest_bone(&self, id: Id) -> Option<u32> {
        let d = self.doc.as_ref()?;
        let mut pts: Vec<V2> = vec![];
        let mut st = vec![id];
        while let Some(n) = st.pop() {
            st.extend_from_slice(d.children(n));
            if let Some((_, v)) = self.layer_world.iter().find(|(i, _)| *i == n) {
                pts.extend(v.iter().copied());
            }
        }
        let c = if pts.is_empty() {
            self.pose.as_ref().and_then(|p| p.nodes.get(id)).map(|p| [p.world[4], p.world[5]])?
        } else {
            let n = pts.len() as f32;
            [pts.iter().map(|p| p[0]).sum::<f32>() / n, pts.iter().map(|p| p[1]).sum::<f32>() / n]
        };
        d.bones
            .iter()
            .filter_map(|b| self.bone_ends(b.id).map(|(h, t, _)| (b.id, ((h[0] + t[0]) / 2.0 - c[0]).hypot((h[1] + t[1]) / 2.0 - c[1]))))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|x| x.0)
    }
    pub(super) fn rig_section(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(doc) = &self.doc else { return };
        if id >= doc.nodes.len() {
            return;
        }
        let is_layer = doc.layer(id).is_some();
        let is_cam = doc.ext.scene.cameras.contains_key(&id);
        let att = doc.attach_of(id).cloned();
        let bind: Option<Vec<u32>> = doc.layer(id).and_then(|l| l.bind.as_ref().map(|b| b.bones.clone()));
        let inner_bound = !is_layer && self.layers_under(&[id]).iter().any(|l| doc.layer(*l).is_some_and(|x| x.bind.is_some()));
        let bones: Vec<(u32, String)> = doc.bones.iter().map(|b| (b.id, b.name.clone())).collect();
        let state = if att.is_some() {
            1
        } else if bind.is_some() || inner_bound {
            2
        } else {
            0
        };
        let title = match state {
            1 => format!("Rig  ·  pinned to {}", att.as_ref().map_or("?".into(), |a| self.bone_name(a.bone))),
            2 => "Rig  ·  skinned".to_string(),
            _ => "Rig".to_string(),
        };
        if !crate::theme::kit::fold(ui, "rig", &title, state != 0) {
            return;
        }
        if bones.is_empty() {
            crate::theme::empty_note(ui, "select", "Draw bones first (B, Setup mode)", "then pin or skin this to them.");
            return;
        }
        let mut pick = state;
        ui.horizontal(|ui| {
            crate::theme::kit::selectable_value(ui, &mut pick, 0, "Free").on_hover_text("Follows only its parent group");
            crate::theme::kit::selectable_value(ui, &mut pick, 1, "Pinned to bone").on_hover_text(ATTACH_TIP);
            if !is_cam {
                crate::theme::kit::selectable_value(ui, &mut pick, 2, "Skinned to bones").on_hover_text(BIND_TIP);
            }
        });
        if pick != state {
            let before = self.undo.last().cloned();
            let layers = if is_layer { vec![id] } else { self.layers_under(&[id]) };
            if state == 1 {
                self.attach_nodes(&[id], None);
            }
            if state == 2 && pick != 2 {
                for l in &layers {
                    if let Some(x) = self.doc.as_mut().and_then(|d| d.layer_mut(*l)) {
                        x.bind = None;
                    }
                }
                bump_rev();
                self.dirty = true;
                self.refresh_pose();
                self.commit();
            }
            match pick {
                1 => {
                    let b = self.nearest_bone(id).unwrap_or(bones[0].0);
                    self.attach_nodes(&[id], Some(Attach { bone: b, ..Default::default() }));
                }
                2 => {
                    let all: Vec<u32> = bones.iter().map(|b| b.0).collect();
                    let picked: Vec<u32> = {
                        let p = self.sel_items().1;
                        if p.is_empty() { self.qa.last_bones.iter().copied().filter(|b| all.contains(b)).collect() } else { p }
                    };
                    let set: Vec<u32> = if !picked.is_empty() {
                        picked
                    } else if self.bind_set.is_empty() {
                        all.clone()
                    } else {
                        all.iter().copied().filter(|b| self.bind_set.contains(b)).collect()
                    };
                    let set = if set.is_empty() { all } else { set };
                    let sh = self.sharp;
                    if let Some(d) = self.doc.as_mut() {
                        for l in &layers {
                            d.auto_bind(*l, &set, sh);
                        }
                    }
                    self.status = crate::pl(format!(
                        "Skinned {} layer(s) to {} bone(s) with automatic weights: refine with the Weights tool (W)",
                        layers.len(),
                        set.len()
                    ));
                    bump_rev();
                    self.dirty = true;
                    self.refresh_pose();
                    self.commit();
                }
                _ => {}
            }
            self.one_step(before);
            return;
        }
        match state {
            1 => {
                let a = att.unwrap();
                let mut np: Option<u32> = None;
                ui.horizontal(|ui| {
                    ui.label("Bone");
                    crate::theme::kit::ComboBox::from_id_salt(("pin_bone", id)).selected_text(self.bone_name(a.bone)).show_ui(ui, |ui| {
                        for (b, n) in &bones {
                            if crate::theme::kit::selectable_label(ui, a.bone == *b, n).clicked() {
                                np = Some(*b);
                            }
                        }
                    });
                });
                let mut fl = (a.rot, a.scale);
                ui.horizontal(|ui| {
                    crate::forge_ui::toggle(ui, &mut fl.0, "Follow rotation", "Off: follows the bone's position only and stays upright");
                    crate::forge_ui::toggle(ui, &mut fl.1, "Follow scale", "Off: keeps its size when the bone is scaled");
                });
                if np.is_some() || fl != (a.rot, a.scale) {
                    self.attach_nodes(&[id], Some(Attach { bone: np.unwrap_or(a.bone), rot: fl.0, scale: fl.1 }));
                }
                crate::theme::note(ui, crate::theme::Tone::Gold, "Moves rigidly with the bone; Transform values are relative to it.");
            }
            2 => {
                let cur: Vec<u32> = if let Some(b) = &bind {
                    b.clone()
                } else {
                    let d = self.doc.as_ref().unwrap();
                    let mut v: Vec<u32> = self
                        .layers_under(&[id])
                        .iter()
                        .filter_map(|l| d.layer(*l).and_then(|x| x.bind.as_ref()))
                        .flat_map(|b| b.bones.clone())
                        .collect();
                    v.sort();
                    v.dedup();
                    v
                };
                let mut set = cur.clone();
                crate::theme::note(ui, crate::theme::Tone::Gold, "Bones that bend it (untick to leave a bone out):");
                ui.horizontal_wrapped(|ui| {
                    for (b, n) in &bones {
                        let mut on = set.contains(b);
                        if crate::theme::kit::checkbox(ui, &mut on, n).changed() {
                            if on {
                                set.push(*b);
                            } else {
                                set.retain(|x| x != b);
                            }
                        }
                    }
                });
                let mut smooth = 8.5 - self.sharp;
                let r = ui
                    .add(crate::theme::slider(&mut smooth, 0.5..=8.0).text("Smoothness").show_value(false))
                    .on_hover_text("How softly the weights blend between bones: right = soft rubbery bends, left = stiff segments");
                self.sharp = 8.5 - smooth;
                let rebind = set != cur || r.drag_stopped() || r.lost_focus();
                ui.horizontal(|ui| {
                    if !self.qa.simple
                        && theme::icon_text_button(
                            ui,
                            "weights",
                            "Paint weights",
                            self.tool == Tool::Weights,
                            "Weights tool (W): paint how strongly each bone moves this layer",
                        )
                        .clicked()
                    {
                        self.set_tool(Tool::Weights);
                    }
                    if crate::theme::btn(ui, "Re-skin")
                        .on_hover_text("Recompute the automatic weights (painted weights are replaced)")
                        .clicked()
                    {
                        self.reskin(id, &set);
                    }
                });
                if rebind && !set.is_empty() {
                    self.bind_set = set.iter().copied().collect();
                    self.reskin(id, &set);
                }
            }
            _ => {}
        }
    }
    fn reskin(&mut self, id: Id, set: &[u32]) {
        let layers = {
            let d = self.doc.as_ref();
            if d.is_some_and(|d| d.layer(id).is_some()) { vec![id] } else { self.layers_under(&[id]) }
        };
        let sh = self.sharp;
        if let Some(d) = self.doc.as_mut() {
            for l in &layers {
                if !d.ext.scene.attach.contains_key(l) {
                    d.auto_bind(*l, set, sh);
                }
            }
        }
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
        self.commit();
    }
    pub(super) fn bone_layers_ui(&mut self, ui: &mut egui::Ui, b: u32) {
        let Some(doc) = &self.doc else { return };
        let pinned: Vec<(Id, String)> = doc
            .ext
            .scene
            .attach
            .iter()
            .filter(|(i, a)| a.bone == b && **i < doc.nodes.len() && doc.is_live(**i))
            .map(|(i, _)| (*i, doc.nodes[*i].name.clone()))
            .collect();
        let skinned: Vec<(Id, String)> = (0..doc.nodes.len())
            .filter(|i| doc.is_live(*i) && doc.layer(*i).is_some_and(|l| l.bind.as_ref().is_some_and(|bd| bd.bones.contains(&b))))
            .map(|i| (i, doc.nodes[i].name.clone()))
            .collect();
        if !crate::theme::kit::fold(ui, "blayers", &format!("Layers on this bone  ·  {}", pinned.len() + skinned.len()), false) {
            return;
        }
        if pinned.is_empty() && skinned.is_empty() {
            crate::theme::empty_note(
                ui,
                "empty",
                "None yet",
                "Select layers and this bone together (Ctrl+click) to pin or skin them, or use a layer's Rig section.",
            );
        }
        for (list, pin) in [(pinned, true), (skinned, false)] {
            for (id, name) in list {
                ui.horizontal(|ui| {
                    theme::icon_mark(ui, if pin { "anchor" } else { "bone" }, theme::TEXT_SECONDARY);
                    if crate::theme::kit::link(ui, &name)
                        .on_hover_text(if pin { "Pinned (rigid). Click to select" } else { "Skinned (bends). Click to select" })
                        .clicked()
                    {
                        self.sel_only(Sel::Node(id));
                    }
                    if pin && crate::theme::small(ui, "Unpin").on_hover_text("Detach (keeps its position on screen)").clicked() {
                        self.attach_nodes(&[id], None);
                    }
                });
            }
        }
    }

    pub(super) fn rig_selection_ui(&mut self, ui: &mut egui::Ui, nodes: &[Id], bones: &[u32]) {
        let Some(doc) = &self.doc else { return };
        if nodes.is_empty() || doc.bones.is_empty() {
            return;
        }
        let list: Vec<(u32, String)> = doc.bones.iter().map(|b| (b.id, b.name.clone())).collect();
        ui.label(egui::RichText::new("Rig the selection").strong().small().color(theme::TEXT_SECONDARY));
        let t: Option<u32> = if let Some(b) = bones.first() {
            ui.label(format!("Bone: {}  (the selected bone)", self.bone_name(*b)));
            Some(*b)
        } else {
            let mut pick = self.sc.rig_bone.filter(|b| list.iter().any(|x| x.0 == *b));
            ui.horizontal(|ui| {
                ui.label("Bone").on_hover_text("Pick the bone, or Ctrl+click one in the bone list");
                let text = pick.map_or("(pick a bone)".to_string(), |b| self.bone_name(b));
                crate::theme::kit::ComboBox::from_id_salt("rig_sel_bone").selected_text(text).show_ui(ui, |ui| {
                    for (id, n) in &list {
                        crate::theme::kit::selectable_value(ui, &mut pick, Some(*id), n);
                    }
                });
            });
            self.sc.rig_bone = pick;
            pick
        };
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(t.is_some(), crate::theme::kit::Button::new("Pin all to bone"))
                .on_disabled_hover_text("Select a bone first")
                .on_hover_text(ATTACH_TIP)
                .clicked()
            {
                if let Some(b) = t {
                    self.attach_nodes(nodes, Some(Attach { bone: b, ..Default::default() }));
                }
            }
            if bones.is_empty()
                && crate::theme::btn(ui, "Skin to all bones").on_hover_text("Automatic-weight skinning to every bone").clicked()
            {
                self.bind_nodes_to_bones(nodes, list.iter().map(|b| b.0).collect());
            }
            if bones.len() > 1 {
                if crate::theme::btn_any(ui, crate::util::text::pl(format!("Skin to the {} selected bone(s)", bones.len())))
                    .on_hover_text("Automatic-weight skinning to exactly the selected bones")
                    .clicked()
                {
                    self.bind_nodes_to_bones(nodes, bones.to_vec());
                }
            } else {
                if ui
                    .add_enabled(t.is_some(), crate::theme::kit::Button::new("Skin to bone only"))
                    .on_disabled_hover_text("Select a bone first")
                    .on_hover_text("Automatic-weight skinning to just this bone")
                    .clicked()
                {
                    if let Some(b) = t {
                        self.bind_nodes_to_bones(nodes, vec![b]);
                    }
                }
                if ui
                    .add_enabled(t.is_some(), crate::theme::kit::Button::new("Skin to bone + children"))
                    .on_disabled_hover_text("Select a bone first")
                    .on_hover_text(
                        "The bone and every bone below it. To pick exactly which bones, Ctrl+click them on the canvas or in the bone list",
                    )
                    .clicked()
                {
                    if let Some(b) = t {
                        self.bind_nodes_to_chain(nodes, b);
                    }
                }
            }
            if crate::theme::btn_any(ui, "Free all")
                .on_hover_text("Detach the selected layers from their bones (they keep their on-screen position)")
                .clicked()
            {
                self.attach_nodes(nodes, None);
            }
        });
    }
}
