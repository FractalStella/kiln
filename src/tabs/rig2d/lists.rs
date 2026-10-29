//! Layer tree rows (eye, padlock, multi-select clicks), the right-click selection menu, the multi-edit inspector summary and the ANIMATE-mode delete dialog.
use super::*;
use crate::{rig::scene::Attach, theme};
use super::chrome;

impl Rig2d {
    pub(super) fn layer_tree_ui(&mut self, ui: &mut egui::Ui, ids: Vec<Id>, sn: &[Id]) {
        for id in ids.into_iter().rev() {
            let Some(doc) = self.doc.as_ref() else { return }; if id >= doc.nodes.len() { continue; }
            let (is_group, name, hidden, kids, blended) = { let n = &doc.nodes[id]; (matches!(n.kind, Kind::Group { .. }), n.name.clone(), n.hidden, if let Kind::Group { children } = &n.kind { children.clone() } else { vec![] }, matches!(&n.kind, Kind::Layer(l) if l.blend != Blend::Normal)) };
            let (own_lock, locked) = (doc.ext.locked.contains(&id), self.node_locked(id)); let selected = sn.contains(&id);
            let (is_fx, is_liq) = (doc.fx.is_effect(id), doc.ext.liquids.contains_key(&id)); let (in_switch, is_sw) = (doc.nodes[id].parent.is_some_and(|p| doc.is_switch(p)), doc.is_switch(id));
            let label = format!("{}{}{}", fx_layers::decorate(doc, id, &name), if blended { "  (blend)" } else { "" }, doc.attach_of(id).map_or(String::new(), |a| format!("  → {}", doc.bones.iter().find(|b| b.id == a.bone).map_or("?", |b| b.name.as_str()))));
            let is_cam = doc.ext.scene.cameras.contains_key(&id);
            let mut row: Option<egui::Response> = None;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                if in_switch || !selected || sn.len() <= 1 { self.tree_eye(ui, id); } else if theme::eye_toggle(ui, !hidden).clicked() { self.selection_set_hidden(sn, !hidden); }
                if theme::lock_toggle(ui, locked).clicked() { if own_lock || !locked { self.toggle_lock_row(Sel::Node(id)); } else { self.status = "Locked by a parent group: unlock the group to unlock this layer".into(); } }
                self.tree_opacity(ui, id, selected, sn);
                let tint = if hidden { theme::BONE3 } else if selected { theme::EMBER_HI } else { theme::BONE2 };
                if is_sw { theme::switch_icon(ui, tint); } else { chrome::inline_glyph(ui, if is_cam { "camera" } else if is_group { "group" } else if is_fx { "effect" } else if is_liq { "liquid" } else { "box" }, tint); }
                if !is_group { self.bound_icon(ui, id, tint); }
                let text = egui::RichText::new(&label); let text = if is_group { text.strong() } else { text }; let text = if hidden || locked { text.color(theme::BONE3) } else if selected { text.color(theme::EMBER_HI) } else { text };
                if is_group {
                    let resp = egui::CollapsingHeader::new(text).id_salt(id).default_open(true).show(ui, |ui| { self.layer_tree_ui(ui, kids, sn); });
                    row = Some(resp.header_response);
                } else { row = Some(ui.selectable_label(selected, text)); }
            });
            let Some(row) = row else { continue };
            if row.clicked() { let order = self.tree_order(); self.list_click(Sel::Node(id), &order); }
            if row.secondary_clicked() && !selected { self.sel_only(Sel::Node(id)); }
            row.context_menu(|ui| self.row_menu(ui));
        }
    }

    /// Right-click menu shared by the layer tree and the bone list: everything applies to the whole selection.
    pub(super) fn row_menu(&mut self, ui: &mut egui::Ui) {
        let (nodes, bones) = self.sel_items(); let n = nodes.len() + bones.len();
        ui.label(egui::RichText::new(format!("{n} selected")).small().color(theme::BONE3));
        let mut done = true;
        if ui.button("Lock selected").on_hover_text("Locked items cannot be picked, box-selected or moved on the canvas").clicked() { self.set_locks(&nodes, &bones, true); }
        else if ui.button("Unlock selected").clicked() { self.set_locks(&nodes, &bones, false); }
        else if ui.button("Lock all other layers").on_hover_text("Lock every layer except the selected ones, handy for working on one part").clicked() { self.lock_all_others(); }
        else if ui.button("Unlock all").clicked() { self.unlock_all(); }
        else { done = false; }
        if done { ui.close(); return; }
        ui.separator();
        if !nodes.is_empty() {
            let blist: Vec<(u32, String)> = self.doc.as_ref().map(|d| d.bones.iter().map(|b| (b.id, b.name.clone())).collect()).unwrap_or_default();
            if let (false, Some(b)) = (bones.is_empty(), bones.first().copied()) {
                if ui.button("Attach selected layers to selected bone").on_hover_text(attach::ATTACH_TIP).clicked() { self.attach_nodes(&nodes, Some(Attach { bone: b, ..Default::default() })); ui.close(); return; }
                if ui.button("Bind selected layers to this bone chain").on_hover_text(attach::BIND_TIP).clicked() { self.bind_nodes_to_chain(&nodes, b); ui.close(); return; }
            }
            let mut pick: Option<Option<u32>> = None;
            if !blist.is_empty() { ui.menu_button("Attach to bone", |ui| { ui.label(egui::RichText::new("Rigid, no skinning").small().color(theme::BONE3)); if ui.button("(none)  detach").clicked() { pick = Some(None); ui.close(); } for (id, n) in &blist { if ui.button(n).on_hover_text(attach::ATTACH_TIP).clicked() { pick = Some(Some(*id)); ui.close(); } } }); }
            if let Some(p) = pick { self.attach_nodes(&nodes, p.map(|bone| Attach { bone, ..Default::default() })); ui.close(); return; }
            ui.menu_button("Opacity", |ui| { for v in [100.0f32, 75.0, 50.0, 25.0, 0.0] { if ui.button(format!("{v:.0}%")).clicked() { self.set_opacity(&nodes, v); self.commit(); ui.close(); } } });
            if ui.button("Hide selected").clicked() { self.selection_set_hidden(&nodes, true); ui.close(); return; }
            if ui.button("Show selected").clicked() { self.selection_set_hidden(&nodes, false); ui.close(); return; }
            if ui.button("Group  (Ctrl+G)").clicked() { self.group_selection(); ui.close(); return; }
            if self.multi_actions_menu(ui, &nodes) { ui.close(); return; }
            if ui.button("Duplicate  (Ctrl+D)").clicked() { self.duplicate_selection(); ui.close(); return; }
            let mut pick = None; ui.menu_button("Blend mode", |ui| { for b in Blend::ALL { if ui.button(b.label()).clicked() { pick = Some(b); ui.close(); } } });
            if let Some(b) = pick { self.selection_set_blend(b); ui.close(); return; }
            ui.separator();
        }
        if ui.button("Delete  (Del)").clicked() { self.request_delete(); ui.close(); }
    }

    /// Summary above the primary item's inspector when several things are selected: shared transform fields and bulk actions.
    pub(super) fn multi_inspector(&mut self, ui: &mut egui::Ui) {
        let (nodes, bones) = self.sel_items(); if nodes.len() + bones.len() < 2 { return; }
        let Some(doc) = &self.doc else { return };
        let layers = nodes.iter().filter(|i| **i < doc.nodes.len() && doc.layer(**i).is_some()).count(); let groups = nodes.len() - layers.min(nodes.len());
        let title = format!("Selection: {}", [(layers, "layers"), (groups, "groups"), (bones.len(), "bones")].iter().filter(|(c, _)| *c > 0).map(|(c, l)| format!("{c} {l}")).collect::<Vec<_>>().join(", "));
        if chrome::sec(ui, "multi", &title, true) {
            ui.label(egui::RichText::new("Fields below change every selected item. The sections after this one belong to the primary item (the brightest outline).").small().color(theme::BONE3));
            let targets: Vec<Target> = nodes.iter().map(|i| Target::Node(*i)).chain(bones.iter().map(|b| Target::Bone(*b))).collect();
            let chans: &[Chan] = if nodes.is_empty() { &Chan::ALL[..5] } else { &Chan::ALL };
            egui::Grid::new("multi_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                for &c in chans {
                    let vals: Vec<f32> = targets.iter().filter(|t| !(matches!(t, Target::Bone(_)) && c == Chan::Alpha)).map(|t| self.cur_val(*t, c)).collect(); if vals.is_empty() { continue; }
                    let (lo, hi) = vals.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v))); let mixed = hi - lo > 1e-3; let mut v = vals[0];
                    ui.label(egui::RichText::new(chrome::chan_name(c)).small()).on_hover_text(chrome::chan_help(c));
                    let r = ui.add(egui::DragValue::new(&mut v).speed(if matches!(c, Chan::Sx | Chan::Sy | Chan::Alpha) { 0.02 } else { 1.0 }).max_decimals(2).custom_formatter(move |n, _| if mixed { "mixed".to_string() } else { format!("{n:.2}") }).custom_parser(|s| s.trim().parse::<f64>().ok()));
                    if r.changed() { for t in &targets { self.set_chan_nr(*t, c, v); } bump_rev(); self.dirty = true; self.refresh_pose(); }
                    if r.drag_stopped() || r.lost_focus() { self.commit(); }
                    ui.end_row();
                }
            });
            ui.horizontal_wrapped(|ui| {
                if !nodes.is_empty() {
                    let all_hidden = nodes.iter().all(|i| self.doc.as_ref().is_some_and(|d| *i < d.nodes.len() && d.nodes[*i].hidden));
                    if ui.small_button(if all_hidden { "Show all" } else { "Hide all" }).on_hover_text("Visibility of every selected layer / group").clicked() { self.selection_set_hidden(&nodes, !all_hidden); }
                }
                let all_locked = nodes.iter().all(|i| self.node_locked(*i)) && bones.iter().all(|b| self.bone_locked(*b));
                if ui.small_button(if all_locked { "Unlock all" } else { "Lock all" }).on_hover_text("Locked items cannot be picked or moved on the canvas").clicked() { self.set_locks(&nodes, &bones, !all_locked); }
                if nodes.len() > 1 && ui.small_button("Group").on_hover_text("Put the selected layers into a new group (Ctrl+G)").clicked() { self.group_selection(); }
                if nodes.len() > 1 && ui.small_button("Group meshes").on_hover_text("Group the layers and bind them all to the same bones (deform group)").clicked() { self.group_meshes(); }
                if nodes.len() > 1 && ui.small_button("Merge").on_hover_text("Rasterise the selected layers into one layer").clicked() { self.merge_selection(); }
                if !nodes.is_empty() && ui.small_button("Duplicate").on_hover_text("Copy the selected layers / groups (Ctrl+D)").clicked() { self.duplicate_selection(); }
                if ui.small_button("Delete").on_hover_text("Delete the whole selection (Del)").clicked() { self.request_delete(); }
            });
            self.rig_selection_ui(ui, &nodes, &bones);
            if layers > 0 {
                let cur = nodes.iter().find_map(|i| self.doc.as_ref().and_then(|d| d.layer(*i)).map(|l| l.blend)).unwrap_or(Blend::Normal); let mut b = cur; let mut pick = None;
                egui::ComboBox::from_id_salt("multi_blend").selected_text(format!("Blend: {}", cur.label())).show_ui(ui, |ui| { for x in Blend::ALL { if ui.selectable_value(&mut b, x, x.label()).clicked() { pick = Some(x); } } });
                if let Some(x) = pick { self.selection_set_blend(x); }
            }
        }
    }

    /// ANIMATE mode asks before deleting layers or bones (their keys go with them).
    pub(super) fn confirm_dialog(&mut self, ctx: &egui::Context) {
        if !self.multi.confirm { return; }
        let (n, b) = self.sel_items(); let mut act: Option<bool> = None;
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { act = Some(false); } if ctx.input(|i| i.key_pressed(egui::Key::Enter)) { act = Some(true); }
        egui::Window::new("Delete selection?").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.label(format!("Delete {} layer/group item(s) and {} bone(s)?", n.len(), b.len()));
            ui.label(egui::RichText::new("Their animation keys are removed too. Ctrl+Z brings everything back.").small().color(theme::BONE3));
            ui.horizontal(|ui| { if ui.button("Delete  (Enter)").clicked() { act = Some(true); } if ui.button("Cancel  (Esc)").clicked() { act = Some(false); } });
        });
        match act { Some(true) => { self.multi.confirm = false; self.delete_selection(); } Some(false) => self.multi.confirm = false, None => {} }
    }
}
