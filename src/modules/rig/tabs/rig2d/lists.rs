use super::*;
use super::{chrome, drive_ui::POSING};
use crate::ui::dialog::{Answer, Dialog};
use crate::ui::tree_list::{self, Part, Row};
use crate::{gfx::rig2d::rig::scene::Attach, theme};

/// The question before deleting `layers` (groups count as one) and `bones`. Pure.
fn delete_title(layers: usize, bones: usize) -> String {
    crate::pl(match (layers, bones) {
        (n, 0) => format!("Delete {n} layer(s)?"),
        (0, b) => format!("Delete {b} bone(s)?"),
        (n, b) => format!("Delete {n} layer(s) and {b} bone(s)?"),
    })
}

#[derive(Clone, Copy)]
pub struct LayerDrag(pub Id);

/// The icon of a group's or layer's kind.
pub(super) fn node_glyph(doc: &Doc, id: Id) -> &'static str {
    if doc.ext.scene.cameras.contains_key(&id) {
        "camera"
    } else if doc.is_switch(id) {
        "switch"
    } else if matches!(doc.nodes[id].kind, Kind::Group { .. }) {
        "folder"
    } else if doc.fx.is_effect(id) {
        "fxlayer"
    } else if doc.ext.liquids.contains_key(&id) {
        "liquid"
    } else if doc.ext.texts.contains_key(&id) {
        "text"
    } else {
        "box"
    }
}

/// A list filling the panel over the row of buttons at its foot.
fn list_over_footer(ui: &mut egui::Ui, list: impl FnOnce(&mut egui::Ui, f32)) {
    let room = (ui.available_height() - theme::size::FOOTER).max(theme::size::ROW_TALL);
    ui.allocate_ui(vec2(ui.available_width(), room), |ui| {
        ui.set_min_height(room);
        list(ui, room);
    });
}

impl Rig2d {
    pub(super) fn layers_panel(&mut self, ui: &mut egui::Ui) {
        if ui.ui_contains_pointer() {
            self.multi.scene_hover = true;
        }
        self.prune_layer_thumbs();
        list_over_footer(ui, |ui, room| {
            if self.doc.is_none() {
                theme::empty_note(ui, "layers", "Nothing open", "The picture's layers show here.");
                return;
            }
            theme::scroll_list(ui, "layers_scroll", room, |ui| {
                if let Some(d) = &self.doc {
                    let roots = d.roots.clone();
                    self.layer_tree(ui, roots);
                }
            });
        });
        self.apply_layer_drop();
        self.layer_footer(ui);
    }
    pub(super) fn bones_panel(&mut self, ui: &mut egui::Ui) {
        if ui.ui_contains_pointer() {
            self.multi.scene_hover = true;
        }
        list_over_footer(ui, |ui, room| {
            theme::scroll_list(ui, "bones_scroll", room, |ui| {
                self.bones_list(ui);
            });
        });
        theme::footer(ui, |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let tip = "Delete bones (Del): delete the selected bones and their children (selected layers are kept).";
                if theme::icon_btn(ui, "delete", tip).clicked() {
                    let b = self.sel_items().1;
                    if !b.is_empty() {
                        self.set_items(vec![], b, None);
                        self.request_delete();
                    }
                }
            });
        });
    }
    pub(super) fn layer_tree(&mut self, ui: &mut egui::Ui, ids: Vec<Id>) {
        let sn = self.sel_items().0;
        self.layer_tree_ui(ui, ids, &sn);
    }
    pub(super) fn layer_tree_ui(&mut self, ui: &mut egui::Ui, ids: Vec<Id>, sn: &[Id]) {
        // The fold arrow's column only stands while there is a folder, so a flat list has no empty column.
        let folders =
            self.doc.as_ref().is_some_and(|d| ids.iter().any(|&i| d.nodes.get(i).is_some_and(|n| matches!(n.kind, Kind::Group { .. }))));
        self.layer_rows(ui, ids, sn, 0, folders);
    }
    fn layer_rows(&mut self, ui: &mut egui::Ui, ids: Vec<Id>, sn: &[Id], depth: usize, folders: bool) {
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
            let mut line = Row::new(egui::Id::unique(("rig2d_layer_row", id)), &label)
                .depth(depth)
                .height(theme::size::ROW_TALL)
                .selected(selected)
                .marked(mark.is_some())
                .ink(ink)
                .eye_right()
                .lock(locked)
                .renaming(renaming);
            if folders {
                line = line.fold(is_group.then_some(open), if open { "Fold" } else { "Unfold" });
            }
            let hr = line.show(ui, |ui, part| match part {
                Part::Eye => {
                    if in_switch || !selected || sn.len() <= 1 {
                        self.tree_eye(ui, id);
                    } else if theme::eye_toggle(ui, !hidden, "Show / hide").clicked() {
                        self.selection_set_hidden(sn, !hidden);
                    }
                }
                Part::Picture => {
                    let picture = if is_fx { None } else { self.layer_thumb(id) };
                    let drawn = picture.is_some();
                    let (rect, resp) = tree_list::picture(ui, picture);
                    let kind = self.doc.as_ref().map_or("box", |d| node_glyph(d, id));
                    if !drawn {
                        theme::glyph(ui.painter(), kind, rect.center(), tint);
                    } else if is_liq || is_text {
                        theme::corner_badge(ui.painter(), rect, kind, tint);
                    }
                    if is_sw {
                        resp.on_hover_text("Swap set: exactly one option is shown");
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
                        Self::bone_note(ui, b);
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
                self.layer_rows(ui, kids, sn, depth + 1, folders);
            }
        }
    }
    /// The layer buttons at the foot of the panel, as in Paint: making things at the left, Delete at the right.
    pub(super) fn layer_footer(&mut self, ui: &mut egui::Ui) {
        let has = self.doc.is_some();
        let (nodes, bones) = self.sel_items();
        let picked = !(nodes.is_empty() && bones.is_empty());
        let why = if has { "Pick a layer first" } else { chrome::NO_FILE };
        let button =
            |ui: &mut egui::Ui, on: bool, icon: &str, tip: &str| theme::icon_btn_if(ui, on, icon, if on { tip } else { why }).clicked();
        theme::footer(ui, |ui| {
            if button(
                ui,
                true,
                "import",
                "Import images (Ctrl+Shift+I): add PNG, JPG or WebP pictures as new layers above the selected one. You can also drop image files on the window.",
            ) {
                self.import_images_dialog(ui.ctx());
            }
            if button(ui, has, "fxlayer", "Add an effect layer: it applies Screen FX (god rays, rain, bloom...) to everything below it.") {
                fx_layers::add_effect_layer(self);
            }
            let group_tip = format!(
                "{}: put the selected layers into a new group. With nothing selected, adds an empty group.",
                RIG.tip("Group", "group")
            );
            let group = match (has, self.dr.neutral.is_some()) {
                (false, _) => chrome::NO_FILE,
                (_, true) => POSING,
                _ => &group_tip,
            };
            if theme::icon_btn_if(ui, has && self.dr.neutral.is_none(), "group", group).clicked() {
                self.group_selection();
            }
            if button(
                ui,
                has,
                "switch",
                "Swap set: several options of which only one shows (mouths, hands, eyes). Hold Shift to make every neighbouring layer an option too. With nothing selected: an empty swap set.",
            ) {
                let sibs = ui.input(|i| i.modifiers.shift) || self.dr.wrap_sibs;
                self.new_switch(sibs);
            }
            if button(
                ui,
                has && picked,
                "duplicate",
                &format!("{}: copy the selected layers or groups.", RIG.tip("Duplicate", "duplicate")),
            ) {
                self.duplicate_selection();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if button(
                    ui,
                    has && picked,
                    "delete",
                    "Delete (Del): delete the selected layers and groups. In Animate mode you are asked first.",
                ) {
                    self.request_delete();
                }
            });
        });
    }
    pub(super) fn apply_layer_drop(&mut self) {
        let Some((id, onto, how)) = self.multi.drop.take() else { return };
        let Some(doc) = self.doc.as_ref() else { return };
        if id >= doc.nodes.len() || onto >= doc.nodes.len() {
            return;
        }
        if doc.fx.is_effect(id) && doc.ext.filter_layer == Some(id) {
            return;
        }
        let beside = doc.nodes[onto].parent;
        match how {
            0 => self.place_node(id, Some(onto), Spot::Top),
            1.. => self.place_node(id, beside, Spot::Above(onto)),
            _ => self.place_node(id, beside, Spot::Below(onto)),
        }
    }
    pub(super) fn place_node(&mut self, id: Id, parent: Option<Id>, spot: Spot) {
        let Some(doc) = self.doc.as_mut() else { return };
        if doc.place(id, parent, spot) {
            self.changed();
        } else {
            self.status = "Cannot move a group into itself".into();
        }
    }
    fn step_node(&mut self, id: Id, by: i32) {
        if let Some(d) = self.doc.as_mut() {
            d.step(id, by);
        }
        self.changed();
    }
    pub(super) fn group_targets(&self, id: Id) -> Vec<(Id, String)> {
        let Some(d) = &self.doc else { return vec![] };
        d.nodes
            .iter()
            .enumerate()
            .filter(|(i, n)| {
                matches!(n.kind, Kind::Group { .. })
                    && d.is_live(*i)
                    && !bend::in_subtree(d, *i, id)
                    && !d.ext.scene.cameras.contains_key(i)
            })
            .map(|(i, n)| (i, n.name.clone()))
            .collect()
    }

    pub(super) fn row_menu(&mut self, ui: &mut egui::Ui) {
        let posing = self.dr.neutral.is_some();
        let (nodes, bones) = self.sel_items();
        let n = nodes.len() + bones.len();
        ui.label(egui::RichText::new(format!("{n} selected")).small().color(theme::TEXT_MUTED));
        if let ([id], true) = (&nodes[..], bones.is_empty()) {
            let id = *id;
            if crate::ui::menu::item(ui, "rename", "Rename").clicked() {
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
                self.place_node(id, t, Spot::Top);
                ui.close();
                return;
            }
            if crate::ui::menu::item(ui, "to_front", "Bring forward").on_hover_text("Draw above its neighbour").clicked() {
                self.step_node(id, 1);
                ui.close();
                return;
            }
            if crate::ui::menu::item(ui, "to_back", "Send backward").on_hover_text("Draw below its neighbour").clicked() {
                self.step_node(id, -1);
                ui.close();
                return;
            }
            if is_group && !is_cam {
                if self.is_deform_group(id) {
                    if crate::ui::menu::item_if(ui, !posing, "ungroup", "Ungroup deform group").on_disabled_hover_text(POSING).clicked() {
                        self.ungroup_meshes(id);
                        ui.close();
                        return;
                    }
                } else if crate::ui::menu::item_if(ui, !posing, "ungroup", "Ungroup")
                    .on_disabled_hover_text(POSING)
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
        let locked = nodes.iter().all(|i| self.node_locked(*i)) && bones.iter().all(|b| self.bone_locked(*b));
        if crate::ui::menu::item(ui, "lock", if locked { "Unlock" } else { "Lock" })
            .on_hover_text("Locked items cannot be picked, box-selected or moved on the canvas")
            .clicked()
        {
            self.set_locks(&nodes, &bones, !locked);
        } else if crate::ui::menu::item(ui, "lock", "Lock all other layers")
            .on_hover_text("Lock every layer except the selected ones, handy for working on one part")
            .clicked()
        {
            self.lock_all_others();
        } else if crate::ui::menu::item(ui, "unlock", "Unlock all").clicked() {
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
                if crate::ui::menu::item(ui, "bone", "Pin selected layers to selected bone").on_hover_text(attach::ATTACH_TIP).clicked() {
                    self.attach_nodes(&nodes, Some(Attach { bone: b, ..Default::default() }));
                    ui.close();
                    return;
                }
                if crate::ui::menu::item(ui, "bone", "Skin selected layers to this bone chain").on_hover_text(attach::BIND_TIP).clicked() {
                    self.bind_nodes_to_chain(&nodes, b);
                    ui.close();
                    return;
                }
            }
            let mut pick: Option<Option<u32>> = None;
            if !blist.is_empty() {
                crate::ui::menu::sub(ui, "bone", "Pin to bone", |ui| {
                    ui.label(egui::RichText::new("Rigid, no bending").small().color(theme::TEXT_MUTED));
                    if crate::ui::menu::item(ui, "none", "(none)  free").clicked() {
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
            crate::ui::menu::sub(ui, "opacity", "Opacity", |ui| {
                for v in [100.0f32, 75.0, 50.0, 25.0, 0.0] {
                    if crate::ui::menu::item(ui, "", &format!("{v:.0}%")).clicked() {
                        self.set_opacity(&nodes, v);
                        self.commit();
                        ui.close();
                    }
                }
            });
            let hidden = nodes.iter().all(|i| !self.own_visible(*i));
            if crate::ui::menu::item(ui, "eye", if hidden { "Show" } else { "Hide" }).clicked() {
                self.selection_set_hidden(&nodes, !hidden);
                ui.close();
                return;
            }
            if crate::ui::menu::item_if(ui, !posing, "group", "Group  Ctrl+G").on_disabled_hover_text(POSING).clicked() {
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
                theme::icon_mark(ui, "layers", theme::TEXT_SECONDARY);
                crate::theme::kit::chip(ui, "Selection", theme::TEXT_SECONDARY);
                ui.label(egui::RichText::new(&summary).strong().color(theme::TEXT));
            });
            ui.horizontal(|ui| {
                if !nodes.is_empty() {
                    let all_hidden = nodes.iter().all(|i| !self.own_visible(*i));
                    if theme::eye_toggle(ui, !all_hidden, "Show / hide every selected layer (Animate: step keys)").clicked() {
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
                let posing = self.dr.neutral.is_some();
                if nodes.len() > 1
                    && crate::theme::btn_if(ui, !posing, "Group")
                        .on_hover_text("Put the selected layers into a new group (Ctrl+G)")
                        .on_disabled_hover_text(POSING)
                        .clicked()
                {
                    self.group_selection();
                }
                if nodes.len() > 1
                    && crate::theme::btn_if(ui, !posing, "Group to bend together")
                        .on_hover_text("Group the layers and skin them all to the same bones (a deform group), so they bend as one")
                        .on_disabled_hover_text(POSING)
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
        let title = delete_title(n.len(), b.len());
        // Undo brings them back, so Enter may answer.
        let answer = Dialog::new(title).main("Delete").show(ctx, |ui, _| {
            crate::theme::note(ui, crate::theme::Tone::Gold, "Their animation keys are removed too. Ctrl+Z brings everything back.");
        });
        match answer {
            Answer::Main => {
                self.multi.confirm = false;
                self.delete_selection();
            }
            Answer::Waiting => {}
            _ => self.multi.confirm = false,
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/rig/tabs/rig2d/lists/tests.rs"]
mod tests;
