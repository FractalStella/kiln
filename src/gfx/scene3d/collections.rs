use super::*;
use serde::{Deserialize, Serialize};
use std::hash::{Hash, Hasher};

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Collection {
    pub id: u32,
    pub name: String,
    #[serde(default = "yes")]
    pub visible: bool,
    #[serde(default)]
    pub locked: bool,
}

pub const EMPTY_SHAPES: [&str; 5] = ["Diamond", "Single arrow", "Cube", "Sphere", "Circle"];

impl BuildScene {
    pub fn members(&self, collection: u32) -> Vec<ObjId> {
        self.objects.iter().filter(|o| o.collection == Some(collection) && o.instanced_from.is_none()).map(|o| o.id).collect()
    }

    pub fn new_collection(&mut self, name: &str) -> u32 {
        let id = self.collections.iter().map(|c| c.id).max().unwrap_or(0) + 1;
        let base = if name.trim().is_empty() { "Collection" } else { name.trim() };
        let name = std::iter::once(base.to_string())
            .chain((2..).map(|i| format!("{base} {i}")))
            .find(|n| !self.collections.iter().any(|c| &c.name == n))
            .unwrap_or_default();
        self.collections.push(Collection { id, name, visible: true, locked: false });
        id
    }

    pub fn move_to_collection(&mut self, ids: &[ObjId], to: Option<u32>) -> usize {
        let state = to.and_then(|c| self.collections.iter().find(|x| x.id == c)).map(|c| (c.visible, c.locked));
        let mut moved = 0;
        for &id in ids {
            if let Some(o) = self.obj_mut(id) {
                if o.collection == to || o.instanced_from.is_some() {
                    continue;
                }
                o.collection = to;
                if let Some((visible, locked)) = state {
                    o.visible = visible;
                    o.locked = locked;
                }
                moved += 1;
            }
        }
        moved
    }

    pub fn set_collection_state(&mut self, collection: u32, visible: bool, locked: bool) {
        if let Some(c) = self.collections.iter_mut().find(|c| c.id == collection) {
            c.visible = visible;
            c.locked = locked;
        }
        for o in self.objects.iter_mut().filter(|o| o.collection == Some(collection)) {
            o.visible = visible;
            o.locked = locked;
        }
    }

    pub fn delete_collection(&mut self, collection: u32) {
        self.collections.retain(|c| c.id != collection);
        for o in self.objects.iter_mut() {
            if o.collection == Some(collection) {
                o.collection = None;
            }
            if o.instance == Some(collection) {
                o.instance = None;
            }
        }
    }

    fn instance_signature(&self, collection: u32) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for id in self.members(collection) {
            let Some(o) = self.obj(id) else { continue };
            (id, o.rev, Arc::as_ptr(&o.mesh) as usize, o.parent, modifiers::sig(o, false, false)).hash(&mut h);
            for v in o.pos.iter().chain(&o.rot).chain(&o.scl) {
                v.to_bits().hash(&mut h);
            }
            for f in o.mesh.faces.iter().take(8) {
                f.m.hash(&mut h);
            }
        }
        h.finish() | 1
    }

    pub fn sync_instances(&mut self) -> bool {
        let hosts: Vec<(ObjId, Option<u32>, u64)> = self
            .objects
            .iter()
            .filter(|o| o.instance.is_some() || o.instance_state != 0)
            .map(|o| (o.id, o.instance, o.instance_state))
            .collect();
        let orphans: HashSet<ObjId> =
            self.objects.iter().filter(|o| o.instanced_from.is_some_and(|h| !hosts.iter().any(|x| x.0 == h))).map(|o| o.id).collect();
        let mut changed = !orphans.is_empty();
        if changed {
            self.delete_objects(&orphans);
        }
        for (host, want, had) in hosts {
            let now = want.map_or(0, |c| self.instance_signature(c));
            if now == had {
                continue;
            }
            let old: HashSet<ObjId> = self.objects.iter().filter(|o| o.instanced_from == Some(host)).map(|o| o.id).collect();
            self.delete_objects(&old);
            if let Some(collection) = want {
                let members: Vec<Object> = self
                    .members(collection)
                    .into_iter()
                    .filter(|m| *m != host)
                    .filter_map(|m| self.obj(m).cloned())
                    .filter(|o| o.instance.is_none())
                    .collect();
                let worlds: HashMap<ObjId, Mat4> = members.iter().map(|o| (o.id, self.world_of(o.id))).collect();
                let mut renamed: HashMap<ObjId, ObjId> = HashMap::new();
                for o in &members {
                    renamed.insert(o.id, self.alloc_obj_id());
                }
                let host_world = self.world_of(host);
                for source in &members {
                    let mut c = source.clone();
                    c.id = renamed[&source.id];
                    c.name = self.unique_name(&format!("{}_inst", source.name), None);
                    c.rev = next_gen();
                    c.collection = None;
                    c.instanced_from = Some(host);
                    c.locked = true;
                    c.visible = true;
                    let inside = source.parent.and_then(|p| renamed.get(&p).copied());
                    match inside {
                        Some(parent) => c.parent = Some(parent),
                        None => {
                            c.parent = Some(host);
                            c.set_local(worlds[&source.id]);
                        }
                    }
                    let _ = host_world;
                    self.objects.push(c);
                    self.reindex();
                }
            }
            if let Some(o) = self.obj_mut(host) {
                o.instance_state = now;
            }
            changed = true;
        }
        changed
    }

    pub fn only_collection(&self, collection: u32) -> BuildScene {
        let mut out = self.clone();
        let mut keep: HashSet<ObjId> = out.objects.iter().filter(|o| o.collection == Some(collection)).map(|o| o.id).collect();
        loop {
            let more: Vec<ObjId> = out
                .objects
                .iter()
                .filter(|o| !keep.contains(&o.id) && o.parent.is_some_and(|p| keep.contains(&p)) && o.kind == ObjKind::Bone)
                .map(|o| o.id)
                .collect();
            if more.is_empty() {
                break;
            }
            keep.extend(more);
        }
        let skeleton: Vec<ObjId> =
            out.objects.iter().filter(|o| keep.contains(&o.id)).filter_map(|o| o.skin.as_ref()).flat_map(|s| s.joints.clone()).collect();
        keep.extend(skeleton);
        let drop: HashSet<ObjId> = out.objects.iter().filter(|o| !keep.contains(&o.id)).map(|o| o.id).collect();
        out.delete_objects(&drop);
        for o in out.objects.iter_mut() {
            o.visible = true;
        }
        out
    }
}

pub struct Mover {
    pub at: egui::Pos2,
    pub name: String,
    pub fresh: bool,
}

impl BuildTab {
    pub(super) fn ask_collection(&mut self, scene: &BuildScene) {
        if self.sel.objs.is_empty() {
            crate::modules::notify_brief("Select the objects to move first");
            return;
        }
        self.mover = Some(Mover { at: self.beside_selection(scene), name: String::new(), fresh: true });
    }

    /// The top right of the picked objects in the view, so a menu there does not cover them. The view's own corner when
    /// they are behind the camera.
    fn beside_selection(&self, scene: &BuildScene) -> egui::Pos2 {
        let size = Vec2::new(self.vp_rect.width(), self.vp_rect.height());
        let corners = self.sel.objs.iter().filter_map(|id| scene.obj(*id)).flat_map(|o| {
            let world = scene.world_of(o.id);
            let (low, high) = if o.mesh.verts.is_empty() { (Vec3::ZERO, Vec3::ZERO) } else { (o.mesh.bounds().min, o.mesh.bounds().max) };
            let pick = move |bit: usize, axis: usize| if bit & (1 << axis) == 0 { low[axis] } else { high[axis] };
            (0..8usize).map(move |i| world.transform_point3(Vec3::new(pick(i, 0), pick(i, 1), pick(i, 2))))
        });
        let mut around = egui::Rect::NOTHING;
        for corner in corners {
            let (at, _, seen) = self.cam.project(corner, size);
            if seen {
                around.extend_with(self.vp_rect.min + egui::vec2(at.x, at.y));
            }
        }
        if !around.is_finite() {
            return self.vp_rect.left_top();
        }
        egui::pos2((around.right() + crate::theme::SPACE_L).min(self.vp_rect.right()), around.top().max(self.vp_rect.top()))
    }

    fn move_selected(&mut self, scene: &mut BuildScene, to: Option<u32>) {
        let ids = self.sel.objs.clone();
        let moved = scene.move_to_collection(&ids, to);
        let name = to.and_then(|c| scene.collections.iter().find(|x| x.id == c)).map_or("no collection".to_string(), |c| c.name.clone());
        scene.touch();
        self.commit(scene, "move to collection");
        crate::modules::notify_brief(format!("{moved} object(s) moved to {name}"));
    }

    pub(super) fn collection_popup(&mut self, scene: &mut BuildScene, ctx: &egui::Context) {
        let Some(mut mover) = self.mover.take() else { return };
        let mut picked: Option<Option<u32>> = None;
        let mut make = false;
        let fresh = std::mem::take(&mut mover.fresh);
        let shown = crate::ui::menu::at_point(ctx, egui::Id::unique("move_to_collection"), mover.at, "Move to collection", |ui| {
            if crate::ui::menu::item(ui, "none", "No collection").clicked() {
                picked = Some(None);
            }
            for c in &scene.collections {
                if crate::ui::menu::item(ui, "folder", &c.name).clicked() {
                    picked = Some(Some(c.id));
                }
            }
            ui.separator();
            ui.horizontal(|ui| {
                let field =
                    ui.add(crate::theme::kit::TextEdit::singleline(&mut mover.name).hint_text("New collection").desired_width(130.0));
                if fresh {
                    field.request_focus();
                }
                if crate::theme::btn(ui, "Create").clicked() || field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    make = true;
                }
            });
        });
        if make {
            let id = scene.new_collection(&mover.name);
            picked = Some(Some(id));
        }
        if let Some(to) = picked {
            self.move_selected(scene, to);
            return;
        }
        let away = !fresh
            && ctx.input(|i| {
                i.key_pressed(egui::Key::Escape)
                    || i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !shown.expand(6.0).contains(p))
            });
        if !away {
            self.mover = Some(mover);
        }
    }

    pub(super) fn add_instance(&mut self, scene: &mut BuildScene, collection: u32) {
        let Some(c) = scene.collections.iter().find(|c| c.id == collection).cloned() else { return };
        if scene.members(collection).is_empty() {
            crate::modules::notify_brief("That collection is empty");
            return;
        }
        if self.sel.mode != Mode::Object {
            self.set_mode(scene, Mode::Object);
        }
        let id = scene.add_object(&format!("{} instance", c.name), ObjKind::Empty);
        if let Some(o) = scene.obj_mut(id) {
            o.instance = Some(collection);
            o.pos = self.mk.cursor.to_array();
        }
        scene.sync_instances();
        scene.touch();
        self.set_tool(Tool::Select);
        self.sel.set_objs(vec![id], scene);
        self.commit(scene, "add collection instance");
    }

    pub(super) fn collections_list(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        if self.kind != Kind::Model {
            return;
        }
        if scene.collections.is_empty() {
            return;
        }
        let list = scene.collections.clone();
        let mut change = None;
        let mut remove = None;
        let mut choose = None;
        let mut instance = None;
        let mut export = None;
        let mut rename = None;
        crate::theme::kit::Fold::new(format!("Collections ({})", list.len())).default_open(true).show(ui, |ui| {
            for c in &list {
                let members = scene.members(c.id);
                use crate::ui::tree_list::{Part, Row};
                let label = format!("{} ({})", c.name, members.len());
                let line = Row::new(egui::Id::unique(("collection_row", c.id)), &label).eye_right().lock(c.locked);
                let hr = line.show(ui, |ui, part| match part {
                    Part::Eye => {
                        if crate::theme::eye_toggle(ui, c.visible, "Show or hide everything in it").clicked() {
                            change = Some((c.id, !c.visible, c.locked));
                        }
                    }
                    Part::Picture => {
                        let (r, _) = ui.allocate_exact_size(eframe::egui::vec2(16.0, 16.0), eframe::egui::Sense::hover());
                        crate::theme::glyph(ui.painter(), "folder", r.center(), crate::theme::TEXT_MUTED);
                    }
                    Part::Marks => {
                        crate::ui::menu::more(ui, "Rename, instance, export, remove", |ui| {
                            ui.set_min_width(200.0);
                            if let Some(new) = panels::buffered_text_pub(ui, egui::Id::unique(("collection_name", c.id)), &c.name) {
                                rename = Some((c.id, new));
                            }
                            if crate::ui::menu::item(ui, "plus", "Add an instance")
                                .on_hover_text("A copy of the whole collection that follows every change")
                                .clicked()
                            {
                                instance = Some(c.id);
                                ui.close();
                            }
                            if crate::ui::menu::item(ui, "export", "Export as .glb…").clicked() {
                                export = Some((c.id, c.name.clone()));
                                ui.close();
                            }
                            if crate::ui::menu::item(ui, "delete", "Remove the collection")
                                .on_hover_text("The objects stay in the scene")
                                .clicked()
                            {
                                remove = Some(c.id);
                                ui.close();
                            }
                        });
                    }
                    Part::Name => {}
                });
                if hr.lock_clicked {
                    change = Some((c.id, c.visible, !c.locked));
                }
                if hr.row.on_hover_text("Click to select what is in it").clicked() {
                    choose = Some(members.clone());
                }
            }
        });
        if let Some((id, visible, locked)) = change {
            scene.set_collection_state(id, visible, locked);
            scene.touch();
            self.commit(scene, "collection visibility");
        }
        if let Some(ids) = choose {
            self.sel.set_objs(ids, scene);
        }
        if let Some((id, name)) = rename {
            if !name.trim().is_empty() && !scene.collections.iter().any(|c| c.name == name.trim()) {
                if let Some(c) = scene.collections.iter_mut().find(|c| c.id == id) {
                    c.name = name.trim().to_string();
                }
                scene.touch();
                self.commit(scene, "rename collection");
            }
        }
        if let Some(id) = remove {
            scene.delete_collection(id);
            scene.sync_instances();
            scene.touch();
            self.commit(scene, "remove collection");
        }
        if let Some(id) = instance {
            self.add_instance(scene, id);
        }
        if let Some((id, name)) = export {
            let only = scene.only_collection(id);
            match glb::export_glb(&only, cx.shared) {
                Ok(bytes) => {
                    let file = format!("{name}.glb");
                    crate::ui::files::save_bytes(
                        move || crate::ui::files::Dialog::new().add_filter("glTF", &["glb"]).set_file_name(&file),
                        bytes,
                    );
                }
                Err(e) => crate::modules::notify_brief(format!("Export failed: {e}")),
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/collections/tests.rs"]
mod tests;
