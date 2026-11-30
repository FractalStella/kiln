use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

const SIZES: [u32; 4] = [512, 1024, 2048, 4096];

struct Job { from: mpsc::Receiver<crate::blender::Event>, cancel: Arc<AtomicBool>, folder: std::path::PathBuf, low: ObjId, rev: u64 }

impl Drop for Job { fn drop(&mut self) { self.cancel.store(true, Ordering::Relaxed); } }

pub struct State { open: bool, size: u32, cage: f32, reach: f32, found: Option<Option<String>>, job: Option<Job>, share: f32, status: String }

impl Default for State { fn default() -> Self { State { open: false, size: 1024, cage: 0.05, reach: 0.0, found: None, job: None, share: 0.0, status: String::new() } } }

pub(super) fn only(scene: &BuildScene, wanted: &[ObjId]) -> BuildScene {
    let mut keep: Vec<ObjId> = wanted.to_vec();
    for id in wanted {
        let mut up = scene.obj(*id).and_then(|o| o.parent);
        while let Some(p) = up { if keep.contains(&p) { break; } keep.push(p); up = scene.obj(p).and_then(|o| o.parent); }
    }
    let mut out = scene.clone();
    out.objects.retain(|o| keep.contains(&o.id));
    for o in &mut out.objects {
        o.visible = true;
        if !wanted.contains(&o.id) { o.mesh = Default::default(); o.mods.clear(); o.kind = model::ObjKind::Empty; }
    }
    out.anims.clear();
    out.reindex();
    out
}

pub(super) fn uv_problem(mesh: &emesh::EMesh) -> Option<&'static str> {
    if mesh.faces.iter().any(|f| f.tx.auto) { return Some("The simple model still uses automatic texture placing. Unwrap it first (UV editor)"); }
    if mesh.faces.iter().flat_map(|f| &f.uv).any(|uv| uv.iter().any(|v| !(-0.001..=1.001).contains(v))) { return Some("Some UVs of the simple model are outside the picture. Pack or unwrap them first"); }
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
                    if let Some(made) = scene.materials.iter_mut().find(|x| x.id == new) { let name = made.name.clone(); *made = old; made.id = new; made.name = name; }
                }
                swap.insert(slot, new);
                new
            }
        };
        if let Some(m) = scene.materials.iter_mut().find(|x| x.id == id) { m.set_normal_map(Some(texture)); }
    }
    if let Some(o) = scene.obj_mut(low) {
        if !swap.is_empty() { for f in &mut Arc::make_mut(&mut o.mesh).faces { if let Some(new) = swap.get(&f.m) { f.m = Some(*new); } } }
        o.rev = model::next_gen();
    }
    true
}

impl BuildTab {
    pub(super) fn open_normal_bake(&mut self) { self.nbake.open = true; self.nbake.found = None; }

    fn bake_pair(&self, scene: &BuildScene) -> Option<(ObjId, Vec<ObjId>)> {
        let mesh = |id: &ObjId| scene.obj(*id).is_some_and(|o| o.is_mesh());
        let low = self.sel.active().filter(mesh)?;
        let high: Vec<ObjId> = self.sel.objs.iter().copied().filter(|i| *i != low && mesh(i)).collect();
        (!high.is_empty()).then_some((low, high))
    }

    fn start_normal_bake(&mut self, scene: &BuildScene, shared: &Shared) -> Result<(), String> {
        let (low, high) = self.bake_pair(scene).ok_or("Select the detailed model, then Shift+click the simple one")?;
        let program = crate::blender::find().ok_or(crate::blender::MISSING)?;
        let script = crate::blender::script("kiln_bake_normal.py").ok_or("Kiln's Blender script is missing. Install Kiln again")?;
        if let Some(why) = scene.obj(low).and_then(|o| uv_problem(&o.mesh)) { return Err(why.into()); }
        let rev = scene.obj(low).map(|o| o.rev).unwrap_or_default();
        let folder = std::env::temp_dir().join(format!("kiln_bake_{}_{}", std::process::id(), model::next_gen()));
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        for (name, ids) in [("high.glb", high.as_slice()), ("low.glb", std::slice::from_ref(&low))] {
            let bytes = glb::export_glb_plain(&only(scene, ids), shared).map_err(|e| e.to_string())?;
            std::fs::write(folder.join(name), bytes).map_err(|e| e.to_string())?;
        }
        let args = vec![self.nbake.size.to_string(), self.nbake.cage.to_string(), self.nbake.reach.to_string()];
        let cancel = Arc::new(AtomicBool::new(false));
        let from = crate::blender::run(program, script, folder.clone(), args, cancel.clone());
        self.nbake.job = Some(Job { from, cancel, folder, low, rev });
        self.nbake.share = 0.0;
        self.nbake.status = "Starting Blender".into();
        Ok(())
    }

    fn poll_normal_bake(&mut self, ctx: &egui::Context, scene: &mut BuildScene, shared: &mut Shared) {
        let Some(job) = &self.nbake.job else { return };
        let done = loop {
            match job.from.try_recv() {
                Ok(crate::blender::Event::Progress(share, text)) => { self.nbake.share = share; self.nbake.status = text; }
                Ok(crate::blender::Event::Done(done)) => break done,
                Err(mpsc::TryRecvError::Empty) => { ctx.request_repaint_after(std::time::Duration::from_millis(150)); return; }
                Err(mpsc::TryRecvError::Disconnected) => break Err("The bake stopped".into()),
            }
        };
        let (folder, low, rev) = (job.folder.clone(), job.low, job.rev);
        self.nbake.job = None;
        let picture = done.and_then(|()| image::open(folder.join("normal.png")).map(|i| i.to_rgba8()).map_err(|e| format!("The baked picture could not be read: {e}")));
        let _ = std::fs::remove_dir_all(&folder);
        match picture {
            Err(e) => self.nbake.status = e,
            Ok(_) if !scene.obj(low).is_some_and(|o| o.rev == rev) => self.nbake.status = "The simple model changed while baking, so nothing was applied. Bake again".into(),
            Ok(picture) => {
                let name = format!("{} normal", scene.obj(low).map(|o| o.name.clone()).unwrap_or_default());
                let texture = shared.add_texture(&name, picture.width(), picture.height(), picture.into_raw());
                apply_normal_map(scene, low, texture);
                scene.touch();
                self.commit(scene, "bake normal map");
                self.nbake.status = format!("Done. \"{name}\" is on the simple model's material");
                self.toast("Normal map baked");
            }
        }
    }

    pub(super) fn normal_bake_ui(&mut self, ctx: &egui::Context, scene: &mut BuildScene, shared: &mut Shared) {
        if let Some(picked) = crate::tabs::fd::take("model_blender") {
            self.nbake.found = None;
            self.nbake.status = match crate::blender::choose(&picked) { Ok(v) => format!("Using {v}"), Err(e) => e };
        }
        self.poll_normal_bake(ctx, scene, shared);
        if !self.nbake.open { return; }
        let found = self.nbake.found.get_or_insert_with(|| crate::blender::find().and_then(|p| crate::blender::version(&p))).clone();
        let pair = self.bake_pair(scene);
        let names = pair.as_ref().map(|(low, high)| (scene.obj(*low).map(|o| o.name.clone()).unwrap_or_default(), high.len()));
        let mut open = true;
        let mut start = false;
        egui::Window::new("Bake normal map").open(&mut open).collapsible(false).resizable(false).default_width(340.0).show(ctx, |ui| {
            ui.set_max_width(340.0);
            match &found {
                None => {
                    ui.add(egui::Label::new(crate::blender::MISSING).wrap());
                    ui.horizontal(|ui| {
                        if ui.button("Get Blender").on_hover_text("Opens the official download page in your browser").clicked() { let _ = crate::open_target::open_target(crate::blender::DOWNLOAD_PAGE); }
                        if ui.button("Check again").clicked() { self.nbake.found = None; }
                    });
                }
                Some(version) => { ui.label(version); }
            }
            if ui.button("Choose Blender…").on_hover_text("Pick the blender program on this computer").clicked() {
                crate::tabs::fd::pick("model_blender", || crate::tabs::fd::Dialog::new().set_title("Pick the Blender program"));
            }
            ui.separator();
            match &names {
                Some((low, high)) => { ui.add(egui::Label::new(format!("Detail from {high} selected model(s) onto \"{low}\"")).wrap()); }
                None => { ui.add(egui::Label::new("Select the detailed model, then Shift+click the simple one. The simple one needs UVs that do not overlap").wrap()); }
            }
            egui::Grid::new("normal_bake_options").num_columns(2).show(ui, |ui| {
                ui.label("Size"); egui::ComboBox::from_id_salt("normal_bake_size").selected_text(format!("{} px", self.nbake.size)).show_ui(ui, |ui| { for s in SIZES { ui.selectable_value(&mut self.nbake.size, s, format!("{s} px")); } }); ui.end_row();
                ui.label("Cage"); ui.add(egui::DragValue::new(&mut self.nbake.cage).speed(0.005).range(0.0..=10.0)).on_hover_text("How far outside the simple model to start looking for detail"); ui.end_row();
                ui.label("Reach"); ui.add(egui::DragValue::new(&mut self.nbake.reach).speed(0.01).range(0.0..=100.0)).on_hover_text("How far to look. 0 means no limit"); ui.end_row();
            });
            if self.nbake.job.is_some() {
                ui.add(egui::ProgressBar::new(self.nbake.share));
                if ui.button("Cancel").clicked() { if let Some(job) = &self.nbake.job { job.cancel.store(true, Ordering::Relaxed); } }
            } else {
                start = ui.add_enabled(found.is_some() && names.is_some(), egui::Button::new("Bake")).clicked();
            }
            if !self.nbake.status.is_empty() { ui.add(egui::Label::new(&self.nbake.status).wrap()); }
        });
        self.nbake.open = open;
        if start { if let Err(e) = self.start_normal_bake(scene, shared) { self.nbake.status = e; } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] #[ignore = "needs Blender"] fn blender_bakes_a_real_normal_map() {
        let mut s = BuildScene::default(); let sh = Shared::default();
        let mut ids = vec![];
        for (name, bump) in [("high", 0.2), ("low", 0.0)] {
            let id = s.add_object(name, model::ObjKind::Mesh);
            if let Some(o) = s.obj_mut(id) {
                let mut m = emesh::EMesh::default();
                m.verts = vec![[0.0; 3], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0], [0.5, bump, 0.5]];
                let uv = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.5, 0.5]];
                for (a, b) in [(1usize, 0usize), (2, 1), (3, 2), (0, 3)] { let mut f = emesh::Face::new(vec![a as u32, b as u32, 4], None); f.uv = vec![uv[a], uv[b], uv[4]]; f.tx.auto = false; m.faces.push(f); }
                o.mesh = Arc::new(m);
            }
            ids.push(id);
        }
        assert_eq!(uv_problem(&s.obj(ids[1]).unwrap().mesh), None);
        let folder = std::env::temp_dir().join(format!("kiln_bake_test_{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for (name, id) in [("high.glb", ids[0]), ("low.glb", ids[1])] { std::fs::write(folder.join(name), glb::export_glb_plain(&only(&s, &[id]), &sh).unwrap()).unwrap(); }
        let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/blender/kiln_bake_normal.py");
        let events = crate::blender::run(crate::blender::program(), script, folder.clone(), vec!["128".into(), "0.4".into(), "0".into()], Default::default());
        let done = events.iter().find_map(|e| match e { crate::blender::Event::Done(d) => Some(d), _ => None }).unwrap();
        assert_eq!(done, Ok(()));
        let picture = image::open(folder.join("normal.png")).unwrap().to_rgb8();
        let tilted = picture.pixels().filter(|p| (p[0] as i32 - 128).abs() > 20 || (p[1] as i32 - 128).abs() > 20).count();
        let _ = std::fs::remove_dir_all(&folder);
        assert!(tilted > 1000, "only {tilted} tilted pixels");
    }

    #[test] fn a_baked_map_does_not_leak_onto_models_that_share_a_material() {
        let mut s = BuildScene::default();
        let mat = s.new_material("stone", None);
        let mut ids = vec![];
        for name in ["low", "other"] {
            let id = s.add_object(name, model::ObjKind::Mesh);
            if let Some(o) = s.obj_mut(id) { let mut m = emesh::EMesh::default(); m.verts = vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]; m.faces = vec![emesh::Face::new(vec![0, 1, 2], Some(mat))]; o.mesh = Arc::new(m); }
            ids.push(id);
        }
        assert!(apply_normal_map(&mut s, ids[0], 7));
        let of = |s: &BuildScene, id| { let m = s.obj(id).and_then(|o| o.mesh.faces[0].m); s.materials.iter().find(|x| Some(x.id) == m).and_then(|x| x.normal_map()) };
        assert_eq!((of(&s, ids[0]), of(&s, ids[1])), (Some(7), None));
    }
}
