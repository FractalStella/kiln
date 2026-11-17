//! Live link to the source .clip / .psd: when the file changes on disk, the rig takes the new pixels and any new layers / groups,
//! keeping bones, skins, keys and everything edited in Kiln. Layers are matched through the path they had in the file (stored per node
//! in `Ext::src_keys`, falling back to the layer name), so renaming or regrouping them in Kiln does not break the link.
//! Layers deleted in Kiln stay deleted. A watcher thread polls the file and re-reads it in the background, so the update is ready
//! the moment Kiln is back in front (a hidden window does not draw frames).
use super::*;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, UNIX_EPOCH};

#[derive(Clone, Default, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Source {
    pub path: String, pub mtime: u64,
    /// linked to an existing rig: the first sync only refreshes matching layers (no layers added)
    #[serde(default)] pub first: bool,
}

struct Watch { path: String, stop: Arc<AtomicBool>, force: Arc<AtomicBool>, rx: mpsc::Receiver<(u64, anyhow::Result<ImpDoc>)> }
impl Drop for Watch { fn drop(&mut self) { self.stop.store(true, Ordering::Relaxed); } }

#[derive(Default)]
pub struct SyncState { watch: Option<Watch>, pick_rx: Option<mpsc::Receiver<Option<PathBuf>>>, busy: bool }

fn mtime(p: &Path) -> Option<u64> { std::fs::metadata(p).ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok().map(|d| d.as_nanos() as u64) }
pub fn syncable(p: &Path) -> bool { p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["clip", "psd", "psb"].contains(&e.to_lowercase().as_str())) }

/// Path of every node in the file order: "parent key/name#n" plus a kind tag, n counting same-named siblings.
fn keys(d: &Doc) -> Vec<(Id, String)> {
    fn walk(d: &Doc, ids: &[Id], prefix: &str, out: &mut Vec<(Id, String)>, depth: usize) {
        if depth > 64 { return; }
        let mut seen: HashMap<(&str, bool), usize> = HashMap::new();
        for &i in ids { let Some(n) = d.nodes.get(i) else { continue }; let g = matches!(n.kind, Kind::Group { .. });
            let c = seen.entry((n.name.as_str(), g)).or_default(); let k = format!("{prefix}/{}{}#{}", if g { "g:" } else { "" }, n.name, *c); *c += 1;
            out.push((i, k.clone())); walk(d, d.children(i), &k, out, depth + 1); }
    }
    let mut out = vec![]; walk(d, &d.roots, "", &mut out, 0); out
}
fn canon(path: &Path) -> PathBuf { std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf()) }
/// Remember where a freshly opened `doc` came from (only layered files can be re-read).
pub fn link(doc: &mut Doc, path: &Path) {
    if !syncable(path) { doc.ext.source = None; doc.ext.src_keys.clear(); return; }
    let p = canon(path);
    doc.ext.source = Some(Source { path: p.to_string_lossy().into(), mtime: mtime(&p).unwrap_or(0), first: false });
    doc.ext.src_keys = keys(doc).into_iter().collect(); doc.ext.src_skip.clear();
}
/// Rest position of a node in world units (the sum of its own and its parents' offsets; imported files have no rotation or scale).
fn rest_pos(d: &Doc, id: Id) -> [f32; 2] { let (mut p, mut x, mut n) = (Some(id), [0.0f32; 2], 0); while let Some(i) = p { let Some(nd) = d.nodes.get(i) else { break }; x[0] += nd.xf.x; x[1] += nd.xf.y; p = nd.parent; n += 1; if n > 256 { break; } } x }

fn spawn_watch(ctx: &egui::Context, src: &Source, opts: ImportOpts) -> Watch {
    let (tx, rx) = mpsc::channel(); let stop = Arc::new(AtomicBool::new(false)); let force = Arc::new(AtomicBool::new(false));
    let (p, mut known, ctx, st, fo) = (PathBuf::from(&src.path), src.mtime, ctx.clone(), stop.clone(), force.clone());
    std::thread::spawn(move || {
        let mut seen: Option<u64> = None;
        loop {
            std::thread::sleep(Duration::from_millis(400)); if st.load(Ordering::Relaxed) { break; }
            let Some(m) = mtime(&p) else { seen = None; continue };
            let forced = fo.swap(false, Ordering::Relaxed);
            if !forced { if m == known { seen = None; continue; }
                // read only once the time stops changing: the painting app may still be writing the file
                if seen != Some(m) { seen = Some(m); continue; } }
            seen = None; known = m;
            let r = import::open(&p, &opts); if st.load(Ordering::Relaxed) || tx.send((m, r)).is_err() { break; } ctx.request_repaint();
        }
    });
    Watch { path: src.path.clone(), stop, force, rx }
}

impl Rig2d {
    pub(super) fn sync_tick(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.qa.sync.pick_rx { match rx.try_recv() { Ok(p) => { self.qa.sync.pick_rx = None; if let Some(p) = p { self.link_source_file(p); } } Err(mpsc::TryRecvError::Disconnected) => self.qa.sync.pick_rx = None, Err(mpsc::TryRecvError::Empty) => {} } }
        let src = self.doc.as_ref().and_then(|d| d.ext.source.clone());
        // one watcher per linked file: (re)start it when the link changes, stop it when the link goes away
        match &src { Some(s) => if self.qa.sync.watch.as_ref().is_none_or(|w| w.path != s.path) { self.qa.sync.watch = Some(spawn_watch(ctx, s, self.opts)); }, None => self.qa.sync.watch = None }
        if self.loading.is_some() || self.drag.is_some() { return; }
        let Some(w) = &self.qa.sync.watch else { return };
        match w.rx.try_recv() {
            Ok((m, Ok(imp))) => { self.qa.sync.busy = false; self.apply_sync(imp, m); }
            Ok((m, Err(e))) => { self.qa.sync.busy = false; if let Some(s) = self.doc.as_mut().and_then(|d| d.ext.source.as_mut()) { s.mtime = m; } self.status = format!("The source file changed but could not be read: {e}"); }
            Err(_) => {}
        }
    }
    /// Read the source file now, changed or not.
    pub(super) fn sync_now(&mut self) { if let Some(w) = &self.qa.sync.watch { w.force.store(true, Ordering::Relaxed); self.qa.sync.busy = true; self.status = "Reading the source file…".into(); } }
    /// Link the open rig to a .clip / .psd it was made from (rigs saved before Kiln had live sync, or a re-saved copy of the file).
    pub(super) fn link_source_file(&mut self, path: PathBuf) {
        if !syncable(&path) { self.status = "Only layered files can be linked: .clip, .psd or .psb".into(); return; }
        let Some(doc) = self.doc.as_mut() else { return }; let p = canon(&path);
        let same = doc.ext.source.as_ref().is_some_and(|s| s.path == p.to_string_lossy());
        doc.ext.source = Some(Source { path: p.to_string_lossy().into(), mtime: 0, first: !same });
        if !same { doc.ext.src_keys = keys(doc).into_iter().collect(); doc.ext.src_skip.clear(); }
        self.commit(); self.qa.sync.watch = None; self.qa.sync.busy = true;
        self.status = format!("Linked to {}: reading it now; from now on saving it updates the rig", p.file_name().unwrap_or_default().to_string_lossy());
    }
    pub(super) fn unlink_source(&mut self) { if let Some(d) = self.doc.as_mut() { d.ext.source = None; d.ext.src_keys.clear(); d.ext.src_skip.clear(); } self.qa.sync.watch = None; self.commit(); self.status = "Source file unlinked: the rig no longer follows it".into(); }
    /// "Source file" block of the Import menu.
    pub(super) fn source_ui(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("Live source file").small().color(crate::theme::BONE3));
        let Some(doc) = &self.doc else { ui.label(egui::RichText::new("Open a .clip or .psd: Kiln follows it while you paint").small()); return };
        match doc.ext.source.clone() {
            Some(s) => {
                let name = Path::new(&s.path).file_name().map_or(s.path.clone(), |n| n.to_string_lossy().to_string());
                ui.label(format!("Following {name}")).on_hover_text(&s.path);
                let missing = !Path::new(&s.path).exists();
                ui.label(egui::RichText::new(if missing { "The file is missing: link it again" } else if self.qa.sync.busy { "Reading…" } else { "Saving it in your painting app updates the layers here (bones, weights and keys stay)" }).small().color(if missing { crate::theme::EMBER_HI } else { crate::theme::BONE3 }));
                ui.horizontal(|ui| {
                    if ui.add_enabled(!missing, egui::Button::new("Sync now")).on_hover_text("Read the file again right away").clicked() { self.sync_now(); }
                    if ui.button("Change…").clicked() { self.pick_source(ui.ctx()); }
                    if ui.button("Unlink").on_hover_text("Stop following the file").clicked() { self.unlink_source(); }
                });
            }
            None => { if ui.button("Link source file…").on_hover_text("Pick the .clip / .psd this rig was made from: its layers update whenever you save it").clicked() { self.pick_source(ui.ctx()); } }
        }
    }
    fn pick_source(&mut self, ctx: &egui::Context) { if self.qa.sync.pick_rx.is_none() { self.qa.sync.pick_rx = Some(super::super::dialog_thread(ctx, || rfd::FileDialog::new().add_filter("Layered images", &["clip", "psd", "psb"]).pick_file())); } }

    fn apply_sync(&mut self, imp: ImpDoc, m: u64) {
        let fresh = Doc::from_import(&self.gpu, imp);
        let fkeys = keys(&fresh); let fpos: Vec<[f32; 2]> = (0..fresh.nodes.len()).map(|i| rest_pos(&fresh, i)).collect();
        let fparent: Vec<Option<Id>> = fresh.nodes.iter().map(|n| n.parent).collect();
        let fgroups = fresh.ext.groups.clone(); let froots = fresh.roots.clone();
        let fchildren: Vec<Vec<Id>> = (0..fresh.nodes.len()).map(|i| fresh.children(i).to_vec()).collect();
        let fnames: Vec<(String, bool)> = fresh.nodes.iter().map(|n| (n.name.clone(), matches!(n.kind, Kind::Group { .. }))).collect();
        let mut fnodes: Vec<Option<Node>> = fresh.nodes.into_iter().map(Some).collect();
        let (sharp, g) = (self.sharp, &self.gpu);
        let Some(doc) = self.doc.as_mut() else { return };
        let first = doc.ext.source.as_ref().is_some_and(|s| s.first);
        if doc.ext.src_keys.is_empty() { doc.ext.src_keys = keys(doc).into_iter().collect(); }
        let by_key: HashMap<String, Id> = doc.ext.src_keys.iter().filter(|(i, _)| **i < doc.nodes.len()).map(|(i, k)| (k.clone(), *i)).collect();
        let is_group = |d: &Doc, i: Id| matches!(d.nodes[i].kind, Kind::Group { .. });
        // fresh id -> existing id; deleted-in-Kiln nodes map to themselves but are left alone
        let mut map: HashMap<Id, Id> = HashMap::new(); let mut skip: HashSet<Id> = HashSet::new();
        let (mut updated, mut added, mut reskin, mut ignored) = (0usize, 0usize, vec![], 0usize);
        for (f, k) in &fkeys {
            let Some(&e) = by_key.get(k) else { continue }; if is_group(doc, e) != fnames[*f].1 { continue; }
            map.insert(*f, e); if !doc.is_live(e) { skip.insert(*f); }
        }
        // fallback for layers whose path changed (regrouped in Kiln, or a rig linked after the fact): the same name, in file order
        { let used: HashSet<Id> = map.values().copied().collect();
          let mut pool: HashMap<(String, bool), std::collections::VecDeque<Id>> = HashMap::new();
          for (i, _) in keys(doc) { if !used.contains(&i) && doc.is_live(i) && !doc.fx.is_effect(i) { pool.entry((doc.nodes[i].name.clone(), is_group(doc, i))).or_default().push_back(i); } }
          for (f, _) in &fkeys { if map.contains_key(f) { continue; } if let Some(e) = pool.get_mut(&fnames[*f]).and_then(|q| q.pop_front()) { map.insert(*f, e); } } }
        for (f, k) in &fkeys { if let Some(&e) = map.get(f) { doc.ext.src_keys.insert(e, k.clone()); } }
        // matched layers: new pixels (and position / mesh when the size changed)
        for (&f, &e) in &map {
            if skip.contains(&f) { continue; }
            let Some(Node { kind: Kind::Layer(fl), .. }) = fnodes[f].take() else { continue };
            let clip = fl.clip.and_then(|c| map.get(&c).copied());
            let Node { xf, kind: Kind::Layer(l), .. } = &mut doc.nodes[e] else { continue };
            let resized = l.w != fl.w || l.h != fl.h || l.src[0] != fl.src[0] || l.src[1] != fl.src[1];
            if resized {
                let (oc, nc) = ([l.src[0] + l.w as f32 / 2.0, l.src[1] + l.h as f32 / 2.0], [fl.src[0] + fl.w as f32 / 2.0, fl.src[1] + fl.h as f32 / 2.0]);
                xf.x += nc[0] - oc[0]; xf.y -= nc[1] - oc[1];
                l.w = fl.w; l.h = fl.h; l.src = fl.src;
                let (cols, rows, tight) = (l.mesh.cols, l.mesh.rows, l.mesh.tight && !l.mesh.is_contour());
                l.mesh = Mesh { cols, rows, tight, detail: l.mesh.detail, density: l.mesh.density, margin: l.mesh.margin, shade: l.mesh.shade.clone(), ..Default::default() };
                if let Some(b) = l.bind.take() { reskin.push((e, b.bones)); }
            }
            l.color = fl.color; l.pick = fl.pick; l.masks = fl.masks; if clip.is_some() { l.clip = clip; }
            if resized || l.mesh.tight { l.rebuild_geo(g); }
            updated += 1;
        }
        // new nodes, in file order (parents come before their children); a freshly linked rig only remembers them (they may have been deleted on purpose)
        for (f, k) in &fkeys {
            if map.contains_key(f) { continue; }
            if first || doc.ext.src_skip.contains(k) { if doc.ext.src_skip.insert(k.clone()) && !fnames[*f].1 { ignored += 1; } continue; }
            let Some(mut n) = fnodes[*f].take() else { continue };
            let parent = fparent[*f].and_then(|p| map.get(&p).copied()); if fparent[*f].is_some() && parent.is_none() { continue; }
            if parent.is_some_and(|p| !doc.is_live(p)) { continue; }
            let pp = parent.map_or([0.0; 2], |p| rest_pos(doc, p)); n.xf.x = fpos[*f][0] - pp[0]; n.xf.y = fpos[*f][1] - pp[1];
            n.parent = parent; let id = doc.nodes.len();
            match &mut n.kind { Kind::Group { children } => { children.clear(); if let Some(gp) = fgroups.get(f) { doc.ext.groups.insert(id, *gp); } }
                Kind::Layer(l) => { l.clip = l.clip.and_then(|c| map.get(&c).copied()); added += 1; } }
            doc.nodes.push(n); map.insert(*f, id); doc.ext.src_keys.insert(id, k.clone());
            // place it just above the node that sat below it in the file (bottom of the list when none)
            let sibs: &[Id] = match fparent[*f] { Some(p) => &fchildren[p], None => &froots };
            let below = sibs.iter().position(|x| x == f).and_then(|i| sibs[..i].iter().rev().find_map(|s| map.get(s).copied()));
            let list = match parent { Some(p) => match &mut doc.nodes[p].kind { Kind::Group { children } => children, _ => continue }, None => &mut doc.roots };
            let at = below.and_then(|b| list.iter().position(|x| *x == b)).map_or(0, |i| i + 1); list.insert(at.min(list.len()), id);
        }
        for (e, bones) in &reskin { let set: Vec<u32> = bones.iter().copied().filter(|b| doc.bones.iter().any(|x| x.id == *b)).collect(); if !set.is_empty() { doc.auto_bind(*e, &set, sharp); } }
        if let Some(s) = doc.ext.source.as_mut() { s.mtime = m; s.first = false; }
        let mut msg = format!("Synced with the source file: {updated} layer(s) updated, {added} new");
        if !reskin.is_empty() { msg += &format!(", {} resized layer(s) re-skinned with automatic weights", reskin.len()); }
        if ignored > 0 { msg += &crate::pl(format!(" · left out {ignored} layer(s) of the file that are not in this rig")); }
        self.status = msg; bump_rev(); self.dirty = true; self.refresh_pose(); self.commit();
    }
}

#[cfg(test)] mod tests {
    use super::*;
    /// KILN_SYNC_A / KILN_SYNC_B: two different layered files. Opens A, edits the rig, then rewrites the file on disk (A again, then B)
    /// and checks the watcher picks it up and the rig keeps its edits. No window.
    #[test] #[ignore] fn live_sync_end_to_end() {
        let (Ok(a), Ok(b), Ok(dir)) = (std::env::var("KILN_SYNC_A"), std::env::var("KILN_SYNC_B"), std::env::var("KILN_SYNC_DIR")) else { return };
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = crate::screenfx::tests::pollster_block(instance.request_adapter(&Default::default())).expect("adapter");
        let (device, queue) = crate::screenfx::tests::pollster_block(adapter.request_device(&wgpu::DeviceDescriptor { required_features: adapter.features() & wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES, required_limits: adapter.limits(), ..Default::default() })).expect("device");
        let gpu = Gpu { device: device.clone(), queue: queue.clone() }; let format = wgpu::TextureFormat::Bgra8Unorm;
        let rs = egui_wgpu::RenderState { instance: instance.clone(), adapter: adapter.clone(), available_adapters: vec![adapter].into(), device: device.clone(), queue, target_format: format, renderer: Arc::new(egui::mutex::RwLock::new(egui_wgpu::Renderer::new(&device, format, Default::default()))) };
        let ctx = egui::Context::default(); let mut r = Rig2d::new(&gpu, &rs);
        let f = PathBuf::from(&dir).join("live.clip"); std::fs::copy(&a, &f).unwrap();
        r.start_open(f.clone()); let t0 = std::time::Instant::now(); while r.doc.is_none() { r.poll_loading(); assert!(t0.elapsed().as_secs() < 60, "open timed out: {}", r.status); std::thread::sleep(Duration::from_millis(20)); }
        let n_layers = |r: &Rig2d| { let d = r.doc.as_ref().unwrap(); keys(d).iter().filter(|(i, _)| d.layer(*i).is_some()).count() };
        let n0 = n_layers(&r); assert!(r.doc.as_ref().unwrap().ext.source.is_some(), "a freshly opened .clip is linked"); println!("opened A: {n0} layers");
        // edits in Kiln: rename the first layer, delete the second
        let ls: Vec<Id> = { let d = r.doc.as_ref().unwrap(); keys(d).into_iter().map(|x| x.0).filter(|i| d.layer(*i).is_some()).collect() };
        { let d = r.doc.as_mut().unwrap(); d.nodes[ls[0]].name = "renamed in kiln".into(); let gone = ls[1]; match d.nodes[gone].parent { Some(p) => if let Kind::Group { children } = &mut d.nodes[p].kind { children.retain(|x| *x != gone) }, None => d.roots.retain(|x| *x != gone) } }
        let wait = |r: &mut Rig2d| { let t0 = std::time::Instant::now(); r.status.clear(); while !r.status.starts_with("Synced") { r.sync_tick(&ctx); assert!(t0.elapsed().as_secs() < 30, "no sync: {}", r.status); std::thread::sleep(Duration::from_millis(50)); } println!("{}", r.status); };
        r.sync_tick(&ctx); std::thread::sleep(Duration::from_millis(500));
        let touch = |p: &Path, from: &str| { std::fs::copy(from, p).unwrap(); let fl = std::fs::File::options().write(true).open(p).unwrap(); fl.set_modified(std::time::SystemTime::now() + Duration::from_secs(2)).unwrap(); };
        touch(&f, &a); wait(&mut r);
        assert_eq!(n_layers(&r), n0 - 1, "the deleted layer stays deleted and nothing is duplicated");
        assert_eq!(r.doc.as_ref().unwrap().nodes[ls[0]].name, "renamed in kiln", "Kiln's name stays");
        touch(&f, &b); wait(&mut r); println!("after B: {} layers", n_layers(&r));
        // an older rig without a link: link it by hand, the first sync only refreshes
        { let d = r.doc.as_mut().unwrap(); d.ext.source = None; d.ext.src_keys.clear(); } r.sync_tick(&ctx);
        let before = n_layers(&r); r.link_source_file(f.clone()); wait(&mut r); assert_eq!(n_layers(&r), before, "linking adds no layers");
    }
}
