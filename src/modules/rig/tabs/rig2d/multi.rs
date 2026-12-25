use super::{drive_ui::POSING, *};

impl Rig2d {
    pub(super) fn layers_under(&self, nodes: &[Id]) -> Vec<Id> {
        self.doc.as_ref().map(|d| d.layers_under(nodes)).unwrap_or_default()
    }
    pub(super) fn bind_targets(&self, id: Id) -> Vec<Id> {
        let sn = self.sel_items().0;
        if sn.len() > 1 && sn.contains(&id) {
            let l = self.layers_under(&sn);
            if !l.is_empty() {
                return l;
            }
        }
        vec![id]
    }
    pub(super) fn bound_count(&self, b: u32) -> usize {
        let Some(doc) = &self.doc else { return 0 };
        (0..doc.nodes.len())
            .filter(|i| doc.layer(*i).is_some_and(|l| l.bind.as_ref().is_some_and(|bd| bd.used().contains(&b))) && doc.is_live(*i))
            .count()
    }
    /// The name of the one bone that moves a layer, in the layer's row. Cut so that the layer keeps most of the row.
    pub(super) fn bone_note(ui: &mut egui::Ui, bone: &str) {
        const SHARE: f32 = 0.4;
        let font = egui::FontId::proportional(crate::theme::text::SMALL);
        let name = crate::theme::elide(ui.painter(), bone, &font, ui.available_width() * SHARE, false);
        ui.label(egui::RichText::new(name).font(font).color(crate::theme::TEXT_MUTED));
    }

    pub(super) fn bound_icon(&self, ui: &mut egui::Ui, id: Id, tint: Color32) {
        let Some(bones) = self.doc.as_ref().and_then(|d| d.layer(id)).and_then(|l| l.bind.as_ref()).map(|b| b.used()) else { return };
        if bones.is_empty() {
            return;
        }
        let n = bones.len().min(4);
        let more = bones.len() - n;
        let w = 6.0 + n as f32 * 7.0 + if more > 0 { 16.0 } else { 0.0 };
        let (r, resp) = ui.allocate_exact_size(vec2(w, 18.0), egui::Sense::hover());
        let p = ui.painter();
        for (k, b) in bones.iter().take(n).enumerate() {
            let c = pos2(r.min.x + 6.0 + k as f32 * 7.0, r.center().y);
            p.circle_filled(c, 4.6, crate::theme::BAR);
            p.circle_filled(c, 3.6, super::images::bone_color(*b));
        }
        if more > 0 {
            p.text(
                pos2(r.max.x, r.center().y),
                egui::Align2::RIGHT_CENTER,
                format!("+{more}"),
                egui::FontId::proportional(crate::theme::text::SMALL),
                tint,
            );
        }
        let names: Vec<String> = bones.iter().map(|b| self.bone_name(*b)).collect();
        if let [name] = names.as_slice() {
            Self::bone_note(ui, name);
        }
        resp.on_hover_text(format!(
            "Skinned to {} bone{}: {}\n(each dot is the bone's colour on the canvas and in the bone list)",
            names.len(),
            if names.len() == 1 { "" } else { "s" },
            names.join(", ")
        ));
    }

    pub(super) fn group_meshes(&mut self) {
        let (nodes, sbones) = self.sel_items();
        let layers = self.layers_under(&nodes);
        if nodes.len() < 2 || layers.len() < 2 {
            self.status = "Group meshes: select two or more layers".into();
            return;
        }
        if self.refused_while_posing() {
            return;
        }
        let sharp = self.sharp;
        let Some(doc) = self.doc.as_mut() else { return };
        let mut set: Vec<u32> = if !sbones.is_empty() {
            sbones
        } else {
            layers.iter().filter_map(|l| doc.layer(*l).and_then(|x| x.bind.as_ref())).flat_map(|b| b.bones.iter().copied()).collect()
        };
        if set.is_empty() {
            set = doc.bones.iter().map(|b| b.id).collect();
        }
        set.sort();
        set.dedup();
        let gid = doc.group(&nodes);
        doc.nodes[gid].name = format!("Deform group {gid}");
        doc.ext.deform.insert(gid);
        let mut n = 0;
        if !set.is_empty() {
            for l in &layers {
                if doc.ext.scene.attach.contains_key(l) {
                    continue;
                }
                doc.auto_bind(*l, &set, sharp);
                n += 1;
            }
        }
        self.status = if set.is_empty() {
            crate::util::text::pl(format!("Deform group of {} layer(s) (no bones yet: bind the group once bones exist)", layers.len()))
        } else {
            crate::pl(crate::util::text::pl(format!("Deform group: {n} layer(s) share a binding to {} bone(s)", set.len())))
        };
        self.set_items(vec![gid], vec![], None);
        self.changed();
    }
    pub(super) fn refresh_deform_groups(&mut self, added: Option<u32>) -> usize {
        let sharp = self.sharp;
        self.doc.as_mut().map_or(0, |d| d.reskin_deform_groups(added, sharp))
    }
    pub(super) fn is_deform_group(&self, id: Id) -> bool {
        self.doc
            .as_ref()
            .is_some_and(|d| d.ext.deform.contains(&id) && matches!(d.nodes.get(id).map(|n| &n.kind), Some(Kind::Group { .. })))
    }
    pub(super) fn ungroup_meshes(&mut self, id: Id) {
        self.ungroup(id);
        if self.doc.as_ref().is_some_and(|d| !d.is_live(id)) {
            self.status = "Deform group dissolved (layers keep their weights)".into();
        }
    }

    pub(super) fn merge_selection(&mut self) {
        let nodes = self.sel_items().0;
        let Some(doc) = self.doc.as_mut() else { return };
        let done = match doc.merge_layers(&self.gpu, &nodes) {
            Ok(done) => done,
            Err(why) => {
                self.status = why;
                return;
            }
        };
        let name = &doc.nodes[done.layer].name;
        let (w, h) = doc.layer(done.layer).map_or((0, 0), |l| (l.w, l.h));
        self.status = crate::util::text::pl(format!("Merged {} layer(s) into '{name}' ({w} × {h}); Ctrl+Z undoes", done.count));
        self.sel_only(Sel::Node(done.layer));
        self.prune_multi();
        self.changed();
    }
    pub(super) fn shade_ui(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(mut s) = self.doc.as_ref().and_then(|d| d.layer(id)).map(|l| l.mesh.shade) else { return };
        let old = s;
        let mut done = false;
        ui.horizontal(|ui| { let r = crate::theme::kit::switch(ui, &mut s.on, "Soft shading", "Smooth lighting across the deformed mesh, derived from a blurred height of the layer's alpha. Rendered by the preview and by every compositor export (PNG / GIF / video / sprite sheet); glTF ignores it."); done |= r.changed(); });
        if s.on {
            let tips = [
                "How much the light darkens / brightens the surface",
                "Light direction in degrees (0 = from the right, 90 = from above, 180 = from the left)",
                "Blur radius of the height field in texels: larger = softer, rounder shading",
            ];
            let r = ui.add(crate::theme::slider(&mut s.strength, 0.0..=1.5).text("Strength")).on_hover_text(tips[0]);
            done |= r.drag_stopped() || r.lost_focus();
            let r = ui.add(crate::theme::slider(&mut s.angle, -180.0..=180.0).text("Light °")).on_hover_text(tips[1]);
            done |= r.drag_stopped() || r.lost_focus();
            let r = ui.add(crate::theme::slider(&mut s.soft, 1.0..=48.0).text("Softness px")).on_hover_text(tips[2]);
            done |= r.drag_stopped() || r.lost_focus();
        }
        if s != old {
            if let Some(l) = self.doc.as_mut().and_then(|d| d.layer_mut(id)) {
                l.mesh.shade = s;
            }
            bump_rev();
            self.dirty = true;
        }
        // Outside the check above: the value stays the same in the frame a slider is let go.
        if done {
            self.commit();
        }
    }
    pub(super) fn multi_actions_menu(&mut self, ui: &mut egui::Ui, nodes: &[Id]) -> bool {
        let Some(tops) = self.doc.as_ref().map(|d| d.tops(nodes)) else { return false };
        let posing = self.dr.neutral.is_some();
        if nodes.len() > 1 && crate::ui::menu::item_if(ui, !posing, "group", "Group meshes (deform group)").on_disabled_hover_text(POSING).on_hover_text("Group the selected layers and skin them all to the same bones (the selected bones, else the bones they already use) so they deform together").clicked() { self.group_meshes(); return true; }
        if nodes.len() > 1
            && crate::ui::menu::item(ui, "merge", "Merge layers")
                .on_hover_text("Rasterise the selected layers (blend, opacity, masks, deformation) into one new layer")
                .clicked()
        {
            self.merge_selection();
            return true;
        }
        if let [g] = tops[..] {
            if self.is_deform_group(g)
                && crate::ui::menu::item_if(ui, !posing, "ungroup", "Ungroup deform group").on_disabled_hover_text(POSING).clicked()
            {
                self.ungroup_meshes(g);
                return true;
            }
        }
        false
    }
}
