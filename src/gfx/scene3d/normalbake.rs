use super::*;
use crate::ui::window;
use anyhow::Context as _;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};

const SIZES: [u32; 4] = [512, 1024, 2048, 4096];

struct Job {
    from: mpsc::Receiver<crate::platform::blender::Event>,
    cancel: Arc<AtomicBool>,
    folder: std::path::PathBuf,
    low: ObjId,
    rev: u64,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

pub struct State {
    open: bool,
    size: u32,
    cage: f32,
    reach: f32,
    job: Option<Job>,
    share: f32,
    status: String,
}

impl Default for State {
    fn default() -> Self {
        State { open: false, size: 1024, cage: 0.05, reach: 0.0, job: None, share: 0.0, status: String::new() }
    }
}

pub(super) fn only(scene: &BuildScene, wanted: &[ObjId]) -> BuildScene {
    let mut keep: Vec<ObjId> = wanted.to_vec();
    for id in wanted {
        let mut up = scene.obj(*id).and_then(|o| o.parent);
        while let Some(p) = up {
            if keep.contains(&p) {
                break;
            }
            keep.push(p);
            up = scene.obj(p).and_then(|o| o.parent);
        }
    }
    let mut out = scene.clone();
    out.objects.retain(|o| keep.contains(&o.id));
    for o in &mut out.objects {
        o.visible = true;
        if !wanted.contains(&o.id) {
            o.mesh = Default::default();
            o.mods.clear();
            o.kind = model::ObjKind::Empty;
        }
    }
    out.anims.clear();
    out.reindex();
    out
}

pub(super) fn uv_problem(mesh: &emesh::EMesh) -> Option<&'static str> {
    if mesh.faces.iter().any(|f| f.tx.auto) {
        return Some("The simple model still uses automatic texture placing. Unwrap it first (UV editor)");
    }
    if mesh.faces.iter().flat_map(|f| &f.uv).any(|uv| uv.iter().any(|v| !(-0.001..=1.001).contains(v))) {
        return Some("Some UVs of the simple model are outside the picture. Pack or unwrap them first");
    }
    None
}

pub(super) fn apply_normal_map(scene: &mut BuildScene, low: ObjId, texture: u32) -> bool {
    let Some(object) = scene.obj(low) else { return false };
    let used: std::collections::BTreeSet<Option<u32>> = object.mesh.faces.iter().map(|f| f.m).collect();
    let name = object.name.clone();
    let mut swap = std::collections::BTreeMap::new();
    for slot in used {
        let shared = scene.objects.iter().any(|o| o.id != low && o.mesh.faces.iter().any(|f| f.m == slot));
        let id = match slot {
            Some(m) if !shared => m,
            _ => {
                let new = scene.new_material(&format!("{name} baked"), None);
                if let Some(old) = slot.and_then(|m| scene.materials.iter().find(|x| x.id == m).cloned()) {
                    if let Some(made) = scene.materials.iter_mut().find(|x| x.id == new) {
                        let name = made.name.clone();
                        *made = old;
                        made.id = new;
                        made.name = name;
                    }
                }
                swap.insert(slot, new);
                new
            }
        };
        if let Some(m) = scene.materials.iter_mut().find(|x| x.id == id) {
            m.set_normal_map(Some(texture));
        }
    }
    if let Some(o) = scene.obj_mut(low) {
        if !swap.is_empty() {
            for f in &mut Arc::make_mut(&mut o.mesh).faces {
                if let Some(new) = swap.get(&f.m) {
                    f.m = Some(*new);
                }
            }
        }
        o.rev = model::next_gen();
    }
    true
}

impl BuildTab {
    pub(super) fn open_normal_bake(&mut self) {
        if !crate::platform::blender::ui::require("Baking a normal map") {
            return;
        }
        self.nbake.open = true;
    }

    fn bake_pair(&self, scene: &BuildScene) -> Option<(ObjId, Vec<ObjId>)> {
        let mesh = |id: &ObjId| scene.obj(*id).is_some_and(|o| o.is_mesh());
        let low = self.sel.active().filter(mesh)?;
        let high: Vec<ObjId> = self.sel.objs.iter().copied().filter(|i| *i != low && mesh(i)).collect();
        (!high.is_empty()).then_some((low, high))
    }

    fn start_normal_bake(&mut self, scene: &BuildScene, shared: &Shared) -> anyhow::Result<()> {
        let (low, high) = self.bake_pair(scene).context("Select the detailed model, then Shift+click the simple one")?;
        let program = crate::platform::blender::find().ok_or(crate::platform::blender::MISSING).map_err(anyhow::Error::msg)?;
        if let Some(why) = crate::platform::blender::ready_version().as_deref().and_then(crate::platform::blender::too_old) {
            return Err(anyhow::Error::msg(why));
        }
        let script =
            crate::platform::blender::script("kiln_bake_normal.py").context("Kiln's Blender script is missing. Install Kiln again")?;
        if let Some(why) = scene.obj(low).and_then(|o| uv_problem(&o.mesh)) {
            return Err(anyhow::Error::msg(why));
        }
        let rev = scene.obj(low).map(|o| o.rev).unwrap_or_default();
        let folder = std::env::temp_dir().join(format!("kiln_bake_{}_{}", std::process::id(), model::next_gen()));
        std::fs::create_dir_all(&folder)?;
        for (name, ids) in [("high.glb", high.as_slice()), ("low.glb", std::slice::from_ref(&low))] {
            let bytes = glb::export_glb_plain(&only(scene, ids), shared)?;
            std::fs::write(folder.join(name), bytes)?;
        }
        let args = vec![self.nbake.size.to_string(), self.nbake.cage.to_string(), self.nbake.reach.to_string()];
        let cancel = Arc::new(AtomicBool::new(false));
        let from = crate::platform::blender::run(program, script, folder.clone(), args, cancel.clone());
        self.nbake.job = Some(Job { from, cancel, folder, low, rev });
        self.nbake.share = 0.0;
        self.nbake.status = "Starting Blender".into();
        Ok(())
    }

    fn poll_normal_bake(&mut self, ctx: &egui::Context, scene: &mut BuildScene, shared: &mut Shared) {
        let Some(job) = &self.nbake.job else { return };
        let done = loop {
            match job.from.try_recv() {
                Ok(crate::platform::blender::Event::Progress(share, text)) => {
                    self.nbake.share = share;
                    self.nbake.status = text;
                }
                Ok(crate::platform::blender::Event::Done(done)) => break done,
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(150));
                    return;
                }
                Err(mpsc::TryRecvError::Disconnected) => break Err(anyhow::anyhow!("The bake stopped")),
            }
        };
        let (folder, low, rev) = (job.folder.clone(), job.low, job.rev);
        self.nbake.job = None;
        let picture = done.and_then(|()| {
            image::open(folder.join("normal.png"))
                .map(|i| i.to_rgba8())
                .map_err(|e| anyhow::anyhow!("The baked picture could not be read: {e}"))
        });
        let _ = std::fs::remove_dir_all(&folder);
        match picture {
            Err(e) => self.nbake.status = format!("{e:#}"),
            Ok(_) if !scene.obj(low).is_some_and(|o| o.rev == rev) => {
                self.nbake.status = "The simple model changed while baking, so nothing was applied. Bake again".into()
            }
            Ok(picture) => {
                let name = format!("{} normal", scene.obj(low).map(|o| o.name.clone()).unwrap_or_default());
                let texture = shared.add_texture(&name, picture.width(), picture.height(), picture.into_raw());
                apply_normal_map(scene, low, texture);
                scene.touch();
                self.commit(scene, "bake normal map");
                self.nbake.status = format!("Done. \"{name}\" is on the simple model's material");
                crate::modules::notify_brief("Normal map baked");
            }
        }
    }

    pub(super) fn normal_bake_ui(&mut self, ctx: &egui::Context, scene: &mut BuildScene, shared: &mut Shared) {
        self.poll_normal_bake(ctx, scene, shared);
        if !self.nbake.open {
            return;
        }
        let found = crate::platform::blender::ready_version();
        let pair = self.bake_pair(scene);
        let names = pair.as_ref().map(|(low, high)| (scene.obj(*low).map(|o| o.name.clone()).unwrap_or_default(), high.len()));
        let mut open = true;
        let mut start = false;
        window::Window::new("Bake normal map")
            .room(2.0 * crate::theme::ROW_H)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(340.0)
            .show(ctx, |ui| {
                ui.set_max_width(340.0);
                if found.is_none() {
                    ui.add(egui::Label::new(crate::platform::blender::MISSING).wrap());
                    if crate::theme::btn(ui, "Set up Blender…").clicked() {
                        crate::platform::blender::ui::ask("Baking a normal map");
                    }
                    ui.separator();
                }
                match &names {
                    Some((low, high)) => {
                        ui.add(egui::Label::new(format!("Detail from {high} selected model(s) onto \"{low}\"")).wrap());
                    }
                    None => {
                        ui.add(
                            egui::Label::new(
                                "Select the detailed model, then Shift+click the simple one. The simple one needs UVs that do not overlap",
                            )
                            .wrap(),
                        );
                    }
                }
                egui::Grid::new("normal_bake_options").num_columns(2).show(ui, |ui| {
                    ui.label("Size");
                    crate::theme::kit::ComboBox::from_id_salt("normal_bake_size").selected_text(format!("{} px", self.nbake.size)).show_ui(
                        ui,
                        |ui| {
                            for s in SIZES {
                                crate::theme::kit::selectable_value(ui, &mut self.nbake.size, s, format!("{s} px"));
                            }
                        },
                    );
                    ui.end_row();
                    ui.label("Cage");
                    ui.add(crate::theme::kit::DragValue::new(&mut self.nbake.cage).speed(0.005).range(0.0..=10.0))
                        .on_hover_text("How far outside the simple model to start looking for detail");
                    ui.end_row();
                    ui.label("Reach");
                    ui.add(crate::theme::kit::DragValue::new(&mut self.nbake.reach).speed(0.01).range(0.0..=100.0))
                        .on_hover_text("How far to look. 0 means no limit");
                    ui.end_row();
                });
                if self.nbake.job.is_some() {
                    ui.add(crate::theme::look::progress(self.nbake.share));
                }
                if !self.nbake.status.is_empty() {
                    ui.add(egui::Label::new(&self.nbake.status).wrap());
                }
                window::footer(ui, |ui| {
                    if self.nbake.job.is_some() {
                        if crate::theme::btn(ui, "Cancel").clicked() {
                            if let Some(job) = &self.nbake.job {
                                job.cancel.store(true, Ordering::Relaxed);
                            }
                        }
                    } else {
                        start = ui
                            .add_enabled(found.is_some() && names.is_some(), crate::theme::kit::Button::new("Bake"))
                            .on_disabled_hover_text("Bake needs Blender and two picked objects")
                            .clicked();
                    }
                });
            });
        self.nbake.open = open;
        if start {
            if let Err(e) = self.start_normal_bake(scene, shared) {
                self.nbake.status = format!("{e:#}");
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/normalbake/tests.rs"]
mod tests;
