use super::*;
use crate::{
    gfx::rig2d::rig::{phys, scene::Attach},
    theme,
};

impl Rig2d {
    pub(super) fn canvas_bar(&mut self, ui: &egui::Ui, origin: Pos2, view: Rect) {
        if self.sc.cam_view || self.doc.is_none() || self.tool != Tool::Select {
            return;
        }
        let (nodes, bones) = self.sel_items();
        let multi = nodes.len() + bones.len() > 1;
        if !multi && !matches!(self.sel, Sel::Bone(_)) {
            return;
        }
        let mut bb: Option<Rect> = None;
        let mut grow = |r: Rect| bb = Some(bb.map_or(r, |b| b.union(r)));
        for id in &nodes {
            if let Some(r) = self.node_screen_bounds(origin, *id) {
                grow(r);
            }
        }
        for b in &bones {
            if let Some((h, t, _)) = self.bone_ends(*b) {
                let (a, c) = (self.w2s(origin, h), self.w2s(origin, t));
                grow(Rect::from_two_pos(a, c));
            }
        }
        let Some(bb) = bb else { return };
        let has_bones = self.doc.as_ref().is_some_and(|d| !d.bones.is_empty());
        let n_layers = self.layers_under(&nodes).len();
        let all_hidden = !nodes.is_empty() && nodes.iter().all(|i| !self.own_visible(*i));
        let all_locked = nodes.iter().all(|i| self.node_locked(*i)) && bones.iter().all(|b| self.bone_locked(*b));
        let w = 8.0 * 32.0;
        let at = pos2(
            (bb.center().x - w / 2.0).clamp(view.min.x + 4.0, (view.max.x - w - 4.0).max(view.min.x + 4.0)),
            (bb.min.y - 44.0).clamp(view.min.y + 4.0, (view.max.y - 40.0).max(view.min.y + 4.0)),
        );
        let mut act: Option<u8> = None;
        let mut preset: Option<&'static str> = None;
        egui::Area::new(egui::Id::unique("rig2d_canvasbar")).fixed_pos(at).order(egui::Order::Foreground).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).inner_margin(2.0).show(ui, |ui| { ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 2.0;
                if !multi {
                    if theme::tool_button(ui, "bone", false, "Draw a child bone", "B", "Bone tool: drag from this bone's tip; keep dragging for a chain").clicked() { act = Some(10); }
                    if theme::tool_button(ui, "linked", self.qa.reparent.is_some(), "Set parent", "R", "Then click the new parent bone (empty space = no parent)").clicked() { act = Some(11); }
                    let r = theme::tool_button(ui, "physics", false, "Physics preset", "", "Jiggle / hair / tail presets for this bone and its children");
                    crate::ui::menu::of(&r).show(|ui| { for (name, tip) in phys::PRESETS { if crate::ui::menu::item(ui, "", &name).on_hover_text(*tip).clicked() { preset = Some(name); ui.close(); } } if crate::ui::menu::item(ui, "close", "Clear").clicked() { preset = Some(""); ui.close(); } });
                } else {
                    if nodes.len() > 1 && theme::tool_button(ui, "group", false, "Group", "Ctrl+G", "Put the selected layers into a new group").clicked() { act = Some(0); }
                    if has_bones && n_layers > 0 { let (lbl, tip) = match bones.len() { 0 => ("Skin to all bones", "Automatic-weight skinning to every bone. To use only some bones, Ctrl+click those bones too"), 1 => ("Skin to this bone + its children", "Automatic-weight skinning to the selected bone and every bone below it. Ctrl+click more bones to pick exactly which ones"), _ => ("Skin to the selected bones only", "Automatic-weight skinning to exactly the bones you selected, nothing else") };
                        if theme::tool_button(ui, "weights", false, lbl, "", tip).clicked() { act = Some(1); }
                        if bones.len() == 1 && theme::tool_button(ui, "bone", false, "Skin to this bone only", "", "Automatic-weight skinning to just the selected bone").clicked() { act = Some(12); } }
                    if !bones.is_empty() && !nodes.is_empty() && theme::tool_button(ui, "anchor", false, "Pin to the selected bone", "", "The layers move rigidly with the bone (no bending)").clicked() { act = Some(2); }
                    if n_layers > 1 && theme::tool_button(ui, "layers", false, "Merge into one layer", "", "Rasterise the selected layers into one new layer").clicked() { act = Some(3); }
                    if !nodes.is_empty() && theme::tool_button(ui, "eye", all_hidden, if all_hidden { "Show" } else { "Hide" }, "", "").clicked() { act = Some(4); }
                }
                if theme::tool_button(ui, "lock", all_locked, if all_locked { "Unlock" } else { "Lock" }, "", "Locked: can't be clicked or moved on the canvas").clicked() { act = Some(5); }
                if theme::tool_button(ui, "delete", false, "Delete", "Del", "").clicked() { act = Some(7); }
            }); });
        });
        if let (Some(p), Sel::Bone(b)) = (preset, self.sel) {
            self.apply_phys_preset(b, p);
        }
        match act {
            Some(0) => self.group_selection(),
            Some(11) => self.begin_reparent(),
            Some(12) => self.bind_nodes_to_bones(&nodes, bones.clone()),
            Some(1) if bones.len() > 1 => self.bind_nodes_to_bones(&nodes, bones.clone()),
            Some(1) => match bones.first() {
                Some(b) => self.bind_nodes_to_chain(&nodes, *b),
                None => {
                    let all: Vec<u32> = self.doc.as_ref().unwrap().bones.iter().map(|b| b.id).collect();
                    let sh = self.sharp;
                    let ls = self.layers_under(&nodes);
                    let mut n = 0;
                    if let Some(d) = self.doc.as_mut() {
                        for l in &ls {
                            if !d.ext.scene.attach.contains_key(l) {
                                d.auto_bind(*l, &all, sh);
                                n += 1;
                            }
                        }
                    }
                    self.status = crate::pl(format!("Skinned {n} layer(s) to {} bone(s): refine with the Weights tool (W)", all.len()));
                    bump_rev();
                    self.dirty = true;
                    self.refresh_pose();
                    self.commit();
                }
            },
            Some(2) => {
                if let Some(b) = bones.first() {
                    self.attach_nodes(&nodes, Some(Attach { bone: *b, ..Default::default() }));
                }
            }
            Some(3) => self.merge_selection(),
            Some(4) => self.selection_set_hidden(&nodes, !all_hidden),
            Some(5) => self.set_locks(&nodes, &bones, !all_locked),
            Some(7) => self.request_delete(),
            Some(10) => self.set_tool(Tool::Bone),
            _ => {}
        }
    }
}
