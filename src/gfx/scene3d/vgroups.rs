use super::modifiers::{ModKind, Modifier};
use super::*;

pub(super) fn assign(m: &mut emesh::EMesh, group: usize, verts: &HashSet<u32>, weight: Option<f32>) {
    let Some(g) = m.groups.get_mut(group) else { return };
    let mut list: Vec<u32> = verts.iter().copied().collect();
    list.sort_unstable();
    for v in list {
        g.set(v, weight.unwrap_or(0.0));
    }
}

pub(super) fn free_name(m: &emesh::EMesh) -> String {
    (1..)
        .map(|n| if n == 1 { "Group".to_string() } else { format!("Group.{:03}", n - 1) })
        .find(|n| m.group(n).is_none())
        .unwrap_or_default()
}

pub(super) fn rename(o: &mut Object, at: usize, to: &str) {
    let to = to.trim();
    if to.is_empty() || o.mesh.group(to).is_some() {
        return;
    }
    let Some(old) = o.mesh.groups.get(at).map(|g| g.name.clone()) else { return };
    o.mesh_mut().groups[at].name = to.to_string();
    for md in &mut o.mods {
        if md.group == old {
            md.group = to.to_string();
        }
    }
}

impl BuildTab {
    pub(super) fn vertex_group_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let Some(id) = self.sel.active().filter(|i| scene.obj(*i).is_some_and(|o| o.is_mesh() && o.lattice.is_none())) else { return };
        ui.separator();
        crate::theme::kit::Fold::new("Vertex groups").show(ui, |ui| {
            let Some(o) = scene.obj(id) else { return };
            let list: Vec<(String, usize)> = o.mesh.groups.iter().map(|g| (g.name.clone(), g.w.len())).collect();
            self.mk.group_at = self.mk.group_at.min(list.len().saturating_sub(1));
            let editing = self.sel.mode != Mode::Object;
            let picked = o.mesh.clone();
            let chosen = self.sel.sel_verts(&picked);
            let mut done: Option<&str> = None;
            if list.is_empty() {
                ui.small("A named set of vertices. Modifiers can be limited to one.");
            }
            let mut remove = None;
            for (i, (name, count)) in list.iter().enumerate() {
                ui.horizontal(|ui| {
                    if crate::theme::kit::selectable_label(ui, i == self.mk.group_at, format!("{name}  ({count})")).clicked() {
                        self.mk.group_at = i;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if crate::theme::icon_btn(ui, "delete", "Remove this group").clicked() {
                            remove = Some(i);
                        }
                    });
                });
            }
            if crate::theme::btn(ui, "+ New group").on_hover_text("Selected vertices join it at full weight").clicked() {
                if let Some(o) = scene.obj_mut(id) {
                    let name = free_name(&o.mesh);
                    let m = o.mesh_mut();
                    m.groups.push(emesh::VGroup { name, w: vec![] });
                    let at = m.groups.len() - 1;
                    if editing {
                        assign(m, at, &chosen, Some(1.0));
                    }
                    self.mk.group_at = at;
                    done = Some("new vertex group");
                }
            }
            if let Some((name, _)) = list.get(self.mk.group_at) {
                if let Some(new) = panels::buffered_text_pub(ui, egui::Id::unique(("vg_name", id, self.mk.group_at)), name) {
                    if let Some(o) = scene.obj_mut(id) {
                        rename(o, self.mk.group_at, &new);
                        done = Some("rename vertex group");
                    }
                }
                if editing {
                    let mut weight = self.mk.group_weight.unwrap_or(1.0);
                    ui.horizontal(|ui| {
                        ui.label("Weight");
                        ui.add(crate::theme::slider(&mut weight, 0.0..=1.0));
                    });
                    self.mk.group_weight = Some(weight);
                    ui.horizontal_wrapped(|ui| {
                        let some = !chosen.is_empty();
                        for (label, value, what) in
                            [("Assign", Some(weight), "assign to vertex group"), ("Remove", None, "remove from vertex group")]
                        {
                            if ui
                                .add_enabled(some, crate::theme::kit::Button::new(label))
                                .on_disabled_hover_text("Select vertices first")
                                .clicked()
                            {
                                if let Some(o) = scene.obj_mut(id) {
                                    assign(o.mesh_mut(), self.mk.group_at, &chosen, value);
                                    done = Some(what);
                                }
                            }
                        }
                        for (label, on) in [("Select", true), ("Deselect", false)] {
                            if crate::theme::btn_any(ui, label).clicked() {
                                let members: HashSet<u32> =
                                    picked.groups.get(self.mk.group_at).map(|g| g.w.iter().map(|x| x.0).collect()).unwrap_or_default();
                                let mut now = self.sel.sel_verts(&picked);
                                if on {
                                    now.extend(members);
                                } else {
                                    now.retain(|v| !members.contains(v));
                                }
                                self.sel.clear_sub();
                                self.sel.mode = Mode::Vertex;
                                self.sel.verts = now;
                                self.sel.touch();
                            }
                        }
                    });
                } else {
                    ui.small("Press Tab and select vertices to add or remove them.");
                }
            }
            if let Some(i) = remove {
                if let Some(o) = scene.obj_mut(id) {
                    let gone = o.mesh.groups[i].name.clone();
                    o.mesh_mut().groups.remove(i);
                    for md in &mut o.mods {
                        if md.group == gone {
                            md.group.clear();
                        }
                    }
                    done = Some("remove vertex group");
                }
            }
            if let Some(what) = done {
                scene.touch();
                self.commit(scene, what);
            }
        });
    }

    pub(super) fn add_lattice(&mut self, scene: &mut BuildScene) {
        let target = self
            .sel
            .active()
            .and_then(|i| scene.obj(i))
            .filter(|o| o.is_mesh() && o.lattice.is_none() && o.mesh.has_geometry())
            .map(|o| o.id);
        let (centre, size) = match target.and_then(|t| scene.obj(t).map(|o| (t, o))) {
            Some((t, o)) => {
                let (a, b) = ops::world_box(o, scene.world_of(t));
                ((a + b) * 0.5, ((b - a) * 1.04).max(Vec3::splat(0.1)))
            }
            None => (self.mk.cursor, Vec3::splat(2.0)),
        };
        if self.sel.mode != Mode::Object {
            self.set_mode(scene, Mode::Object);
        }
        let name = scene.unique_name("Lattice", None);
        let id = scene.add_mesh_object(&name, modmore::lattice_rest([3, 3, 3]));
        if let Some(o) = scene.obj_mut(id) {
            o.lattice = Some([3, 3, 3]);
            o.pos = centre.to_array();
            o.scl = size.to_array();
        }
        if let Some(o) = target.and_then(|t| scene.obj_mut(t)) {
            let mut md = Modifier::new(ModKind::Lattice { strength: 1.0 });
            md.target = Some(id);
            o.mods.push(md);
        }
        scene.link_modifiers();
        scene.touch();
        self.sel.set_objs(vec![id], scene);
        self.commit(scene, "add lattice");
        if target.is_some() {
            self.set_tool(Tool::Select);
            self.set_mode(scene, Mode::Vertex);
            crate::modules::notify_brief("Move the cage's points to bend the mesh. Tab leaves the cage");
        }
    }

    pub(super) fn lattice_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let Some((id, size)) = self.sel.active().and_then(|i| scene.obj(i)).and_then(|o| o.lattice.map(|s| (o.id, s))) else { return };
        crate::theme::section(ui, "Lattice");
        let mut next = size;
        let mut changed = false;
        ui.horizontal(|ui| {
            for (k, label) in ["U", "V", "W"].iter().enumerate() {
                ui.label(*label);
                changed |= ui.add(crate::theme::drag_value(&mut next[k]).range(2..=16).speed(0.05)).changed();
            }
        });
        ui.small("Changing the number of points puts the cage back to its flat shape.");
        let reset = crate::theme::btn(ui, "Reset the shape").clicked();
        if (changed && next != size) || reset {
            if let Some(o) = scene.obj_mut(id) {
                o.lattice = Some(next);
                *o.mesh_mut() = modmore::lattice_rest(next);
                o.morphs.clear();
            }
            self.sel.clear_sub();
            self.sel.touch();
            scene.touch();
            self.commit(scene, "lattice shape");
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/vgroups/tests.rs"]
mod tests;
