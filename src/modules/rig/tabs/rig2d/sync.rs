use super::*;
use crate::gfx::rig2d::ext::Source;
use crate::gfx::rig2d::masks::{Follow, Shape};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, UNIX_EPOCH};

struct Watch {
    path: String,
    stop: Arc<AtomicBool>,
    rx: mpsc::Receiver<(u64, anyhow::Result<ImpDoc>)>,
}
impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[derive(Default)]
pub struct SyncState {
    watch: Option<Watch>,
    pick_rx: Option<mpsc::Receiver<Option<PathBuf>>>,
    busy: bool,
}

fn mtime(p: &Path) -> Option<u64> {
    std::fs::metadata(p).ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok().map(|d| d.as_nanos() as u64)
}
pub fn syncable(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["clip", "psd", "psb"].contains(&e.to_lowercase().as_str()))
}

fn keys(d: &Doc) -> Vec<(Id, String)> {
    fn walk(d: &Doc, ids: &[Id], prefix: &str, out: &mut Vec<(Id, String)>, depth: usize) {
        if depth > 64 {
            return;
        }
        let mut seen: HashMap<(&str, bool), usize> = HashMap::new();
        for &i in ids {
            let Some(n) = d.nodes.get(i) else { continue };
            let g = matches!(n.kind, Kind::Group { .. });
            let c = seen.entry((n.name.as_str(), g)).or_default();
            let k = format!("{prefix}/{}{}#{}", if g { "g:" } else { "" }, n.name, *c);
            *c += 1;
            out.push((i, k.clone()));
            walk(d, d.children(i), &k, out, depth + 1);
        }
    }
    let mut out = vec![];
    walk(d, &d.roots, "", &mut out, 0);
    out
}
fn canon(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}
pub fn link(doc: &mut Doc, path: &Path) {
    if !syncable(path) {
        doc.ext.source = None;
        doc.ext.src_keys.clear();
        return;
    }
    let p = canon(path);
    doc.ext.source = Some(Source { path: p.to_string_lossy().into(), mtime: mtime(&p).unwrap_or(0), first: false });
    doc.ext.src_keys = keys(doc).into_iter().collect();
    doc.ext.src_skip.clear();
}
fn rest_pos(d: &Doc, id: Id) -> [f32; 2] {
    let (mut p, mut x, mut n) = (Some(id), [0.0f32; 2], 0);
    while let Some(i) = p {
        let Some(nd) = d.nodes.get(i) else { break };
        x[0] += nd.xf.x;
        x[1] += nd.xf.y;
        p = nd.parent;
        n += 1;
        if n > 256 {
            break;
        }
    }
    x
}

fn spawn_watch(ctx: &egui::Context, src: &Source, opts: ImportOpts) -> Watch {
    let (tx, rx) = mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let (p, mut known, ctx, st) = (PathBuf::from(&src.path), src.mtime, ctx.clone(), stop.clone());
    std::thread::spawn(move || {
        let mut seen: Option<u64> = None;
        loop {
            std::thread::sleep(Duration::from_millis(400));
            if st.load(Ordering::Relaxed) {
                break;
            }
            let Some(m) = mtime(&p) else {
                seen = None;
                continue;
            };
            if m == known {
                seen = None;
                continue;
            }
            if seen != Some(m) {
                seen = Some(m);
                continue;
            }
            seen = None;
            known = m;
            let r = import::open(&p, &opts);
            if st.load(Ordering::Relaxed) || tx.send((m, r)).is_err() {
                break;
            }
            ctx.request_repaint();
        }
    });
    Watch { path: src.path.clone(), stop, rx }
}

fn remap(old: &[V2], tris: &[u32], new: &[V2]) -> Vec<[(usize, f32); 3]> {
    let boxes: Vec<[f32; 4]> = tris
        .chunks_exact(3)
        .map(|t| {
            let (a, b, c) = (old[t[0] as usize], old[t[1] as usize], old[t[2] as usize]);
            [a[0].min(b[0]).min(c[0]), a[1].min(b[1]).min(c[1]), a[0].max(b[0]).max(c[0]), a[1].max(b[1]).max(c[1])]
        })
        .collect();
    new.iter()
        .map(|q| {
            for (k, t) in tris.chunks_exact(3).enumerate() {
                let bx = boxes[k];
                if q[0] < bx[0] - 1e-3 || q[0] > bx[2] + 1e-3 || q[1] < bx[1] - 1e-3 || q[1] > bx[3] + 1e-3 {
                    continue;
                }
                let (i0, i1, i2) = (t[0] as usize, t[1] as usize, t[2] as usize);
                let (p0, p1, p2) = (old[i0], old[i1], old[i2]);
                let d = (p1[1] - p2[1]) * (p0[0] - p2[0]) + (p2[0] - p1[0]) * (p0[1] - p2[1]);
                if d.abs() < 1e-9 {
                    continue;
                }
                let l1 = ((p1[1] - p2[1]) * (q[0] - p2[0]) + (p2[0] - p1[0]) * (q[1] - p2[1])) / d;
                let l2 = ((p2[1] - p0[1]) * (q[0] - p2[0]) + (p0[0] - p2[0]) * (q[1] - p2[1])) / d;
                let l3 = 1.0 - l1 - l2;
                if l1 >= -1e-4 && l2 >= -1e-4 && l3 >= -1e-4 {
                    return [(i0, l1.max(0.0)), (i1, l2.max(0.0)), (i2, l3.max(0.0))];
                }
            }
            let n = old
                .iter()
                .enumerate()
                .min_by(|a, b| {
                    let da = (a.1[0] - q[0]).powi(2) + (a.1[1] - q[1]).powi(2);
                    let db = (b.1[0] - q[0]).powi(2) + (b.1[1] - q[1]).powi(2);
                    da.total_cmp(&db)
                })
                .map_or(0, |x| x.0);
            [(n, 1.0), (n, 0.0), (n, 0.0)]
        })
        .collect()
}
fn carry(map: &[[(usize, f32); 3]], vals: &[f32], dim: usize) -> Vec<f32> {
    map.iter()
        .flat_map(|m| (0..dim).map(move |c| m.iter().map(|(i, w)| vals.get(i * dim + c).copied().unwrap_or(0.0) * w).sum::<f32>()))
        .collect()
}
fn refresh_layer(doc: &mut Doc, g: &Gpu, e: Id, fl: LayerData, clip: Option<Id>) -> bool {
    let Some(l) = doc.layer(e) else { return false };
    let resized = l.w != fl.w || l.h != fl.h || l.src[0] != fl.src[0] || l.src[1] != fl.src[1];
    let reshaped = l.mesh.is_contour() && (l.pick.w != fl.pick.w || l.pick.h != fl.pick.h || l.pick.a != fl.pick.a);
    if !resized && !reshaped {
        let Some(l) = doc.layer_mut(e) else { return false };
        l.color = fl.color;
        l.pick = fl.pick;
        l.masks = fl.masks;
        if clip.is_some() {
            l.clip = clip;
        }
        if l.mesh.tight {
            l.rebuild_geo(g);
        }
        return false;
    }
    let pv = l.pivot;
    let piv = |src: [f32; 4], w: u32, h: u32| [src[0] + pv[0] * w as f32, src[1] + (1.0 - pv[1]) * h as f32];
    let (op, np) = (piv(l.src, l.w, l.h), piv(fl.src, fl.w, fl.h));
    let (dx, dy) = (np[0] - op[0], np[1] - op[1]);
    let off_old = l.mesh.off.clone();
    let tris_old: Vec<u32> = l.tris().into_owned();
    let old: Vec<V2> = doc
        .rest_local(e)
        .iter()
        .enumerate()
        .map(|(k, p)| [p[0] - off_old.get(k * 2).copied().unwrap_or(0.0) - dx, p[1] - off_old.get(k * 2 + 1).copied().unwrap_or(0.0) + dy])
        .collect();
    let bind_old = doc.layer(e).and_then(|l| l.bind.clone());
    let contour = doc.layer(e).is_some_and(|l| l.mesh.is_contour());
    {
        let Node { xf, kind: Kind::Layer(l), .. } = &mut doc.nodes[e] else { return false };
        xf.x += dx;
        xf.y -= dy;
        l.w = fl.w;
        l.h = fl.h;
        l.src = fl.src;
        l.color = fl.color;
        l.pick = fl.pick;
        l.masks = fl.masks;
        if clip.is_some() {
            l.clip = clip;
        }
        let m = &l.mesh;
        let p = crate::gfx::rig2d::rig::meshgen::Params { detail: m.detail, density: m.density, margin: m.margin };
        let fitted = if contour {
            let px = g.read_tex(&l.color, 4);
            let a: Vec<u8> = px.chunks_exact(4).map(|p| p[3]).collect();
            Some(crate::gfx::rig2d::rig::meshgen::generate(&a, l.w as usize, l.h as usize, &p)).filter(|x| !x.tris.is_empty())
        } else {
            None
        };
        let (x0, y1) = (-pv[0] * l.w as f32, (1.0 - pv[1]) * l.h as f32);
        l.mesh = match fitted {
            Some(f) => Mesh {
                cols: l.mesh.cols.max(1),
                rows: l.mesh.rows.max(1),
                tight: true,
                contour: true,
                rest: f.pts.iter().flat_map(|p| [x0 + p[0], y1 - p[1]]).collect(),
                tris: f.tris,
                detail: m.detail,
                density: m.density,
                margin: m.margin,
                shade: m.shade.clone(),
                ..Default::default()
            },
            None => Mesh {
                cols: l.mesh.cols,
                rows: l.mesh.rows,
                tight: l.mesh.tight && !l.mesh.is_contour(),
                detail: m.detail,
                density: m.density,
                margin: m.margin,
                shade: m.shade.clone(),
                ..Default::default()
            },
        };
        l.bind = None;
        l.rebuild_geo(g);
    }
    let new = doc.rest_local(e);
    let map = remap(&old, &tris_old, &new);
    let n_old = old.len();
    if let Some(l) = doc.layer_mut(e) {
        if off_old.len() == n_old * 2 && off_old.iter().any(|v| *v != 0.0) {
            l.mesh.off = carry(&map, &off_old, 2);
            l.rebuild_geo(g);
        }
        if let Some(b) = bind_old.filter(|b| b.wt.len() == n_old * 4) {
            let nb = b.bones.len();
            let dense: Vec<f32> = (0..n_old)
                .flat_map(|v| {
                    let mut d = vec![0.0f32; nb];
                    for k in 0..4 {
                        let w = b.wt[v * 4 + k];
                        if w > 0.0 {
                            if let Some(x) = d.get_mut(b.idx[v * 4 + k] as usize) {
                                *x += w;
                            }
                        }
                    }
                    d
                })
                .collect();
            let nd = carry(&map, &dense, nb);
            let (mut idx, mut wt) = (vec![0u8; new.len() * 4], vec![0f32; new.len() * 4]);
            for v in 0..new.len() {
                let d = &nd[v * nb..(v + 1) * nb];
                let mut o: Vec<usize> = (0..nb).collect();
                o.sort_by(|a, c| d[*c].total_cmp(&d[*a]));
                o.truncate(4);
                let s: f32 = o.iter().map(|k| d[*k]).sum::<f32>().max(1.0);
                for (k, j) in o.iter().enumerate() {
                    if d[*j] > 0.0 {
                        idx[v * 4 + k] = *j as u8;
                        wt[v * 4 + k] = d[*j] / s;
                    }
                }
            }
            l.bind = Some(Bind { bones: b.bones, idx, wt });
        }
    }
    for a in &mut doc.anims {
        if let Some(t) = a.nodes.get_mut(&e) {
            super::docops::shift_position(t, [dx, -dy]);
            for k in &mut t.ffd {
                k.v = if k.v.len() == n_old * 2 { carry(&map, &k.v, 2) } else { vec![0.0; new.len() * 2] };
            }
        }
    }
    for d in &mut doc.ext.rigx.drives {
        for b in &mut d.binds {
            if b.prop == crate::gfx::rig2d::rig::drive::Prop::Ffd(e) {
                for pt in &mut b.pts {
                    pt.v = if pt.v.len() == n_old * 2 { carry(&map, &pt.v, 2) } else { vec![0.0; new.len() * 2] };
                }
            }
        }
    }
    true
}

/// Takes the source file's new canvas size. Positions are measured from the canvas centre, so what has no parent moves
/// by half the difference to stay on the same pixels.
fn recentre(doc: &mut Doc, width: u32, height: u32) {
    let by = [(doc.width as f32 - width as f32) / 2.0, (height as f32 - doc.height as f32) / 2.0];
    (doc.width, doc.height) = (width, height);
    if by == [0.0, 0.0] {
        return;
    }
    let roots: Vec<Id> = doc.roots.iter().copied().filter(|i| !doc.ext.scene.attach.contains_key(i)).collect();
    let bones: Vec<u32> = doc.bones.iter().filter(|b| b.parent.is_none()).map(|b| b.id).collect();
    for &i in &roots {
        doc.nodes[i].xf.x += by[0];
        doc.nodes[i].xf.y += by[1];
    }
    for b in doc.bones.iter_mut().filter(|b| b.parent.is_none()) {
        b.x += by[0];
        b.y += by[1];
    }
    // Masks and bends are drawn on the canvas itself, and a following mask's reference place moves with its owner.
    let moved = |p: &mut V2| *p = [p[0] + by[0], p[1] + by[1]];
    for m in &mut doc.ext.masks {
        match &mut m.shape {
            Shape::Polygon(p) => p.iter_mut().for_each(moved),
            Shape::Ellipse { c, .. } => moved(c),
            Shape::Brush { strokes, .. } => strokes.iter_mut().flatten().for_each(moved),
        }
        if m.follow != Follow::None {
            m.follow_ref[4] += by[0];
            m.follow_ref[5] += by[1];
        }
    }
    for b in &mut doc.ext.bends {
        moved(&mut b.origin);
        b.path.iter_mut().for_each(moved);
    }
    for a in &mut doc.anims {
        for (id, t) in &mut a.nodes {
            if roots.contains(id) {
                super::docops::shift_position(t, by);
            }
        }
        for (id, t) in &mut a.bones {
            if bones.contains(id) {
                super::docops::shift_position(t, by);
            }
        }
    }
}

impl Rig2d {
    pub(super) fn sync_tick(&mut self, ctx: &egui::Context) {
        if self.doc.as_ref().is_some_and(|d| !d.ext.rigx.switches.is_empty()) && self.doc.as_mut().is_some_and(|d| d.sync_switches()) {
            bump_rev();
            self.dirty = true;
            self.refresh_pose();
            self.commit();
        }
        if let Some(rx) = &self.qa.sync.pick_rx {
            match rx.try_recv() {
                Ok(p) => {
                    self.qa.sync.pick_rx = None;
                    if let Some(p) = p {
                        self.link_source_file(p);
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => self.qa.sync.pick_rx = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let src = self.doc.as_ref().and_then(|d| d.ext.source.clone());
        match &src {
            Some(s) => {
                if self.qa.sync.watch.as_ref().is_none_or(|w| w.path != s.path) {
                    self.qa.sync.watch = Some(spawn_watch(ctx, s, self.opts));
                }
            }
            None => self.qa.sync.watch = None,
        }
        if self.loading.is_some() || self.drag.is_some() {
            return;
        }
        let Some(w) = &self.qa.sync.watch else { return };
        match w.rx.try_recv() {
            Ok((m, Ok(imp))) => {
                self.qa.sync.busy = false;
                self.apply_sync(imp, m);
            }
            Ok((m, Err(e))) => {
                self.qa.sync.busy = false;
                if let Some(s) = self.doc.as_mut().and_then(|d| d.ext.source.as_mut()) {
                    s.mtime = m;
                }
                self.status = format!("The source file changed but could not be read: {e}");
            }
            Err(_) => {}
        }
    }
    pub(super) fn link_source_file(&mut self, path: PathBuf) {
        if !syncable(&path) {
            self.status = "Only layered files can be linked: .clip, .psd or .psb".into();
            return;
        }
        let Some(doc) = self.doc.as_mut() else { return };
        let p = canon(&path);
        let same = doc.ext.source.as_ref().is_some_and(|s| s.path == p.to_string_lossy());
        doc.ext.source = Some(Source { path: p.to_string_lossy().into(), mtime: 0, first: !same });
        if !same {
            doc.ext.src_keys = keys(doc).into_iter().collect();
            doc.ext.src_skip.clear();
        }
        self.commit();
        self.qa.sync.watch = None;
        self.qa.sync.busy = true;
        self.status = format!(
            "Linked to {}: reading it now; from now on saving it updates the rig",
            p.file_name().unwrap_or_default().to_string_lossy()
        );
    }
    pub(super) fn unlink_source(&mut self) {
        if let Some(d) = self.doc.as_mut() {
            d.ext.source = None;
            d.ext.src_keys.clear();
            d.ext.src_skip.clear();
        }
        self.qa.sync.watch = None;
        self.commit();
        self.status = "Source file unlinked: the rig no longer follows it".into();
    }
    pub(super) fn source_ui(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("Live source file").small().color(crate::theme::TEXT_MUTED));
        let Some(doc) = &self.doc else {
            crate::theme::note(ui, crate::theme::Tone::Gold, "Open a .clip or .psd: Kiln follows it while you paint");
            return;
        };
        match doc.ext.source.clone() {
            Some(s) => {
                let name = Path::new(&s.path).file_name().map_or(s.path.clone(), |n| n.to_string_lossy().to_string());
                ui.label(format!("Following {name}")).on_hover_text(&s.path);
                let missing = !Path::new(&s.path).exists();
                ui.label(
                    egui::RichText::new(if missing {
                        "The file is missing: link it again"
                    } else if self.qa.sync.busy {
                        "Reading…"
                    } else {
                        "Saving it in your painting app updates the layers here (bones, weights and keys stay)"
                    })
                    .small()
                    .color(if missing { crate::theme::ACCENT } else { crate::theme::TEXT_MUTED }),
                );
                ui.horizontal(|ui| {
                    if crate::theme::btn(ui, "Change…").clicked() {
                        self.pick_source(ui.ctx());
                    }
                    if crate::theme::btn(ui, "Unlink").on_hover_text("Stop following the file").clicked() {
                        self.unlink_source();
                    }
                });
            }
            None => {
                if crate::theme::btn_any(ui, "Link source file…")
                    .on_hover_text("Pick the .clip / .psd this rig was made from: its layers update whenever you save it")
                    .clicked()
                {
                    self.pick_source(ui.ctx());
                }
            }
        }
    }
    fn pick_source(&mut self, ctx: &egui::Context) {
        if self.qa.sync.pick_rx.is_none() {
            self.qa.sync.pick_rx = Some(crate::modules::dialog_thread(ctx, || {
                crate::ui::files::Dialog::new().add_filter("Layered images", &["clip", "psd", "psb"]).pick_file()
            }));
        }
    }

    fn apply_sync(&mut self, imp: ImpDoc, m: u64) {
        let fresh = Doc::from_import(&self.gpu, imp);
        let fkeys = keys(&fresh);
        let fpos: Vec<[f32; 2]> = (0..fresh.nodes.len()).map(|i| rest_pos(&fresh, i)).collect();
        let fparent: Vec<Option<Id>> = fresh.nodes.iter().map(|n| n.parent).collect();
        let fgroups = fresh.ext.groups.clone();
        let froots = fresh.roots.clone();
        let fchildren: Vec<Vec<Id>> = (0..fresh.nodes.len()).map(|i| fresh.children(i).to_vec()).collect();
        let fnames: Vec<(String, bool)> = fresh.nodes.iter().map(|n| (n.name.clone(), matches!(n.kind, Kind::Group { .. }))).collect();
        let mut fnodes: Vec<Option<Node>> = fresh.nodes.into_iter().map(Some).collect();
        let g = &self.gpu;
        let Some(doc) = self.doc.as_mut() else { return };
        let first = doc.ext.source.as_ref().is_some_and(|s| s.first);
        if doc.ext.src_keys.is_empty() {
            doc.ext.src_keys = keys(doc).into_iter().collect();
        }
        let by_key: HashMap<String, Id> =
            doc.ext.src_keys.iter().filter(|(i, _)| **i < doc.nodes.len()).map(|(i, k)| (k.clone(), *i)).collect();
        let is_group = |d: &Doc, i: Id| matches!(d.nodes[i].kind, Kind::Group { .. });
        let mut map: HashMap<Id, Id> = HashMap::new();
        let mut skip: HashSet<Id> = HashSet::new();
        let (mut updated, mut added, mut ignored) = (0usize, 0usize, 0usize);
        for (f, k) in &fkeys {
            let Some(&e) = by_key.get(k) else { continue };
            if is_group(doc, e) != fnames[*f].1 {
                continue;
            }
            map.insert(*f, e);
            if !doc.is_live(e) {
                skip.insert(*f);
            }
        }
        {
            let used: HashSet<Id> = map.values().copied().collect();
            let mut pool: HashMap<(String, bool), std::collections::VecDeque<Id>> = HashMap::new();
            for (i, _) in keys(doc) {
                if !used.contains(&i) && doc.is_live(i) && !doc.fx.is_effect(i) {
                    pool.entry((doc.nodes[i].name.clone(), is_group(doc, i))).or_default().push_back(i);
                }
            }
            for (f, k) in &fkeys {
                // A layer that was left out or deleted here must not take the place of another with its name.
                if map.contains_key(f) || doc.ext.src_skip.contains(k) {
                    continue;
                }
                if let Some(e) = pool.get_mut(&fnames[*f]).and_then(|q| q.pop_front()) {
                    map.insert(*f, e);
                }
            }
        }
        for (f, k) in &fkeys {
            if let Some(&e) = map.get(f) {
                doc.ext.src_keys.insert(e, k.clone());
            }
        }
        recentre(doc, fresh.width, fresh.height);
        let mut refit = 0usize;
        for (&f, &e) in &map {
            if skip.contains(&f) {
                continue;
            }
            let Some(Node { kind: Kind::Layer(fl), .. }) = fnodes[f].take() else { continue };
            let clip = fl.clip.and_then(|c| map.get(&c).copied());
            if refresh_layer(doc, g, e, fl, clip) {
                refit += 1;
            }
            updated += 1;
        }
        for (f, k) in &fkeys {
            if map.contains_key(f) {
                continue;
            }
            if first || doc.ext.src_skip.contains(k) {
                if doc.ext.src_skip.insert(k.clone()) && !fnames[*f].1 {
                    ignored += 1;
                }
                continue;
            }
            let Some(mut n) = fnodes[*f].take() else { continue };
            let parent = fparent[*f].and_then(|p| map.get(&p).copied());
            if fparent[*f].is_some() && parent.is_none() {
                continue;
            }
            if parent.is_some_and(|p| !doc.is_live(p)) {
                continue;
            }
            let pp = parent.map_or([0.0; 2], |p| rest_pos(doc, p));
            n.xf.x = fpos[*f][0] - pp[0];
            n.xf.y = fpos[*f][1] - pp[1];
            n.parent = parent;
            let id = doc.nodes.len();
            match &mut n.kind {
                Kind::Group { children } => {
                    children.clear();
                    if let Some(gp) = fgroups.get(f) {
                        doc.ext.groups.insert(id, *gp);
                    }
                }
                Kind::Layer(l) => {
                    l.clip = l.clip.and_then(|c| map.get(&c).copied());
                    added += 1;
                }
            }
            doc.nodes.push(n);
            map.insert(*f, id);
            doc.ext.src_keys.insert(id, k.clone());
            let sibs: &[Id] = match fparent[*f] {
                Some(p) => &fchildren[p],
                None => &froots,
            };
            let below = sibs.iter().position(|x| x == f).and_then(|i| sibs[..i].iter().rev().find_map(|s| map.get(s).copied()));
            let list = match parent {
                Some(p) => match &mut doc.nodes[p].kind {
                    Kind::Group { children } => children,
                    _ => continue,
                },
                None => &mut doc.roots,
            };
            let at = below.and_then(|b| list.iter().position(|x| *x == b)).map_or(0, |i| i + 1);
            list.insert(at.min(list.len()), id);
        }
        if let Some(s) = doc.ext.source.as_mut() {
            s.mtime = m;
            s.first = false;
        }
        let mut msg = format!("Synced with the source file: {updated} layer(s) updated, {added} new");
        if refit > 0 {
            msg += &crate::pl(format!(", {refit} mesh(es) refitted to the new shape (weights and deform keys carried over)"));
        }
        if ignored > 0 {
            msg += &crate::pl(format!(" · left out {ignored} layer(s) of the file (not in this rig)"));
        }
        self.status = msg;
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
        self.commit();
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/rig/tabs/rig2d/sync/tests.rs"]
mod tests;
