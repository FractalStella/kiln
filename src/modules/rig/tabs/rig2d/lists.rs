use super::chrome;
use super::*;
use crate::ui::window;
use crate::ui::tree_list::{Part, Row};
use crate::{gfx::rig2d::rig::scene::Attach, theme};

#[derive(Clone, Copy)]
pub struct LayerDrag(pub Id);

impl Rig2d {
    pub(super) fn layer_tree_ui(&mut self, ui: &mut egui::Ui, ids: Vec<Id>, sn: &[Id]) {
        self.layer_rows(ui, ids, sn, 0);
    }
    fn layer_rows(&mut self, ui: &mut egui::Ui, ids: Vec<Id>, sn: &[Id], depth: usize) {
        let rename_key = egui::Id::unique("rig2d_rename");
        for id in ids.into_iter().rev() {
            let Some(doc) = self.doc.as_ref() else { return };
            if id >= doc.nodes.len() {
                continue;
            }
            let (is_group, name, hidden, kids, blended) = {
                let n = &doc.nodes[id];
                (
                    matches!(n.kind, Kind::Group { .. }),
                    n.name.clone(),
                    n.hidden,
                    if let Kind::Group { children } = &n.kind { children.clone() } else { vec![] },
                    matches!(&n.kind, Kind::Layer(l) if l.blend != Blend::Normal)
                        || doc.ext.groups.get(&id).is_some_and(|g| g.isolated && g.blend() != Blend::Normal),
                )
            };
            let (own_lock, locked) = (doc.ext.locked.contains(&id), self.node_locked(id));
            let selected = sn.contains(&id);
            let (is_fx, is_liq, is_text) = (doc.fx.is_effect(id), doc.ext.liquids.contains_key(&id), doc.ext.texts.contains_key(&id));
            let (in_switch, is_sw) = (doc.nodes[id].parent.is_some_and(|p| doc.is_switch(p)), doc.is_switch(id));
            let doc_pin = doc.attach_of(id).map(|a| a.bone);
            let pinned = doc.attach_of(id).map(|a| doc.bones.iter().find(|b| b.id == a.bone).map_or("?".to_string(), |b| b.name.clone()));
            let label = fx_layers::decorate(doc, id, &name);
            let is_cam = doc.ext.scene.cameras.contains_key(&id);
            let open_key = egui::Id::unique(("rig2d_tree_open", id));
            let open = ui.data_mut(|d| *d.get_persisted_mut_or(open_key, true));
            let renaming = ui.data(|d| d.get_temp::<Id>(rename_key)) == Some(id);
            let mark = {
                let (sk, pin) = self.layer_bones(id);
                self.multi.bones.iter().copied().find(|b| sk.contains(b) || pin == Some(*b))
            };
            let tint = if hidden {
                theme::TEXT_MUTED
            } else if selected {
                theme::TEXT
            } else {
                theme::TEXT_SECONDARY
            };
            let ink = if hidden || locked { theme::TEXT_MUTED } else { theme::TEXT };
            let line = Row::new(egui::Id::unique(("rig2d_layer_row", id)), &label)
                .depth(depth)
                .height(theme::size::ROW)
                .selected(selected)
                .marked(mark.is_some())
                .ink(ink)
                .eye_right()
                .fold(is_group.then_some(open), if open { "Fold" } else { "Unfold" })
                .lock(locked)
                .renaming(renaming);
            let hr = line.show(ui, |ui, part| match part {
                Part::Eye => {
                    if in_switch || !selected || sn.len() <= 1 {
                        self.tree_eye(ui, id);
                    } else if theme::eye_toggle(ui, !hidden).clicked() {
                        self.selection_set_hidden(sn, !hidden);
                    }
                }
                Part::Picture => {
                    if is_sw {
                        theme::switch_icon(ui, tint);
                    } else {
                        let kind = if is_cam {
                            "camera"
                        } else if is_group {
                            "folder"
                        } else if is_fx {
                            "fxlayer"
                        } else if is_liq {
                            "liquid"
                        } else if is_text {
                            "text"
                        } else {
                            "box"
                        };
                        chrome::inline_glyph(ui, kind, tint);
                    }
                }
                Part::Name => {
                    let shown = crate::gfx::rig2d::rig::display_name(&name).to_string();
                    let mut buf = ui.data(|d| d.get_temp::<String>(rename_key.with("buf"))).unwrap_or_else(|| shown.clone());
                    let first = ui.data(|d| d.get_temp::<String>(rename_key.with("buf")).is_none());
                    let r = ui
                        .add(crate::theme::kit::TextEdit::singleline(&mut buf).desired_width(150.0))
                        .on_hover_text("Enter or click anywhere else to keep the name, Esc to cancel");
                    if first {
                        r.request_focus();
                    }
                    let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
                    let away =
                        !first && ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !r.rect.contains(p)));
                    if r.lost_focus() || esc || away {
                        if !esc && !buf.trim().is_empty() && buf != shown {
                            if let Some(d) = self.doc.as_mut() {
                                d.nodes[id].name = buf.trim().to_string();
                            }
                            self.commit();
                        }
                        ui.data_mut(|d| {
                            d.remove::<Id>(rename_key);
                            d.remove::<String>(rename_key.with("buf"));
                        });
                    } else {
                        ui.data_mut(|d| d.insert_temp(rename_key.with("buf"), buf));
                    }
                }
                Part::Marks => {
                    self.tree_opacity(ui, id, selected, sn);
                    if !is_group {
                        self.bound_icon(ui, id, tint);
                    }
                    if let Some(b) = &pinned {
                        let col = doc_pin.map_or(tint, images::bone_color);
                        let (rr, h) = ui.allocate_exact_size(vec2(16.0, 18.0), egui::Sense::hover());
                        theme::glyph(ui.painter(), "anchor", rr.center(), col);
                        h.on_hover_text(format!("Pinned to bone '{b}' (moves rigidly with it)"));
                    }
                    if blended {
                        let (rr, h) = ui.allocate_exact_size(vec2(16.0, 18.0), egui::Sense::hover());
                        theme::glyph(ui.painter(), "blend", rr.center(), tint.gamma_multiply(0.8));
                        h.on_hover_text("Uses a blend mode");
                    }
                }
            });
            if hr.fold_clicked {
                ui.data_mut(|d| d.insert_persisted(open_key, !open));
            }
            if hr.lock_clicked {
                if own_lock || !locked {
                    self.toggle_lock_row(Sel::Node(id));
                } else {
                    self.status = "Locked by a parent group: unlock the group to unlock this layer".into();
                }
            }
            // The colour of the picked bone this layer is skinned or pinned to.
            if let Some(b) = mark {
                let r = hr.row.rect;
                let c = images::bone_color(b);
                ui.painter().rect_filled(r, 2.0, c.gamma_multiply(0.10));
                ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(3.0, r.height())), 0.0, c);
            }
            if !renaming {
                let row = hr.row.on_hover_text(
                    "Click to select (Shift / Ctrl for several). Double-click to rename. Drag to reorder or drop onto a group. Right-click for actions.",
                );
                if row.double_clicked() {
                    ui.data_mut(|d| d.insert_temp(rename_key, id));
                } else if row.clicked() {
                    let order = self.tree_order();
                    self.list_click(Sel::Node(id), &order);
                }
                if row.secondary_clicked() && !selected {
                    self.sel_only(Sel::Node(id));
                }
                row.dnd_set_drag_payload(LayerDrag(id));
                if let Some(dragged) = row.dnd_hover_payload::<LayerDrag>() {
                    if dragged.0 != id {
                        let r = row.rect;
                        let y = ui.input(|i| i.pointer.hover_pos()).map_or(r.center().y, |p| p.y);
                        let f = (y - r.min.y) / r.height().max(1.0);
                        let into = is_group && !is_cam && f > 0.3 && f < 0.7;
                        let st = Stroke::new(2.0, theme::ACCENT);
                        if into {
                            ui.painter().rect_stroke(r, 2.0, st, egui::StrokeKind::Outside);
                        } else {
                            let yy = if f < 0.5 { r.min.y } else { r.max.y };
                            ui.painter().line_segment([pos2(r.min.x, yy), pos2(r.max.x + 40.0, yy)], st);
                        }
                    }
                }
                if let Some(dragged) = row.dnd_release_payload::<LayerDrag>() {
                    if dragged.0 != id {
                        let r = row.rect;
                        let y = ui.input(|i| i.pointer.interact_pos()).map_or(r.center().y, |p| p.y);
                        let f = (y - r.min.y) / r.height().max(1.0);
                        let into = is_group && !is_cam && f > 0.3 && f < 0.7;
                        self.multi.drop = Some((
                            dragged.0,
                            id,
                            if into {
                                0
                            } else if f < 0.5 {
                                1
                            } else {
                                -1
                            },
                        ));
                    }
                }
                crate::ui::menu::right_click(&row, |ui| self.row_menu(ui));
            }
            if is_group && open {
                self.layer_rows(ui, kids, sn, depth + 1);
            }
        }
    }
    pub(super) fn apply_layer_drop(&mut self) {
        let Some((id, onto, how)) = self.multi.drop.take() else { return };
        let Some(doc) = self.doc.as_ref() else { return };
        if id >= doc.nodes.len() || onto >= doc.nodes.len() {
            return;
        }
        let parent = if how == 0 { Some(onto) } else { doc.nodes[onto].parent };
        let mut p = parent;
        while let Some(x) = p {
            if x == id {
                self.status = "Cannot move a group into itself".into();
                return;
            }
            p = doc.nodes[x].parent;
        }
        if doc.fx.is_effect(id) && doc.ext.filter_layer == Some(id) {
            return;
        }
        self.place_node(id, parent, if how == 0 { None } else { Some((onto, how > 0)) });
    }
    pub(super) fn place_node(&mut self, id: Id, parent: Option<Id>, anchor: Option<(Id, bool)>) {
        let Some(doc) = self.doc.as_mut() else { return };
        if doc.ext.scene.attach.contains_key(&id) && doc.nodes[id].parent != parent {
            doc.set_attach(&[id], None);
        }
        let rest = doc.eval_pose(None, 0.0);
        let d = decompose(&mul(&inv(&parent.map_or(IDENT, |p| rest.nodes[p].world)), &rest.nodes[id].world));
        let old = doc.nodes[id].parent;
        {
            let sib = match old {
                Some(p) => {
                    if let Kind::Group { children } = &mut doc.nodes[p].kind {
                        children
                    } else {
                        return;
                    }
                }
                None => &mut doc.roots,
            };
            sib.retain(|x| *x != id);
        }
        {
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
            let at =
                anchor.and_then(|(a, above)| sib.iter().position(|x| *x == a).map(|i| if above { i + 1 } else { i })).unwrap_or(sib.len());
            sib.insert(at.min(sib.len()), id);
        }
        let n = &mut doc.nodes[id];
        n.parent = parent;
        n.xf.x = d.x;
        n.xf.y = d.y;
        n.xf.rot = d.rot;
        n.xf.sx = d.sx;
        n.xf.sy = d.sy;
        doc.sync_switches();
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
        self.commit();
    }
    pub(super) fn group_targets(&self, id: Id) -> Vec<(Id, String)> {
        let Some(d) = &self.doc else { return vec![] };
        let inside = |g: Id| {
            let mut p = Some(g);
            let mut n = 0;
            while let Some(x) = p {
                if x == id {
                    return true;
                }
                p = d.nodes.get(x).and_then(|n| n.parent);
                n += 1;
                if n > 256 {
                    break;
                }
            }
            false
        };
        d.nodes
            .iter()
            .enumerate()
            .filter(|(i, n)| matches!(n.kind, Kind::Group { .. }) && d.is_live(*i) && !inside(*i) && !d.ext.scene.cameras.contains_key(i))
            .map(|(i, n)| (i, n.name.clone()))
            .collect()
    }

    pub(super) fn row_menu(&mut self, ui: &mut egui::Ui) {
        let (nodes, bones) = self.sel_items();
        let n = nodes.len() + bones.len();
        ui.label(egui::RichText::new(format!("{n} selected")).small().color(theme::TEXT_MUTED));
        if let ([id], true) = (&nodes[..], bones.is_empty()) {
            let id = *id;
            if crate::ui::menu::item(ui, "pen", "Rename").clicked() {
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("rig2d_rename"), id));
                ui.close();
                return;
            }
            let (is_group, is_cam, is_sw, parent) = {
                let d = self.doc.as_ref().unwrap();
                (matches!(d.nodes[id].kind, Kind::Group { .. }), d.ext.scene.cameras.contains_key(&id), d.is_switch(id), d.nodes[id].parent)
            };
            let groups = self.group_targets(id);
            let mut to: Option<Option<Id>> = None;
            crate::ui::menu::sub(ui, "group", "Move to group", |ui| {
                if parent.is_some() && crate::ui::menu::item(ui, "", "(top level)").clicked() {
                    to = Some(None);
                    ui.close();
                }
                for (g, gn) in &groups {
                    if Some(*g) != parent && crate::ui::menu::item(ui, "", &gn).clicked() {
                        to = Some(Some(*g));
                        ui.close();
                    }
                }
            });
            if let Some(t) = to {
                self.place_node(id, t, None);
                ui.close();
                return;
            }
            if crate::ui::menu::item(ui, "up", "Bring forward").on_hover_text("Draw above its neighbour").clicked() {
                self.move_in_parent(id, 1);
                ui.close();
                return;
            }
            if crate::ui::menu::item(ui, "down", "Send backward").on_hover_text("Draw below its neighbour").clicked() {
                self.move_in_parent(id, -1);
                ui.close();
                return;
            }
            if is_group && !is_cam {
                if self.is_deform_group(id) {
                    if crate::ui::menu::item(ui, "group", "Ungroup deform group").clicked() {
                        self.ungroup_meshes(id);
                        ui.close();
                        return;
                    }
                } else if crate::ui::menu::item(ui, "group", "Ungroup")
                    .on_hover_text("The children take the group's place; the group goes")
                    .clicked()
                {
                    self.ungroup(id);
                    ui.close();
                    return;
                }
                if !is_sw
                    && crate::ui::menu::item(ui, "switch", "Make swap set")
                        .on_hover_text("Every child becomes an option; exactly one is shown (mouths, hands...)")
                        .clicked()
                {
                    self.make_swap_set(id);
                    ui.close();
                    return;
                }
                if is_sw && crate::ui::menu::item(ui, "group", "Back to a plain group").clicked() {
                    if let Some(d) = self.doc.as_mut() {
                        d.unmake_switch(id);
                    }
                    bump_rev();
                    self.dirty = true;
                    self.refresh_pose();
                    self.commit();
                    ui.close();
                    return;
                }
            }
            ui.separator();
        }
        let mut done = true;
        if crate::ui::menu::item(ui, "lock", "Lock selected")
            .on_hover_text("Locked items cannot be picked, box-selected or moved on the canvas")
            .clicked()
        {
            self.set_locks(&nodes, &bones, true);
        } else if crate::ui::menu::item(ui, "lock", "Unlock selected").clicked() {
            self.set_locks(&nodes, &bones, false);
        } else if crate::ui::menu::item(ui, "lock", "Lock all other layers")
            .on_hover_text("Lock every layer except the selected ones, handy for working on one part")
            .clicked()
        {
            self.lock_all_others();
        } else if crate::ui::menu::item(ui, "lock", "Unlock all").clicked() {
            self.unlock_all();
        } else {
            done = false;
        }
        if done {
            ui.close();
            return;
        }
        ui.separator();
        if !nodes.is_empty() {
            let blist: Vec<(u32, String)> =
                self.doc.as_ref().map(|d| d.bones.iter().map(|b| (b.id, b.name.clone())).collect()).unwrap_or_default();
            if let (false, Some(b)) = (bones.is_empty(), bones.first().copied()) {
                if crate::ui::menu::item(ui, "bones", "Pin selected layers to selected bone").on_hover_text(attach::ATTACH_TIP).clicked() {
                    self.attach_nodes(&nodes, Some(Attach { bone: b, ..Default::default() }));
                    ui.close();
                    return;
                }
                if crate::ui::menu::item(ui, "bones", "Skin selected layers to this bone chain").on_hover_text(attach::BIND_TIP).clicked() {
                    self.bind_nodes_to_chain(&nodes, b);
                    ui.close();
                    return;
                }
            }
            let mut pick: Option<Option<u32>> = None;
            if !blist.is_empty() {
                crate::ui::menu::sub(ui, "bone", "Pin to bone", |ui| {
                    ui.label(egui::RichText::new("Rigid, no bending").small().color(theme::TEXT_MUTED));
                    if crate::ui::menu::item(ui, "close", "(none)  free").clicked() {
                        pick = Some(None);
                        ui.close();
                    }
                    for (id, n) in &blist {
                        if crate::ui::menu::item(ui, "", &n).on_hover_text(attach::ATTACH_TIP).clicked() {
                            pick = Some(Some(*id));
                            ui.close();
                        }
                    }
                });
            }
            if let Some(p) = pick {
                self.attach_nodes(&nodes, p.map(|bone| Attach { bone, ..Default::default() }));
                ui.close();
                return;
            }
            crate::ui::menu::sub(ui, "", "Opacity", |ui| {
                for v in [100.0f32, 75.0, 50.0, 25.0, 0.0] {
                    if crate::ui::menu::item(ui, "", &format!("{v:.0}%")).clicked() {
                        self.set_opacity(&nodes, v);
                        self.commit();
                        ui.close();
                    }
                }
            });
            if crate::ui::menu::item(ui, "eye", "Hide selected").clicked() {
                self.selection_set_hidden(&nodes, true);
                ui.close();
                return;
            }
            if crate::ui::menu::item(ui, "eye", "Show selected").clicked() {
                self.selection_set_hidden(&nodes, false);
                ui.close();
                return;
            }
            if crate::ui::menu::item(ui, "group", "Group  Ctrl+G").clicked() {
                self.group_selection();
                ui.close();
                return;
            }
            if self.multi_actions_menu(ui, &nodes) {
                ui.close();
                return;
            }
            if crate::ui::menu::item(ui, "duplicate", "Duplicate  Ctrl+D").clicked() {
                self.duplicate_selection();
                ui.close();
                return;
            }
            let mut pick = None;
            crate::ui::menu::sub(ui, "blend", "Blend mode", |ui| {
                for b in Blend::ALL {
                    if crate::ui::menu::item(ui, "", &b.label()).clicked() {
                        pick = Some(b);
                        ui.close();
                    }
                }
            });
            if let Some(b) = pick {
                self.selection_set_blend(b);
                ui.close();
                return;
            }
            ui.separator();
        }
        if crate::ui::menu::item(ui, "delete", "Delete  Del").clicked() {
            self.request_delete();
            ui.close();
        }
    }

    pub(super) fn multi_inspector(&mut self, ui: &mut egui::Ui) {
        let (nodes, bones) = self.sel_items();
        if nodes.len() + bones.len() < 2 {
            return;
        }
        let Some(doc) = &self.doc else { return };
        let layers = nodes.iter().filter(|i| **i < doc.nodes.len() && doc.layer(**i).is_some()).count();
        let groups = nodes.len() - layers.min(nodes.len());
        let summary = [(layers, "layer", "layers"), (groups, "group", "groups"), (bones.len(), "bone", "bones")]
            .iter()
            .filter(|(c, _, _)| *c > 0)
            .map(|(c, a, b)| format!("{c} {}", if *c == 1 { a } else { b }))
            .collect::<Vec<_>>()
            .join(", ");
        let primary = match self.sel {
            Sel::Node(i) => doc.nodes.get(i).map(|n| n.name.clone()),
            Sel::Bone(b) => doc.bones.iter().find(|x| x.id == b).map(|x| x.name.clone()),
            Sel::None => None,
        };
        crate::theme::kit::group(ui, |ui| {
            ui.horizontal(|ui| {
                chrome::inline_glyph(ui, "layers", theme::ACCENT);
                crate::theme::kit::chip(ui, "Selection", theme::ACCENT);
                ui.label(egui::RichText::new(&summary).strong().color(theme::TEXT));
            });
            ui.horizontal(|ui| {
                if !nodes.is_empty() {
                    let all_hidden = nodes.iter().all(|i| !self.own_visible(*i));
                    if theme::eye_toggle(ui, !all_hidden).on_hover_text("Show / hide every selected layer (Animate: step keys)").clicked() {
                        self.selection_set_hidden(&nodes, !all_hidden);
                    }
                }
                let all_locked = nodes.iter().all(|i| self.node_locked(*i)) && bones.iter().all(|b| self.bone_locked(*b));
                if theme::lock_toggle(ui, all_locked).clicked() {
                    self.set_locks(&nodes, &bones, !all_locked);
                }
                if let Some(p) = &primary {
                    if crate::theme::kit::link(ui, format!("Edit '{p}' only")).on_hover_text("Drop the others from the selection").clicked()
                    {
                        let s = self.sel;
                        self.sel_only(s);
                    }
                }
            });
            if !nodes.is_empty() {
                self.opacity_slider(ui, &nodes);
            }
            if layers > 0 {
                let cur = nodes.iter().find_map(|i| self.doc.as_ref().and_then(|d| d.layer(*i)).map(|l| l.blend)).unwrap_or(Blend::Normal);
                let mut b = cur;
                let mut pick = None;
                crate::theme::kit::prop_row(ui, "Blend", "", |ui| {
                    crate::theme::kit::ComboBox::from_id_salt("multi_blend").selected_text(cur.label()).show_ui(ui, |ui| {
                        for x in Blend::ALL {
                            if crate::theme::kit::selectable_value(ui, &mut b, x, x.label()).clicked() {
                                pick = Some(x);
                            }
                        }
                    });
                });
                if let Some(x) = pick {
                    self.selection_set_blend(x);
                }
            }
        });
        if crate::theme::kit::fold(ui, "multi_xf", "Transform (all selected)", false) {
            let targets: Vec<Target> = nodes.iter().map(|i| Target::Node(*i)).chain(bones.iter().map(|b| Target::Bone(*b))).collect();
            egui::Grid::new("multi_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                for &c in &Chan::ALL[..5] {
                    let vals: Vec<f32> = targets.iter().map(|t| self.cur_val(*t, c)).collect();
                    if vals.is_empty() {
                        continue;
                    }
                    let (lo, hi) = vals.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
                    let mixed = hi - lo > 1e-3;
                    let mut v = vals[0];
                    ui.label(egui::RichText::new(chrome::chan_name(c)).small()).on_hover_text(chrome::chan_help(c));
                    let r = ui.add(
                        crate::theme::drag_value(&mut v)
                            .speed(if matches!(c, Chan::Sx | Chan::Sy) { 0.02 } else { 1.0 })
                            .max_decimals(2)
                            .custom_formatter(move |n, _| if mixed { "mixed".to_string() } else { format!("{n:.2}") })
                            .custom_parser(|s| s.trim().parse::<f64>().ok()),
                    );
                    if r.changed() {
                        for t in &targets {
                            self.set_chan_nr(*t, c, v);
                        }
                        bump_rev();
                        self.dirty = true;
                        self.refresh_pose();
                    }
                    if r.drag_stopped() || r.lost_focus() {
                        self.commit();
                    }
                    ui.end_row();
                }
            });
        }
        if !nodes.is_empty()
            && self.doc.as_ref().is_some_and(|d| !d.bones.is_empty())
            && crate::theme::kit::fold(ui, "multi_rig", "Rig", true)
        {
            self.rig_selection_ui(ui, &nodes, &bones);
        }
        if crate::theme::kit::fold(ui, "multi_act", "Actions", true) {
            ui.horizontal_wrapped(|ui| {
                if nodes.len() > 1
                    && crate::theme::btn(ui, "Group").on_hover_text("Put the selected layers into a new group (Ctrl+G)").clicked()
                {
                    self.group_selection();
                }
                if nodes.len() > 1
                    && crate::theme::btn_any(ui, "Group to bend together")
                        .on_hover_text("Group the layers and skin them all to the same bones (a deform group), so they bend as one")
                        .clicked()
                {
                    self.group_meshes();
                }
                if nodes.len() > 1
                    && crate::theme::btn_any(ui, "Merge into one layer")
                        .on_hover_text("Rasterise the selected layers (blend, opacity, masks, deformation) into one new layer")
                        .clicked()
                {
                    self.merge_selection();
                }
                if !nodes.is_empty() && crate::theme::btn(ui, "Duplicate").on_hover_text("Ctrl+D").clicked() {
                    self.duplicate_selection();
                }
                if crate::theme::btn_any(ui, eframe::egui::RichText::new("Delete").color(crate::theme::DANGER))
                    .on_hover_text("Del")
                    .clicked()
                {
                    self.request_delete();
                }
            });
        }
    }

    pub(super) fn confirm_dialog(&mut self, ctx: &egui::Context) {
        if !self.multi.confirm {
            return;
        }
        let (n, b) = self.sel_items();
        let mut act: Option<bool> = None;
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            act = Some(false);
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            act = Some(true);
        }
        window::Window::new("Delete selection?").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(
            ctx,
            |ui| {
                ui.label(crate::pl(format!("Delete {} layer/group item(s) and {} bone(s)?", n.len(), b.len())));
                crate::forge_ui::callout(
                    ui,
                    crate::forge_ui::Tone::Gold,
                    "Their animation keys are removed too. Ctrl+Z brings everything back.",
                );
                ui.horizontal(|ui| {
                    if crate::theme::btn_any(ui, eframe::egui::RichText::new("Delete  (Enter)").color(crate::theme::DANGER)).clicked() {
                        act = Some(true);
                    }
                    if crate::theme::btn(ui, "Cancel  (Esc)").clicked() {
                        act = Some(false);
                    }
                });
            },
        );
        match act {
            Some(true) => {
                self.multi.confirm = false;
                self.delete_selection();
            }
            Some(false) => self.multi.confirm = false,
            None => {}
        }
    }
}
