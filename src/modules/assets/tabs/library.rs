use crate::gpu::Gpu;
use crate::modules::*;
use crate::texgen::{
    AnimDraw, Lab, LabTex,
    anim::{self, EFFECTS, Graph, QuickOpts},
};
#[allow(unused_imports)]
use eframe::egui_wgpu;
use egui::{Align2, Color32, FontId, Rect, RichText, Sense, Stroke, StrokeKind, pos2, vec2};
#[allow(unused_imports)]
use std::{any::Any, collections::HashMap, path::Path, sync::Arc, sync::Mutex};
use std::{
    collections::HashSet,
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

pub(crate) mod export;
mod insight;
pub(crate) mod items;
mod thumbs;
use crate::project::assets::{Kind, Provided, nav, provide, provided_gen, provided_snapshot};
use export::*;
use items::*;
use thumbs::*;

pub fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> {
    Box::new(Library::new(gpu, rs))
}

use crate::theme::{CARD, CARD_HOVER, CARD_SEL, DANGER, EMBER_HI, GOLD, INK0, PANEL_BG, WELL};
fn accent() -> Color32 {
    EMBER_HI
}
fn panel_bg() -> Color32 {
    PANEL_BG
}
const MAX_LIVE: usize = 96;
const MAX_SRC: usize = 64;

#[derive(Clone, PartialEq)]
enum Scope {
    Selected,
    All,
    One(Key),
}
struct ExportReq {
    scope: Scope,
    opts: ExportOpts,
}
struct ImportJob {
    rx: mpsc::Receiver<ImportResult>,
    progress: Arc<AtomicUsize>,
    total: Arc<AtomicUsize>,
}
struct ImportResult {
    imgs: Vec<(String, u32, u32, Vec<u8>)>,
    files: Vec<(String, String, Vec<u8>)>,
    skipped: usize,
}
struct Running {
    rx: mpsc::Receiver<Report>,
    progress: Arc<AtomicUsize>,
    total: usize,
    label: String,
}
enum Act {
    Rename(u32, String),
    Duplicate(Vec<Key>),
    Delete(Vec<Key>),
    Quick(Vec<u32>, Option<QuickOpts>),
    RenameFile(u32, String),
}
struct SrcTex {
    rev: u32,
    tex: LabTex,
    used: u64,
}

pub struct Library {
    gpu: Gpu,
    lab: Arc<Lab>,
    atlas: Atlas,
    detail: (LabTex, egui::TextureId),
    items: Vec<Item>,
    index: HashMap<Key, usize>,
    view: Vec<usize>,
    tex_pos: HashMap<u32, usize>,
    filter: Filter,
    counts: [usize; 7],
    anim_count: usize,
    sel: HashSet<Key>,
    focus: Option<Key>,
    anchor: Option<usize>,
    tile: f32,
    animate: bool,
    reps: f32,
    files: Vec<FileAsset>,
    next_file: u32,
    anims: HashMap<u32, Arc<Graph>>,
    sig: u64,
    dirty: bool,
    last_refresh: Instant,
    refreshed: bool,
    time: f32,
    src: HashMap<u32, SrcTex>,
    src_budget: usize,
    live_drawn: usize,
    frame: u64,
    quick: QuickOpts,
    quick_for: Option<u32>,
    rename_buf: (Option<Key>, String),
    acts: Vec<Act>,
    exp: Option<ExportReq>,
    want_send: bool,
    pending_exp: Option<(Scope, ExportOpts)>,
    job: Option<Running>,
    import: Option<ImportJob>,
    confirm: Option<Vec<Key>>,
    status: String,
    last_ms: f32,
    meta: HashMap<String, Meta>,
    folders: Vec<String>,
    new_folder: String,
    tag_buf: String,
    cat_buf: String,
    ren_folder: Option<(String, String)>,
    seen: insight::Seen,
}

impl Library {
    fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Self {
        let d = LabTex::new(gpu, 256, 256);
        let did = rs.renderer.write().register_native_texture(&gpu.device, &d.view, eframe::wgpu::FilterMode::Linear);
        Library {
            gpu: gpu.clone(),
            lab: Lab::global(gpu),
            atlas: Atlas::new(gpu, rs),
            detail: (d, did),
            items: vec![],
            index: HashMap::new(),
            view: vec![],
            tex_pos: HashMap::new(),
            filter: Filter::default(),
            counts: [0; 7],
            anim_count: 0,
            sel: HashSet::new(),
            focus: None,
            anchor: None,
            tile: 112.0,
            animate: true,
            reps: 1.0,
            files: vec![],
            next_file: 1,
            anims: HashMap::new(),
            sig: 0,
            dirty: true,
            last_refresh: Instant::now() - Duration::from_secs(5),
            refreshed: false,
            time: 0.0,
            src: HashMap::new(),
            src_budget: 0,
            live_drawn: 0,
            frame: 0,
            quick: QuickOpts { kind: "scroll".into(), ..Default::default() },
            quick_for: None,
            rename_buf: (None, String::new()),
            acts: vec![],
            exp: None,
            want_send: false,
            pending_exp: None,
            job: None,
            import: None,
            confirm: None,
            status: String::new(),
            last_ms: 0.0,
            meta: HashMap::new(),
            folders: vec![],
            new_folder: String::new(),
            tag_buf: String::new(),
            cat_buf: String::new(),
            ren_folder: None,
            seen: Default::default(),
        }
    }

    fn anim_desc(g: &Graph) -> String {
        match &g.quick {
            Some(q) => q.kind.clone(),
            None => format!("node graph ({} nodes)", g.nodes.len()),
        }
    }
    fn refresh(&mut self, cx: &TabCtx) {
        let t0 = Instant::now();
        let ag = anim::store_all();
        let anim_ids: Vec<(u32, String)> = ag.iter().map(|(id, g)| (*id, Self::anim_desc(g))).collect();
        self.anims = ag.into_iter().map(|(id, g)| (id, Arc::new(g))).collect();
        let scene_h = crate::gfx::scene3d::scene_handle();
        let scene = scene_h.read();
        let Ok(scene) = scene else { return };
        let sig = signature(cx.shared, scene.sgen, &self.files, provided_gen(), &anim_ids);
        if sig == self.sig && !self.dirty {
            return;
        }
        self.sig = sig;
        self.dirty = false;
        let amap: HashMap<u32, String> = anim_ids.into_iter().collect();
        let (_, prov) = provided_snapshot();
        self.items = build_items(cx.shared, &scene, &amap, &self.files, &prov);
        drop(scene);
        apply_meta(&mut self.items, &mut self.meta);
        self.tex_pos = cx.shared.textures.iter().enumerate().map(|(i, t)| (t.id, i)).collect();
        self.index = self.items.iter().enumerate().map(|(i, it)| (it.key, i)).collect();
        let (c, a) = count_by_kind(&self.items, self.filter.starters);
        self.counts = c;
        self.anim_count = a;
        self.sel.retain(|k| self.index.contains_key(k));
        if self.focus.is_some_and(|k| !self.index.contains_key(&k)) {
            self.focus = None;
        }
        self.refilter();
        self.last_ms = t0.elapsed().as_secs_f32() * 1000.0;
    }
    fn refilter(&mut self) {
        self.view = apply(&self.items, &self.filter);
        self.anchor = None;
        let vis: std::collections::HashSet<Key> = self.view.iter().map(|&i| self.items[i].key).collect();
        self.sel.retain(|k| vis.contains(k));
        if self.focus.is_some_and(|k| !vis.contains(&k)) {
            self.focus = None;
        }
    }
    fn tex_at<'a>(&mut self, shared: &'a Shared, id: u32) -> Option<&'a SharedTex> {
        if let Some(t) = self.tex_pos.get(&id).and_then(|&i| shared.textures.get(i)).filter(|t| t.id == id) {
            return Some(t);
        }
        let i = shared.textures.iter().position(|t| t.id == id)?;
        self.tex_pos.insert(id, i);
        shared.textures.get(i)
    }
    fn item(&self, k: Key) -> Option<&Item> {
        self.index.get(&k).map(|&i| &self.items[i])
    }
    fn selected_items(&self) -> Vec<&Item> {
        let mut v: Vec<&Item> = self.sel.iter().filter_map(|k| self.item(*k)).collect();
        v.sort_by_key(|i| i.order);
        v
    }
    fn selected_tex_ids(&self) -> Vec<u32> {
        self.selected_items().iter().filter_map(|i| if let Key::Tex(id) = i.key { Some(id) } else { None }).collect()
    }

    fn src_for(&mut self, shared: &Shared, id: u32) -> bool {
        let (rev, w, h) = match self.tex_at(shared, id) {
            Some(t) => (t.rev, t.w, t.h),
            None => return false,
        };
        if let Some(s) = self.src.get_mut(&id) {
            if s.rev == rev {
                s.used = self.frame;
                return true;
            }
        }
        if self.src_budget == 0 {
            return false;
        }
        self.src_budget -= 1;
        let t = self.tex_at(shared, id).unwrap();
        let tex = if w.max(h) > 512 {
            let s = 512.0 / w.max(h) as f32;
            let (dw, dh) = (((w as f32 * s) as u32).max(1), ((h as f32 * s) as u32).max(1));
            LabTex::from_rgba(&self.gpu, dw, dh, &box_scale(&t.rgba, w, h, dw, dh))
        } else {
            LabTex::from_rgba(&self.gpu, w, h, &t.rgba)
        };
        if self.src.len() >= MAX_SRC {
            if let Some(old) = self.src.iter().min_by_key(|(_, s)| s.used).map(|(k, _)| *k) {
                self.src.remove(&old);
            }
        }
        self.src.insert(id, SrcTex { rev, tex, used: self.frame });
        true
    }

    fn paint_thumb(&mut self, p: &egui::Painter, rect: Rect, idx: usize, shared: &Shared) {
        let it = &self.items[idx];
        let (kind, tex, rev, animated, key) = (it.kind, it.tex, it.rev, it.animated, it.key);
        let mut slot: Option<usize> = None;
        if let Some(tid) = tex {
            if animated && self.animate && self.live_drawn < MAX_LIVE && self.src_for(shared, tid) {
                let g = self.anims.get(&tid).cloned();
                let trev = self.src[&tid].rev as u64;
                if let Some(s) = self.atlas.live_slot((3, tid, trev)) {
                    self.live_drawn += 1;
                    self.lab.draw_anim(
                        &self.src[&tid].tex,
                        &self.atlas.tex.view,
                        &AnimDraw { rect: Atlas::pixel_rect(s), reps: 1.0, t: self.time, layout: 0, rot: 0.0, raw: false, load: true },
                        g.as_deref(),
                    );
                    slot = Some(s);
                }
            }
            if slot.is_none() {
                slot = self.atlas.get((0, tid, rev as u64), || match shared.textures.iter().find(|t| t.id == tid) {
                    Some(t) => Job::Tex { rgba: t.rgba.clone(), w: t.w, h: t.h },
                    None => Job::Flat([0.2, 0.2, 0.2]),
                });
            }
        } else if kind == Kind::Material {
            let c = self.items[idx].color;
            let h = (c[0] * 255.0) as u64 * 65536 + (c[1] * 255.0) as u64 * 256 + (c[2] * 255.0) as u64;
            slot = self.atlas.get((1, 0, h), || Job::Flat(c));
        } else if kind == Kind::Model {
            if let Some(parts) = self.items[idx].parts.clone() {
                let r = rev as u64;
                let id = if let Key::Model(i) = key { i } else { 0 };
                slot = self.atlas.get((2, id, r), || Job::Model(parts));
            }
        } else {
            glyph(p, rect, kind);
            return;
        }
        match slot {
            Some(s) => {
                p.image(self.atlas.id, rect, Atlas::uv(s), Color32::WHITE);
            }
            None => {
                p.rect_filled(rect, 2.0, WELL);
            }
        }
    }

    fn import_paths(&mut self, paths: Vec<std::path::PathBuf>, _cx: &mut TabCtx) -> bool {
        use rayon::prelude::*;
        if self.import.is_some() {
            notify(Level::Warn, "An import is already running");
            return false;
        }
        let (tx, rx) = mpsc::channel();
        let progress = Arc::new(AtomicUsize::new(0));
        let total = Arc::new(AtomicUsize::new(0));
        let (pr, tot) = (progress.clone(), total.clone());
        std::thread::spawn(move || {
            fn walk(p: &std::path::Path, out: &mut Vec<std::path::PathBuf>, depth: u32, from_dir: bool) {
                if p.is_dir() {
                    if depth < 12 {
                        if let Ok(rd) = std::fs::read_dir(p) {
                            let mut v: Vec<_> = rd.flatten().map(|e| e.path()).collect();
                            v.sort();
                            for c in v {
                                walk(&c, out, depth + 1, true);
                            }
                        }
                    }
                } else if p.is_file() {
                    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
                    if !from_dir
                        || crate::imgfmt::is_ext(&ext)
                        || matches!(classify(&ext), Some(Kind::Audio | Kind::Model | Kind::Shader | Kind::Dialogue))
                    {
                        out.push(p.to_path_buf());
                    }
                }
            }
            let mut all = vec![];
            for p in &paths {
                walk(p, &mut all, 0, false);
            }
            tot.store(all.len(), Ordering::Relaxed);
            let ext = |p: &std::path::Path| p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            let stem = |p: &std::path::Path| p.file_stem().and_then(|e| e.to_str()).unwrap_or("asset").to_string();
            let (imgs, others): (Vec<_>, Vec<_>) = all.into_iter().partition(|p| is_image_ext(&ext(p)));
            let decoded: Vec<Option<(String, u32, u32, Vec<u8>)>> = imgs
                .par_iter()
                .map(|p| {
                    let r = std::fs::read(p).ok().and_then(|b| crate::imgfmt::decode_rgba(&b)).map(|(w, h, px)| (stem(p), w, h, px));
                    pr.fetch_add(1, Ordering::Relaxed);
                    r
                })
                .collect();
            let mut res = ImportResult { imgs: vec![], files: vec![], skipped: 0 };
            for d in decoded {
                match d {
                    Some(d) => res.imgs.push(d),
                    None => res.skipped += 1,
                }
            }
            for p in others {
                match std::fs::read(&p) {
                    Ok(b) => res.files.push((stem(&p), ext(&p), b)),
                    Err(_) => res.skipped += 1,
                }
                pr.fetch_add(1, Ordering::Relaxed);
            }
            let _ = tx.send(res);
        });
        self.import = Some(ImportJob { rx, progress, total });
        true
    }
    fn poll_import(&mut self, cx: &mut TabCtx) {
        let Some(j) = &self.import else { return };
        let res = match j.rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                notify(Level::Error, "The import stopped unexpectedly. Try again, and try fewer files at once");
                self.import = None;
                return;
            }
        };
        self.import = None;
        let (ni, nf) = (res.imgs.len(), res.files.len());
        for d in res.imgs {
            let id = cx.shared.add_texture(&d.0, d.1, d.2, d.3);
            if self.focus.is_none() {
                self.focus = Some(Key::Tex(id));
            }
        }
        for (name, ext, b) in res.files {
            let id = self.next_file;
            self.next_file += 1;
            self.files.push(FileAsset { id, name, ext, bytes: Arc::new(b) });
        }
        self.dirty = true;
        notify(
            if ni + nf == 0 || res.skipped > 0 { Level::Warn } else { Level::Success },
            crate::pl(format!(
                "Imported {ni} image(s) and {nf} other file(s){}",
                if res.skipped > 0 { format!("; {} could not be read", res.skipped) } else { String::new() }
            )),
        );
    }

    pub fn keep_export(
        &mut self,
        name: &str,
        ext: &str,
        bytes: Vec<u8>,
        replaces: Option<u32>,
        shared: &mut crate::modules::Shared,
    ) -> u32 {
        self.dirty = true;
        if matches!(ext, "png" | "jpg" | "jpeg" | "webp" | "bmp" | "tga")
            && let Some((w, h, px)) = crate::imgfmt::decode_rgba(&bytes)
        {
            if let Some(id) = replaces.filter(|id| shared.texture(*id).is_some()) {
                shared.update_texture(id, w, h, px);
                return id;
            }
            return shared.add_texture(name, w, h, px);
        }
        if let Some(f) = self.files.iter_mut().find(|f| Some(f.id) == replaces && f.ext == ext) {
            f.bytes = Arc::new(bytes);
            return f.id;
        }
        let taken = |n: &str| self.files.iter().any(|f| f.ext == ext && f.name == n);
        let mut free = name.to_string();
        let mut i = 2;
        while taken(&free) {
            free = format!("{name}_{i}");
            i += 1;
        }
        let id = self.next_file;
        self.next_file += 1;
        self.files.push(FileAsset { id, name: free, ext: ext.to_string(), bytes: Arc::new(bytes) });
        id
    }

    fn apply_acts(&mut self, cx: &mut TabCtx) {
        for a in std::mem::take(&mut self.acts) {
            match a {
                Act::Rename(id, n) => {
                    if !n.trim().is_empty() {
                        cx.shared.rename_texture(id, n.trim());
                    }
                }
                Act::RenameFile(id, n) => {
                    if let Some(f) = self.files.iter_mut().find(|f| f.id == id) {
                        if !n.trim().is_empty() {
                            f.name = n.trim().to_string();
                        }
                    }
                }
                Act::Duplicate(keys) => {
                    let mut last = None;
                    for k in keys {
                        if let Key::Tex(id) = k {
                            if let Some(t) = cx.shared.texture(id).cloned() {
                                let n = cx.shared.add_texture(&format!("{}_copy", t.name), t.w, t.h, (*t.rgba).clone());
                                if let Some(g) = anim::store_get(id) {
                                    anim::store_set(n, Some(g));
                                }
                                last = Some(Key::Tex(n));
                            }
                        }
                    }
                    if let Some(k) = last {
                        self.focus = Some(k);
                        self.sel = [k].into();
                    }
                    self.status = "Duplicated.".into();
                }
                Act::Delete(keys) => {
                    let mut n = 0;
                    for k in keys {
                        match k {
                            Key::Tex(id) => {
                                cx.shared.remove_texture(id);
                                anim::store_set(id, None);
                                n += 1;
                            }
                            Key::File(id) => {
                                self.files.retain(|f| f.id != id);
                                n += 1;
                            }
                            _ => {}
                        }
                    }
                    self.sel.clear();
                    self.focus = None;
                    self.status = crate::pl(format!("Deleted {n} asset(s)."));
                    self.src.clear();
                }
                Act::Quick(ids, q) => {
                    for id in ids {
                        anim::store_set(id, q.as_ref().and_then(anim::build_quick));
                    }
                }
            }
            self.dirty = true;
        }
    }

    fn start_export(&mut self, scope: Scope, opts: ExportOpts, _cx: &TabCtx) {
        self.pending_exp = Some((scope, opts));
        crate::ui::files::export_folder("lib_export", || crate::ui::files::Dialog::new().set_title("Export into folder"));
    }
    fn poll_dialogs(&mut self, cx: &mut TabCtx) {
        if let Some(dir) = crate::ui::files::take("lib_export") {
            if let Some((s, o)) = self.pending_exp.take() {
                self.export_into(s, o, dir, cx);
            }
        }
        if let Some(ps) = crate::ui::files::take_many("lib_import") {
            self.import_paths(ps, cx);
        }
    }
    fn export_into(&mut self, scope: Scope, mut opts: ExportOpts, dir: std::path::PathBuf, cx: &TabCtx) {
        if opts.res.trim().is_empty() {
            opts.res = crate::export::res_path(&dir);
        }
        {
            let r = opts.res.trim().trim_end_matches('/').to_string();
            opts.res = if r == "res:" { "res:/".into() } else { r };
        }
        let items: Vec<Item> = match &scope {
            Scope::All => self.items.iter().filter(|i| self.filter.starters || !i.starter).cloned().collect(),
            Scope::Selected => self.selected_items().into_iter().cloned().collect(),
            Scope::One(k) => self.item(*k).cloned().into_iter().collect(),
        };
        let items: Vec<Item> = if crate::ui::files::game_project().is_some_and(|g| dir.starts_with(&g)) {
            items.into_iter().filter(|i| i.prov.as_ref().is_none_or(|p| p.source != "brushes")).collect()
        } else {
            items
        };
        if items.is_empty() && !(scope == Scope::All && opts.level) {
            self.status = "Nothing to export.".into();
            return;
        }
        let scene_h = crate::gfx::scene3d::scene_handle();
        let Ok(scene) = scene_h.read() else { return };
        let mut plan = Plan::new(cx.shared, &scene, &self.anims, opts.clone());
        drop(scene);
        for it in &items {
            plan.add_item(it, &self.files);
        }
        if scope == Scope::All && opts.level {
            plan.add_level();
        }
        let total = plan.len();
        let progress = Arc::new(AtomicUsize::new(0));
        let (tx, rx) = mpsc::channel();
        let gpu = self.gpu.clone();
        let pr = progress.clone();
        let label = crate::pl(format!("{} asset(s) -> {}", items.len(), dir.display()));
        std::thread::spawn(move || {
            let r = run(&plan, &dir, &gpu, &pr);
            let _ = tx.send(r);
        });
        self.job = Some(Running { rx, progress, total, label });
    }
    fn poll_job(&mut self) {
        let Some(j) = &self.job else { return };
        match j.rx.try_recv() {
            Ok(r) => {
                self.status = if r.errors.is_empty() {
                    crate::pl(format!("Exported {} file(s) to {}", r.files, r.dir.display()))
                } else {
                    crate::pl(format!(
                        "Exported {} file(s) to {} with {} error(s): {}",
                        r.files,
                        r.dir.display(),
                        r.errors.len(),
                        r.errors[0]
                    ))
                };
                self.job = None;
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.status = "Export failed: the export worker stopped unexpectedly".into();
                self.job = None;
            }
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }

    fn select_click(&mut self, vi: usize, key: Key, m: egui::Modifiers) {
        if m.shift {
            if let Some(a) = self.anchor {
                let (lo, hi) = (a.min(vi), a.max(vi));
                for i in lo..=hi {
                    if let Some(&ix) = self.view.get(i) {
                        self.sel.insert(self.items[ix].key);
                    }
                }
                self.focus = Some(key);
                return;
            }
        }
        if m.command || m.ctrl {
            if !self.sel.remove(&key) {
                self.sel.insert(key);
            }
        } else {
            self.sel.clear();
            self.sel.insert(key);
        }
        self.focus = Some(key);
        self.anchor = Some(vi);
    }

    fn left_panel(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let total = self.items.iter().filter(|i| self.filter.starters || !i.starter).count();
            crate::theme::section(ui, "Library");
            let mut set_kind = |s: &mut Self, k: Option<Kind>, label: String| {
                ui.horizontal(|ui| {
                    let (dot, _) = ui.allocate_exact_size(vec2(8.0, 18.0), Sense::hover());
                    ui.painter().circle_filled(dot.center(), 4.0, k.map_or(crate::theme::BONE3, insight::colour_of));
                    if ui.selectable_label(s.filter.kind == k, label).clicked() {
                        s.filter.kind = k;
                        s.refilter();
                    }
                });
            };
            set_kind(self, None, format!("Everything  ({total})"));
            for k in Kind::ALL {
                let n = self.counts[k.idx()];
                if n > 0 || self.filter.kind == Some(k) {
                    set_kind(self, Some(k), format!("{}  ({n})", k.label()));
                }
            }
            if ui.checkbox(&mut self.filter.anim_only, format!("Animated only ({})", self.anim_count)).changed() {
                self.refilter();
            }
            let built_in = self.items.iter().filter(|i| i.starter).count();
            if built_in > 0
                && ui
                    .checkbox(&mut self.filter.starters, format!("Starter items ({built_in})"))
                    .on_hover_text("The samples modules open with. Change one and it counts as yours")
                    .changed()
            {
                let (c, a) = count_by_kind(&self.items, self.filter.starters);
                self.counts = c;
                self.anim_count = a;
                self.refilter();
            }
            self.organiser(ui);
            ui.add_space(6.0);
            let line = if crate::theme::dev() {
                format!(
                    "{} items, {} shown | {} thumbs cached, {} pending | refresh {:.2} ms",
                    total,
                    self.view.len(),
                    self.atlas.cached(),
                    self.atlas.pending(),
                    self.last_ms
                )
            } else {
                String::new()
            };
            if !line.is_empty() {
                ui.label(RichText::new(line).small().color(Color32::GRAY));
            }
        });
    }

    fn bar(&mut self, ui: &mut egui::Ui) {
        let n = self.sel.len();
        let shown = self.view.len();
        let title = self.filter.kind.map_or("Everything", |k| k.label());
        let deletable: Vec<Key> =
            self.selected_items().iter().filter(|i| matches!(i.key, Key::Tex(_) | Key::File(_))).map(|i| i.key).collect();
        let mut animate = self.animate;
        let mut refilter = false;
        let mut acts: Vec<&'static str> = vec![];
        let (filter, tile) = (&mut self.filter, &mut self.tile);
        crate::theme::top_bar(
            ui,
            "library",
            |ui| {
                if ui.add(egui::TextEdit::singleline(&mut filter.q).hint_text("Search…").desired_width(180.0)).changed() {
                    refilter = true;
                }
                ui.add_space(6.0);
                ui.label(RichText::new(title).strong().size(crate::theme::text::BODY));
                ui.label(RichText::new(format!("{shown} shown")).color(crate::theme::BONE3));
                ui.separator();
                let cur = filter.sort;
                egui::ComboBox::from_id_salt("lib_sort").width(110.0).selected_text(format!("Sort: {cur:?}")).show_ui(ui, |ui| {
                    for s in [Sort::Name, Sort::Kind, Sort::Size, Sort::Newest] {
                        if ui.selectable_value(&mut filter.sort, s, format!("{s:?}")).clicked() {
                            refilter = true;
                        }
                    }
                });
                ui.label(RichText::new("Size").color(crate::theme::BONE3));
                ui.add(crate::theme::slider(tile, 64.0..=192.0).show_value(false)).on_hover_text("Thumbnail size");
            },
            |ui| {
                let (label, tip) = if n > 0 {
                    (
                        format!("Export {n} selected"),
                        "Export the selected assets into a folder, ready for your engine. Formats and options next",
                    )
                } else {
                    (
                        "Export all".to_string(),
                        "Export the whole project into a folder, ready for your engine. Select assets first to export only those",
                    )
                };
                if crate::theme::primary_button(ui, "export", &label, tip).clicked() {
                    acts.push(if n > 0 { "exp_sel" } else { "exp_all" });
                }
                if crate::ui::files::game_project().is_some()
                    && crate::theme::quiet_button(
                        ui,
                        "Send to game",
                        "Copy every asset from every module into the open game (assets/kiln), ready to use: no dialogs",
                    )
                    .clicked()
                {
                    acts.push("send_game");
                }
                crate::theme::more_menu(ui, "More", |ui| {
                    if ui.add_enabled(shown > 0, egui::Button::new("Select all shown")).on_disabled_hover_text("Nothing is shown").clicked()
                    {
                        acts.push("all");
                        ui.close();
                    }
                    if ui.add_enabled(n > 0, egui::Button::new("Deselect")).on_disabled_hover_text("Nothing is picked").clicked() {
                        acts.push("none");
                        ui.close();
                    }
                    if ui
                        .add_enabled(!deletable.is_empty(), egui::Button::new(RichText::new("Delete selected…").color(DANGER)))
                        .on_disabled_hover_text("Pick textures or imported files. Other items are deleted where they were made")
                        .on_hover_text("Textures and imported files (Del)")
                        .clicked()
                    {
                        acts.push("delete");
                        ui.close();
                    }
                    ui.separator();
                    if ui
                        .button("Import a folder (with sub-folders)…")
                        .on_hover_text(
                            "Imports every supported file (images, audio, models, shaders, dialogues) in the folder and its sub-folders",
                        )
                        .clicked()
                    {
                        acts.push("import_dir");
                        ui.close();
                    }
                    if crate::theme::btn(ui, "Export the whole project…").clicked() {
                        acts.push("exp_all");
                        ui.close();
                    }
                    ui.separator();
                    crate::forge_ui::toggle(ui, &mut animate, "Live animated thumbnails", "");
                    ui.separator();
                    ui.menu_button("Make something new", |ui| {
                        for (t, l, tip) in insight::MADE_HERE {
                            if crate::theme::btn_any(ui, l).on_hover_text(tip).clicked() {
                                nav(t);
                                ui.close();
                            }
                        }
                    });
                });
                if crate::theme::quiet_button(
                    ui,
                    "Import…",
                    "Add images, sounds, models, shaders or dialogues (or drop files on the window)",
                )
                .clicked()
                {
                    acts.push("import");
                }
            },
        );
        self.animate = animate;
        if refilter {
            self.refilter();
        }
        for a in acts {
            match a {
                "exp_sel" => self.exp = Some(ExportReq { scope: Scope::Selected, opts: ExportOpts::default() }),
                "exp_all" => self.exp = Some(ExportReq { scope: Scope::All, opts: ExportOpts::default() }),
                "send_game" => self.want_send = true,
                "all" => {
                    for &i in &self.view {
                        self.sel.insert(self.items[i].key);
                    }
                }
                "none" => self.sel.clear(),
                "delete" => self.confirm = Some(deletable.clone()),
                "import" => crate::ui::files::pick_many("lib_import", || crate::ui::files::Dialog::new().set_title("Import assets")),
                "import_dir" => crate::ui::files::pick_folder("lib_import", || {
                    crate::ui::files::Dialog::new().set_title("Import every supported file in this folder")
                }),
                _ => {}
            }
        }
    }

    fn grid(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        if self.view.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(
                    RichText::new(if self.items.iter().all(|i| i.starter && !self.filter.starters) {
                        "Your library is empty.\nGenerate textures, build models or drop files here."
                    } else {
                        "Nothing matches the filter."
                    })
                    .size(crate::theme::text::BODY)
                    .color(crate::theme::BONE2),
                );
            });
            return;
        }
        let gap = 8.0;
        let card_w = self.tile + 10.0;
        let card_h = self.tile + 38.0;
        let cols = (((ui.available_width() - 6.0 + gap) / (card_w + gap)).floor() as usize).max(1);
        let rows = self.view.len().div_ceil(cols);
        self.live_drawn = 0;
        self.src_budget = 4;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, card_h, rows, |ui, range| {
            ui.spacing_mut().item_spacing = vec2(gap, gap);
            for r in range {
                ui.horizontal(|ui| {
                    for c in 0..cols {
                        let vi = r * cols + c;
                        if vi >= self.view.len() {
                            break;
                        }
                        self.card(ui, vi, card_w, card_h, cx.shared);
                    }
                });
            }
        });
    }

    fn card(&mut self, ui: &mut egui::Ui, vi: usize, w: f32, h: f32, shared: &Shared) {
        let idx = self.view[vi];
        let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click_and_drag());
        if resp.drag_started() {
            let k = self.items[idx].key;
            let keys: Vec<Key> = if self.sel.contains(&k) { self.sel.iter().copied().collect() } else { vec![k] };
            resp.dnd_set_drag_payload(keys);
        }
        let (key, kind, animated) = {
            let it = &self.items[idx];
            (it.key, it.kind, it.animated)
        };
        let p = ui.painter_at(rect);
        let sel = self.sel.contains(&key);
        let hov = resp.hovered();
        p.rect_filled(
            rect,
            4.0,
            if sel {
                CARD_SEL
            } else if hov {
                CARD_HOVER
            } else {
                CARD
            },
        );
        let tr = Rect::from_min_size(rect.min + vec2(5.0, 5.0), vec2(self.tile, self.tile));
        self.paint_thumb(&p, tr, idx, shared);
        let it = &self.items[idx];
        let tint = insight::colour_of(it.kind);
        p.rect_filled(Rect::from_min_size(pos2(rect.left(), rect.top() + 6.0), vec2(3.0, rect.height() - 12.0)), 1.5, tint);
        let badge = Rect::from_min_size(pos2(tr.left() + 2.0, tr.bottom() - 15.0), vec2(30.0, 13.0));
        p.rect_filled(badge, 3.0, Color32::from_black_alpha(170));
        p.rect_filled(Rect::from_min_size(badge.min, vec2(3.0, badge.height())), 1.0, tint);
        let tag = it.kind.tag();
        p.text(
            tr.left_bottom() + vec2(3.0, -2.0),
            Align2::LEFT_BOTTOM,
            tag,
            FontId::proportional(crate::theme::text::SMALL),
            Color32::from_rgba_unmultiplied(255, 220, 140, 220),
        );
        if animated {
            p.text(tr.right_top() + vec2(-3.0, 2.0), Align2::RIGHT_TOP, "ANIM", FontId::proportional(crate::theme::text::SMALL), accent());
        }
        p.text(
            pos2(rect.min.x + 6.0, tr.bottom() + 4.0),
            Align2::LEFT_TOP,
            &it.name,
            FontId::proportional(crate::theme::text::BODY),
            Color32::from_rgb(235, 225, 205),
        );
        p.text(
            pos2(rect.min.x + 6.0, tr.bottom() + 19.0),
            Align2::LEFT_TOP,
            crate::theme::elide(&p, &it.sub, &FontId::proportional(crate::theme::text::SMALL), rect.width() - 12.0, false),
            FontId::proportional(crate::theme::text::SMALL),
            Color32::GRAY,
        );
        if !it.origin.is_empty() {
            p.text(
                tr.right_bottom() + vec2(-3.0, -2.0),
                Align2::RIGHT_BOTTOM,
                crate::modules::origin_label(&it.origin),
                FontId::proportional(crate::theme::text::SMALL),
                Color32::from_rgba_unmultiplied(120, 220, 200, 220),
            );
        }
        if !it.tags.is_empty() {
            p.text(
                tr.right_top() + vec2(-3.0, if animated { 13.0 } else { 2.0 }),
                Align2::RIGHT_TOP,
                format!("#{}", it.tags.join(" #")),
                FontId::proportional(crate::theme::text::SMALL),
                GOLD,
            );
        }
        let chk = Rect::from_min_size(tr.min + vec2(2.0, 2.0), vec2(16.0, 16.0));
        if sel || hov {
            p.rect_filled(chk, 3.0, if sel { accent() } else { Color32::from_black_alpha(150) });
            p.rect_stroke(chk, 3.0, Stroke::new(1.0, Color32::from_gray(200)), StrokeKind::Inside);
            if sel {
                p.text(chk.center(), Align2::CENTER_CENTER, "x", FontId::proportional(crate::theme::text::BODY), Color32::BLACK);
            }
        }
        if sel {
            p.rect_stroke(rect, 4.0, Stroke::new(1.5, accent()), StrokeKind::Inside);
        }
        if resp.clicked() {
            let on_chk = resp.interact_pointer_pos().is_some_and(|q| chk.contains(q));
            let m = ui.input(|i| i.modifiers);
            if on_chk {
                if !self.sel.remove(&key) {
                    self.sel.insert(key);
                }
                self.focus = Some(key);
                self.anchor = Some(vi);
            } else {
                self.select_click(vi, key, m);
            }
        }
        if resp.double_clicked() {
            let origin = self.items[idx].origin.clone();
            nav(insight::made_in(&origin, kind).map(|m| m.0).unwrap_or(if kind == Kind::Tex { "paint" } else { "library" }));
        }
    }

    fn details(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        let nsel = self.sel.len();
        let Some(it) = self.focus.and_then(|k| self.item(k)).cloned() else {
            ui.add_space(6.0);
            ui.label(RichText::new("Details").size(crate::theme::text::HEADING).strong().color(crate::theme::BONE));
            ui.label(RichText::new("Click an asset. Ctrl or Shift click picks several.").color(crate::theme::BONE3));
            return;
        };
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(4.0);
            ui.label(
                RichText::new(it.kind.label().to_uppercase()).size(crate::theme::text::SMALL).extra_letter_spacing(1.2).color(accent()),
            );
            if self.rename_buf.0 != Some(it.key) {
                self.rename_buf = (Some(it.key), it.name.clone());
            }
            let renamable = matches!(it.key, Key::Tex(_) | Key::File(_));
            let r = ui
                .add_enabled(
                    renamable,
                    egui::TextEdit::singleline(&mut self.rename_buf.1)
                        .id(egui::Id::unique("library_name"))
                        .font(egui::TextStyle::Heading)
                        .desired_width(f32::INFINITY),
                )
                .on_disabled_hover_text("Rename it where it was made")
                .on_hover_text(if renamable { "Rename" } else { "Rename it where it was made" });
            if r.lost_focus() && r.changed() || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                match it.key {
                    Key::Tex(id) => self.acts.push(Act::Rename(id, self.rename_buf.1.clone())),
                    Key::File(id) => self.acts.push(Act::RenameFile(id, self.rename_buf.1.clone())),
                    _ => {}
                }
            }
            ui.add_space(4.0);
            let side = (ui.available_width() - 4.0).min(300.0).max(96.0);
            let (r, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
            match it.tex {
                Some(tid) if self.src_for(cx.shared, tid) => {
                    let g = if self.animate { self.anims.get(&tid).cloned() } else { None };
                    self.lab.draw_anim(
                        &self.src[&tid].tex,
                        &self.detail.0.view,
                        &AnimDraw {
                            rect: [0.0, 0.0, 256.0, 256.0],
                            reps: self.reps,
                            t: self.time,
                            layout: 0,
                            rot: 0.0,
                            raw: false,
                            load: false,
                        },
                        g.as_deref(),
                    );
                    ui.painter().image(self.detail.1, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                }
                _ => {
                    let idx = self.index[&it.key];
                    let p = ui.painter_at(r);
                    self.paint_thumb(&p, r, idx, cx.shared);
                }
            }
            if it.tex.is_some() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Tiled").color(crate::theme::BONE3));
                    ui.add(crate::theme::slider(&mut self.reps, 1.0..=6.0).step_by(1.0)).on_hover_text("Repeat it to check that it tiles");
                });
            }
            self.insight_panel(ui, &it, cx.shared);
            crate::theme::section(ui, "Info");
            egui::Grid::new("lib_info").num_columns(2).spacing([8.0, 2.0]).show(ui, |ui| {
                for (k, v) in &it.info {
                    ui.label(RichText::new(k).color(Color32::GRAY));
                    ui.add(egui::Label::new(v).wrap());
                    ui.end_row();
                }
            });
            crate::theme::section(ui, "Open in");
            ui.horizontal_wrapped(|ui| {
                let home =
                    insight::made_in(&it.origin, it.kind).or_else(|| it.prov.as_ref().and_then(|p| insight::made_in(&p.source, it.kind)));
                if let Some((tab, title)) = home
                    && crate::theme::btn_any(ui, RichText::new(format!("{title}  (made here)")).color(accent())).clicked()
                {
                    nav(tab);
                }
                if matches!(it.key, Key::Tex(_)) {
                    for (tab, title, tip) in [
                        ("paint", "Paint", "Paint on it"),
                        ("pixel", "Pixel", "Edit it pixel by pixel"),
                        ("nodes", "Texture", "Animate it with nodes"),
                        ("model", "Model", "Use it on a model"),
                    ] {
                        if home.map(|h| h.0) != Some(tab) && crate::theme::btn_any(ui, title).on_hover_text(tip).clicked() {
                            nav(tab);
                        }
                    }
                }
                if home.is_none() && !matches!(it.key, Key::Tex(_)) {
                    ui.label(RichText::new("An imported file").color(crate::theme::BONE3));
                }
            });
            ui.horizontal_wrapped(|ui| {
                if matches!(it.key, Key::Tex(_)) && crate::theme::btn(ui, "Duplicate").clicked() {
                    self.acts.push(Act::Duplicate(vec![it.key]));
                }
                if matches!(it.key, Key::Tex(_) | Key::File(_))
                    && crate::theme::btn_any(ui, RichText::new("Delete").color(DANGER)).on_hover_text("Del").clicked()
                {
                    self.confirm = Some(vec![it.key]);
                }
                if crate::theme::btn(ui, "Export this…")
                    .on_hover_text("Only this asset: PNG, GIF, sprite sheet, video, engine files...")
                    .clicked()
                {
                    self.exp = Some(ExportReq { scope: Scope::One(it.key), opts: ExportOpts::default() });
                }
            });
            self.organise_panel(ui, &it);
            if let Key::Tex(id) = it.key {
                self.quick_panel(ui, id, it.animated);
            }
            if nsel > 1 {
                crate::theme::section(ui, &format!("{nsel} selected"));
                ui.horizontal_wrapped(|ui| {
                    let tex: Vec<Key> = self.selected_items().iter().filter(|i| matches!(i.key, Key::Tex(_))).map(|i| i.key).collect();
                    if !tex.is_empty() && crate::theme::btn(ui, "Duplicate selected").clicked() {
                        self.acts.push(Act::Duplicate(tex));
                    }
                    let ids = self.selected_tex_ids();
                    if ids.len() > 1 && crate::theme::btn(ui, "Apply this animation to all").clicked() {
                        let q = if self.quick.kind == "none" { None } else { Some(self.quick.clone()) };
                        self.acts.push(Act::Quick(ids, q));
                    }
                });
            }
        });
    }

    fn quick_panel(&mut self, ui: &mut egui::Ui, id: u32, animated: bool) {
        if self.quick_for != Some(id) {
            self.quick_for = Some(id);
            self.quick = self
                .anims
                .get(&id)
                .and_then(|g| g.quick.clone())
                .unwrap_or(QuickOpts { kind: if animated { "none".into() } else { "scroll".into() }, ..Default::default() });
        }
        crate::theme::section(ui, "Quick animation");
        let mut changed = false;
        let q = &mut self.quick;
        egui::ComboBox::from_id_salt("lib_quick").selected_text(EFFECTS.iter().find(|e| e.0 == q.kind).map_or("None", |e| e.1)).show_ui(
            ui,
            |ui| {
                for (k, label, _) in EFFECTS {
                    if ui.selectable_value(&mut q.kind, k.to_string(), *label).changed() {
                        changed = true;
                    }
                }
            },
        );
        if let Some(e) = EFFECTS.iter().find(|e| e.0 == q.kind) {
            ui.label(RichText::new(e.2).small().color(Color32::GRAY));
        }
        let kind = q.kind.clone();
        if kind != "none" && kind != "flipbook" {
            ui.horizontal_wrapped(|ui| {
                ui.label("speed");
                changed |= ui.add(crate::theme::slider(&mut q.speed, 0.1..=4.0)).changed();
            });
        }
        if matches!(kind.as_str(), "water" | "pulse" | "flicker" | "blink" | "breathe") {
            ui.horizontal_wrapped(|ui| {
                ui.label("strength");
                changed |= ui.add(crate::theme::slider(&mut q.strength, 0.05..=1.0)).changed();
            });
        }
        if kind == "scroll" {
            ui.horizontal_wrapped(|ui| {
                ui.label("direction x");
                changed |= ui.add(crate::theme::drag_value(&mut q.dir_x).range(-1..=1)).changed();
                ui.label("y");
                changed |= ui.add(crate::theme::drag_value(&mut q.dir_y).range(-1..=1)).changed();
            });
        }
        if kind == "spin" {
            let mut rev = q.spin < 0.0;
            if crate::forge_ui::toggle(ui, &mut rev, "counter-clockwise", "") {
                q.spin = if rev { -1.0 } else { 1.0 };
                changed = true;
            }
        }
        if kind == "flipbook" {
            ui.horizontal_wrapped(|ui| {
                ui.label("columns");
                changed |= ui.add(crate::theme::drag_value(&mut q.cols).range(1..=16)).changed();
                ui.label("rows");
                changed |= ui.add(crate::theme::drag_value(&mut q.rows).range(1..=16)).changed();
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("fps");
                changed |= ui.add(crate::theme::slider(&mut q.fps, 1.0..=30.0)).changed();
            });
        }
        if changed {
            let qq = if self.quick.kind == "none" { None } else { Some(self.quick.clone()) };
            if let Some(g) = qq.as_ref().and_then(anim::build_quick) {
                self.anims.insert(id, Arc::new(g));
            } else {
                self.anims.remove(&id);
            }
            self.acts.push(Act::Quick(vec![id], qq));
        }
        if animated && crate::theme::btn_any(ui, eframe::egui::RichText::new("Remove animation").color(crate::theme::DANGER)).clicked() {
            self.quick.kind = "none".into();
            self.acts.push(Act::Quick(vec![id], None));
        }
    }

    fn export_dialog(&mut self, ctx: &egui::Context, cx: &TabCtx) {
        let one = match self.exp.as_ref().map(|r| r.scope.clone()) {
            Some(Scope::One(k)) => self.item(k).map(|i| (i.key, i.animated)),
            _ => None,
        };
        let Some(req) = &mut self.exp else { return };
        let mut open = true;
        let mut go = false;
        let mut close = false;
        let title = match &req.scope {
            Scope::All => format!("Export for {}: whole project", "Godot"),
            Scope::Selected => format!("Export {} selected", self.sel.len()),
            Scope::One(_) => "Export asset".to_string(),
        };
        let eng = "Godot";
        let engine_files = ExportOpts { sheet: false, frames: false, ..Default::default() };
        let mut pre: Vec<(String, ExportOpts, &str)> = vec![];
        match one {
            Some((Key::Tex(_), anim)) => {
                pre.push(("PNG".into(), ExportOpts::png_only(), "Just the picture"));
                pre.push((format!("{eng} files"), engine_files.clone(), "PNG plus a material"));
                if anim {
                    pre.push(("Sprite sheet".into(), ExportOpts::sheet_only(), "Every frame on one picture"));
                    pre.push(("PNG frames".into(), ExportOpts::frames_only(), "One PNG per frame"));
                    pre.push(("GIF".into(), ExportOpts::gif_only(), "Transparent animated GIF of one loop"));
                    pre.push(("APNG".into(), ExportOpts::apng_only(), "Lossless animated PNG with full alpha"));
                    if crate::texgen::animenc::video_available(crate::texgen::animenc::Format::Mp4) {
                        pre.push(("MP4".into(), ExportOpts::mp4_only(), "H.264 video of one loop (GPU encoder when available)"));
                    }
                    if crate::texgen::animenc::video_available(crate::texgen::animenc::Format::Webm) {
                        pre.push(("WebM".into(), ExportOpts::webm_only(), "VP9 video with alpha"));
                    }
                    pre.push((".gdshader".into(), ExportOpts::shader_only(), "The animation as a shader"));
                }
            }
            Some((Key::Model(_), _)) => pre.push(("GLB + materials".into(), engine_files.clone(), "")),
            Some((Key::Mat(_), _)) => pre.push((".tres + textures".into(), engine_files.clone(), "")),
            Some(_) => pre.push(("A copy of the file".into(), ExportOpts::default(), "")),
            None => {
                pre.push(("Everything".into(), ExportOpts::default(), "Every format below that applies (recommended)"));
                pre.push(("PNG only".into(), ExportOpts::png_only(), ""));
                pre.push(("Sprite sheets only".into(), ExportOpts::sheet_only(), "Animated textures as sprite sheets"));
                pre.push(("GIFs only".into(), ExportOpts::gif_only(), "Animated textures as GIFs"));
            }
        }
        egui::Window::new(title).open(&mut open).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| { ui.set_max_width(460.0);
            let o = &mut req.opts;
            crate::theme::section(ui, "Format");
            ui.horizontal_wrapped(|ui| { for (l, p, tip) in &pre { let b = crate::theme::btn_any(ui, l.as_str()); let b = if tip.is_empty() { b } else { b.on_hover_text(*tip) };
                if b.clicked() { let keep = o.clone(); *o = p.clone(); o.fps = keep.fps; o.grid = keep.grid; o.frame_px = keep.frame_px; o.seconds = keep.seconds; o.res = keep.res; } } });
            egui::CollapsingHeader::new("Exactly what to write").default_open(one.is_none()).show(ui, |ui| {
                crate::forge_ui::toggle(ui, &mut o.png, "Textures as PNG", ""); crate::forge_ui::toggle(ui, &mut o.materials, "Godot materials (.tres) for textures / models that use them", "");
                ui.checkbox(&mut o.anim_shader, "Animated textures: .gdshader"); crate::forge_ui::toggle(ui, &mut o.sheet, "Animated textures: baked sprite sheet", ""); crate::forge_ui::toggle(ui, &mut o.frames, "Animated textures: PNG frame sequence", "");
                crate::forge_ui::toggle(ui, &mut o.gif, "Animated textures: GIF (transparent)", ""); crate::forge_ui::toggle(ui, &mut o.apng, "Animated textures: APNG (lossless, alpha)", ""); crate::forge_ui::toggle(ui, &mut o.mp4, "Animated textures: MP4 video", ""); crate::forge_ui::toggle(ui, &mut o.webm, "Animated textures: WebM video (alpha)", "");
                if matches!(req.scope, Scope::All) { crate::forge_ui::toggle(ui, &mut o.level, "Build scene as a level folder (glb + environment + tscn)", ""); }
            });
            if o.gif || o.apng || o.mp4 || o.webm { ui.horizontal(|ui| { ui.label("GIF / APNG / video fps"); ui.add(crate::theme::drag_value(&mut o.fps).range(1.0..=60.0)); }); }
            if o.sheet || o.frames || o.gif || o.apng || o.mp4 || o.webm { ui.horizontal(|ui| { if o.sheet || o.frames { ui.label("frames"); egui::ComboBox::from_id_salt("lib_grid").selected_text(format!("{0} x {0} = {1}", o.grid, o.grid * o.grid)).show_ui(ui, |ui| { for g in [2u32, 3, 4, 6, 8] { ui.selectable_value(&mut o.grid, g, format!("{g} x {g} = {}", g * g)); } }); }
                ui.label("px"); egui::ComboBox::from_id_salt("lib_fpx").selected_text(o.frame_px.to_string()).show_ui(ui, |ui| { for s in [32u32, 64, 128, 256, 512] { ui.selectable_value(&mut o.frame_px, s, s.to_string()); } });
                ui.label("loop (s)"); ui.add(crate::theme::drag_value(&mut o.seconds).range(0.25..=30.0).speed(0.05)); }); }
            { ui.horizontal(|ui| { ui.label("Godot res:// root"); ui.add(egui::TextEdit::singleline(&mut o.res).hint_text("auto: from the folder")); }); }
            crate::theme::section(ui, "Where");
            ui.label(RichText::new("Into the folder you choose, laid out for Godot: textures/  materials/  shaders/  models/  audio/  dialogue/  files/  levels/  + INDEX.md").small().color(Color32::GRAY));
            ui.label(RichText::new("Models are exported as GLB; songs, sounds, shaders, dialogues and imported files are copied as-is.").small().color(Color32::GRAY));
            ui.add_space(8.0);
            ui.horizontal(|ui| { if crate::theme::primary_button(ui, "export", "Choose folder and export…", "").clicked() { go = true; } if crate::theme::quiet_button(ui, "Cancel", "").clicked() { close = true; } });
        });
        if go {
            let r = self.exp.take().unwrap();
            self.start_export(r.scope, r.opts, cx);
        } else if !open || close {
            self.exp = None;
        }
    }
    fn confirm_dialog(&mut self, ctx: &egui::Context) {
        let Some(keys) = self.confirm.clone() else { return };
        let names: Vec<String> = keys.iter().filter_map(|k| self.item(*k)).take(5).map(|i| i.name.clone()).collect();
        let m = egui::Modal::new(egui::Id::unique("lib_confirm_delete")).show(ctx, |ui| {
            ui.heading("Delete");
            ui.label(crate::pl(format!("Delete {} asset(s)?  {}", keys.len(), names.join(", "))));
            ui.label(
                RichText::new("Build materials that use a deleted texture lose it. There is no undo for this.")
                    .small()
                    .color(Color32::GRAY),
            );
            ui.horizontal(|ui| {
                if crate::theme::btn_any(ui, RichText::new("Delete").color(DANGER)).clicked() {
                    self.acts.push(Act::Delete(keys.clone()));
                    self.confirm = None;
                }
                if crate::theme::btn(ui, "Cancel").clicked() {
                    self.confirm = None;
                }
            });
        });
        if self.confirm.is_some() && m.should_close() {
            self.confirm = None;
        }
    }
}

impl Library {
    fn edit_meta(&mut self, keys: &[Key], f: impl Fn(&mut Meta)) {
        for k in keys {
            let Some(it) = self.item(*k) else { continue };
            let (uid, name, audio) = (it.uid.clone(), it.name.clone(), it.kind == Kind::Audio);
            let m = self.meta.entry(uid).or_default();
            f(m);
            if audio {
                let (fo, tg) = (m.folder.clone(), m.tags.clone());
                let mut b = crate::sfx::bank();
                if let Some(id) = b.sounds.iter().find(|s| s.name == name).map(|s| s.id) {
                    if let Some(s) = b.get_mut(id) {
                        s.folder = fo;
                        s.tags = tg;
                    }
                }
            }
        }
        if !self.folders.is_empty() || keys.iter().any(|k| self.item(*k).is_some()) {
            self.dirty = true;
        }
    }
    fn all_folders(&self) -> Vec<String> {
        let mut v: Vec<String> = self.folders.clone();
        for m in self.meta.values() {
            if !m.folder.is_empty() {
                let mut acc = String::new();
                for part in m.folder.split('/') {
                    if !acc.is_empty() {
                        acc.push('/');
                    }
                    acc.push_str(part);
                    v.push(acc.clone());
                }
            }
        }
        v.sort();
        v.dedup();
        v
    }
    fn target_keys(&self, focus: Key) -> Vec<Key> {
        if self.sel.len() > 1 && self.sel.contains(&focus) { self.sel.iter().copied().collect() } else { vec![focus] }
    }
    fn organiser(&mut self, ui: &mut egui::Ui) {
        let folders = self.all_folders();
        let starters = self.filter.starters;
        let count = |f: &str, items: &[Item]| items.iter().filter(|i| (starters || !i.starter) && in_folder(&i.folder, f)).count();
        crate::theme::section(ui, "Folders");
        let mut set: Option<Option<String>> = None;
        let mut drop_to: Option<(String, Vec<Key>)> = None;
        let mut del: Option<String> = None;
        let mut ren: Option<String> = None;
        if ui.selectable_label(self.filter.folder.is_none(), "All folders").clicked() {
            set = Some(None);
        }
        let r = ui.selectable_label(self.filter.folder.as_deref() == Some(""), format!("Unfiled  ({})", count("", &self.items)));
        if r.clicked() {
            set = Some(Some(String::new()));
        }
        if let Some(k) = r.dnd_release_payload::<Vec<Key>>() {
            drop_to = Some((String::new(), (*k).clone()));
        }
        for f in &folders {
            let depth = f.matches('/').count();
            let leaf = f.rsplit('/').next().unwrap_or(f);
            if self.ren_folder.as_ref().is_some_and(|(o, _)| o == f) {
                let mut done = false;
                if let Some((_, buf)) = self.ren_folder.as_mut() {
                    let te = ui.text_edit_singleline(buf);
                    if te.lost_focus() {
                        done = true;
                    }
                    te.request_focus();
                }
                if done {
                    ren = Some(f.clone());
                }
                continue;
            }
            let r = ui
                .selectable_label(
                    self.filter.folder.as_deref() == Some(f.as_str()),
                    format!("{}📁 {leaf}  ({})", "    ".repeat(depth), count(f, &self.items)),
                )
                .on_hover_text(f.as_str());
            if r.clicked() {
                set = Some(Some(f.clone()));
            }
            if r.dnd_hover_payload::<Vec<Key>>().is_some() {
                ui.painter().rect_stroke(r.rect, 3.0, Stroke::new(1.5, accent()), StrokeKind::Inside);
            }
            if let Some(k) = r.dnd_release_payload::<Vec<Key>>() {
                drop_to = Some((f.clone(), (*k).clone()));
            }
            r.context_menu(|ui| {
                if crate::theme::btn(ui, "Rename").clicked() {
                    self.ren_folder = Some((f.clone(), f.clone()));
                    ui.close();
                }
                if crate::theme::btn(ui, "New sub-folder").clicked() {
                    self.folders.push(format!("{f}/new folder"));
                    ui.close();
                }
                if crate::theme::btn_any(
                    ui,
                    eframe::egui::RichText::new("Delete folder (assets become unfiled)").color(crate::theme::DANGER),
                )
                .clicked()
                {
                    del = Some(f.clone());
                    ui.close();
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.new_folder).hint_text("New folder").desired_width(ui.available_width() - 34.0));
            if crate::theme::icon_btn(ui, "plus", "").on_hover_text("Create the folder; selected assets move into it").clicked() {
                let f = self.new_folder.trim().trim_matches('/').to_string();
                if !f.is_empty() {
                    self.folders.push(f.clone());
                    let keys: Vec<Key> = self.sel.iter().copied().collect();
                    let ff = f.clone();
                    self.edit_meta(&keys, move |m| m.folder = ff.clone());
                    self.new_folder.clear();
                }
            }
        });
        if let Some(v) = set {
            self.filter.folder = v;
            self.refilter();
        }
        if let Some((f, keys)) = drop_to {
            let n = keys.len();
            self.edit_meta(&keys, move |m| m.folder = f.clone());
            self.status = format!("Moved {n} asset{}", if n == 1 { "" } else { "s" });
        }
        if let Some(f) = del {
            self.folders.retain(|x| !in_folder(x, &f));
            for m in self.meta.values_mut() {
                if in_folder(&m.folder, &f) {
                    m.folder.clear();
                }
            }
            if self.filter.folder.as_ref() == Some(&f) {
                self.filter.folder = None;
            }
            self.dirty = true;
        }
        if let Some(old) = ren {
            let new = self.ren_folder.take().map(|x| x.1).unwrap_or_default().trim().trim_matches('/').to_string();
            if !new.is_empty() && new != old {
                let mv = |x: &str| if in_folder(x, &old) { format!("{new}{}", &x[old.len()..]) } else { x.to_string() };
                for x in self.folders.iter_mut() {
                    *x = mv(x);
                }
                for m in self.meta.values_mut() {
                    m.folder = mv(&m.folder);
                }
                self.dirty = true;
            }
        }
        let mut cats: Vec<(String, usize)> = vec![];
        let mut origins: Vec<(String, usize)> = vec![];
        let mut tags: Vec<(String, usize)> = vec![];
        let bump = |v: &mut Vec<(String, usize)>, k: &str| {
            if k.is_empty() {
                return;
            }
            if let Some(e) = v.iter_mut().find(|e| e.0 == k) {
                e.1 += 1;
            } else {
                v.push((k.to_string(), 1));
            }
        };
        for it in self.items.iter().filter(|i| self.filter.starters || !i.starter) {
            bump(&mut cats, &it.category);
            bump(&mut origins, &it.origin);
            for t in &it.tags {
                bump(&mut tags, t);
            }
        }
        for v in [&mut cats, &mut origins, &mut tags] {
            v.sort();
        }
        let sec = |ui: &mut egui::Ui, title: &str, list: &[(String, usize)], cur: &mut Option<String>| -> bool {
            if list.is_empty() {
                return false;
            }
            let mut ch = false;
            egui::CollapsingHeader::new(RichText::new(title).strong()).default_open(true).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (k, n) in list {
                        let on = cur.as_deref() == Some(k.as_str());
                        if ui.selectable_label(on, format!("{} ({n})", crate::modules::origin_label(k))).clicked() {
                            *cur = if on { None } else { Some(k.clone()) };
                            ch = true;
                        }
                    }
                });
            });
            ch
        };
        let mut c = self.filter.category.clone();
        let mut o = self.filter.origin.clone();
        let mut t = self.filter.tag.clone();
        let ch = sec(ui, "Made in", &origins, &mut o) | sec(ui, "Categories", &cats, &mut c) | sec(ui, "Tags", &tags, &mut t);
        if ch {
            self.filter.category = c;
            self.filter.origin = o;
            self.filter.tag = t;
            self.refilter();
        }
    }
    fn organise_panel(&mut self, ui: &mut egui::Ui, it: &Item) {
        let keys = self.target_keys(it.key);
        let n = keys.len();
        crate::theme::section(ui, &if n > 1 { format!("Organise ({n} selected)") } else { "Organise".to_string() });
        let folders = self.all_folders();
        ui.horizontal_wrapped(|ui| {
            ui.label("folder");
            let mut pick = None;
            egui::ComboBox::from_id_salt("lib_fold")
                .width(ui.available_width() - 8.0)
                .selected_text(if it.folder.is_empty() { "Unfiled".to_string() } else { it.folder.clone() })
                .show_ui(ui, |ui| {
                    if ui.selectable_label(it.folder.is_empty(), "Unfiled").clicked() {
                        pick = Some(String::new());
                    }
                    for f in &folders {
                        if ui.selectable_label(it.folder == *f, f.as_str()).clicked() {
                            pick = Some(f.clone());
                        }
                    }
                });
            if let Some(f) = pick {
                self.edit_meta(&keys, move |m| m.folder = f.clone());
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("category");
            if self.cat_buf.is_empty() || ui.memory(|m| !m.has_focus(egui::Id::unique("lib_cat"))) {
                self.cat_buf = it.category.clone();
            }
            let r = ui.add(
                egui::TextEdit::singleline(&mut self.cat_buf)
                    .id(egui::Id::unique("lib_cat"))
                    .hint_text("e.g. Characters, UI, Ambience")
                    .desired_width(ui.available_width() - 34.0),
            );
            let mut cats: Vec<String> = self.items.iter().map(|i| i.category.clone()).filter(|c| !c.is_empty()).collect();
            cats.sort();
            cats.dedup();
            let mut pick = None;
            crate::theme::icon_menu(ui, "down", "", |ui| {
                if cats.is_empty() {
                    ui.weak("no categories yet");
                }
                for c in &cats {
                    if crate::theme::btn_any(ui, c.as_str()).clicked() {
                        pick = Some(c.clone());
                        ui.close();
                    }
                }
                if crate::theme::btn(ui, "(none)").clicked() {
                    pick = Some(String::new());
                    ui.close();
                }
            });
            if r.lost_focus() {
                pick = Some(self.cat_buf.trim().to_string());
            }
            if let Some(c) = pick {
                self.cat_buf = c.clone();
                self.edit_meta(&keys, move |m| m.category = c.clone());
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("tags");
            let mut rm = None;
            for t in &it.tags {
                if crate::theme::small(ui, format!("#{t} ✕")).on_hover_text("remove tag").clicked() {
                    rm = Some(t.clone());
                }
            }
            if let Some(t) = rm {
                self.edit_meta(&keys, move |m| m.tags.retain(|x| *x != t));
            }
        });
        ui.horizontal_wrapped(|ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut self.tag_buf).hint_text("add tag").desired_width(ui.available_width() - 40.0));
            if (crate::theme::btn(ui, "Add").clicked() || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))))
                && !self.tag_buf.trim().is_empty()
            {
                let t = self.tag_buf.trim().to_string();
                self.tag_buf.clear();
                self.edit_meta(&keys, move |m| {
                    if !m.tags.contains(&t) {
                        m.tags.push(t.clone());
                    }
                });
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("made in");
            ui.label(
                RichText::new(if it.origin.is_empty() { "unknown".to_string() } else { crate::modules::origin_label(&it.origin) })
                    .color(Color32::from_rgb(120, 220, 200)),
            );
            ui.menu_button("change", |ui| {
                for o in [
                    "paint",
                    "pixel",
                    "generate",
                    "model",
                    "level",
                    "rig2d",
                    "daw",
                    "soundfx",
                    "foley",
                    "particles",
                    "fonts",
                    "dialogue",
                    "import",
                ] {
                    if crate::theme::btn_any(ui, crate::modules::origin_label(o)).clicked() {
                        let o = o.to_string();
                        self.edit_meta(&keys, move |m| m.origin = o.clone());
                        ui.close();
                    }
                }
            });
        });
    }
}

fn glyph(p: &egui::Painter, r: Rect, kind: Kind) {
    p.rect_filled(r, 2.0, WELL);
    let s = Stroke::new(3.0, GOLD);
    let c = r.center();
    let u = r.width() / 96.0;
    match kind {
        Kind::Audio => {
            let pts: Vec<egui::Pos2> = (0..=40)
                .map(|i| pos2(r.min.x + (10.0 + i as f32 * 1.9) * u, c.y + (i as f32 * 0.5).sin() * (1.0 - i as f32 / 48.0) * 26.0 * u))
                .collect();
            p.add(egui::Shape::line(pts, s));
        }
        Kind::Shader => {
            let d = 34.0 * u;
            p.add(egui::Shape::closed_line(
                vec![pos2(c.x, c.y - d), pos2(c.x + d * 0.7, c.y), pos2(c.x, c.y + d), pos2(c.x - d * 0.7, c.y)],
                s,
            ));
        }
        Kind::Dialogue => {
            let b = Rect::from_center_size(c - vec2(0.0, 6.0 * u), vec2(64.0 * u, 42.0 * u));
            p.rect_stroke(b, 4.0, s, StrokeKind::Middle);
            p.add(egui::Shape::line(
                vec![
                    b.left_bottom() + vec2(10.0 * u, 0.0),
                    b.left_bottom() + vec2(8.0 * u, 14.0 * u),
                    b.left_bottom() + vec2(22.0 * u, 0.0),
                ],
                s,
            ));
        }
        _ => {
            let b = Rect::from_center_size(c, vec2(48.0 * u, 62.0 * u));
            p.rect_stroke(b, 3.0, s, StrokeKind::Middle);
            for i in 0..3 {
                let y = b.min.y + (16.0 + i as f32 * 12.0) * u;
                p.line_segment([pos2(b.min.x + 8.0 * u, y), pos2(b.max.x - 8.0 * u, y)], Stroke::new(2.0, GOLD));
            }
        }
    }
}

impl Tab for Library {
    fn id(&self) -> &'static str {
        "library"
    }
    fn help(&self) -> &'static str {
        "Click - select      Ctrl+click or tick the corner box - toggle      Shift+click - select a range\nSearch box / category list - filter (the selection follows the filter)\nDelete - remove the selected textures / files (asks first)\nDrop PNG / WAV / GLB / .gdshader files or folders - import"
    }
    fn ready(&self) -> bool {
        self.refreshed
    }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        if crate::theme::rename_key(ui.ctx()) {
            crate::theme::focus_field(ui.ctx(), "library_name");
        }
        self.poll_dialogs(cx);
        if self.want_send {
            self.want_send = false;
            if let Some(game) = crate::ui::files::game_project() {
                self.export_into(Scope::All, ExportOpts::default(), game.join("assets").join("kiln"), cx);
            } else {
                self.status = "Open a game in the Engine tab first.".into();
            }
        }
        let ctx = ui.ctx().clone();
        self.frame += 1;
        self.time += cx.dt;
        self.poll_import(cx);
        if !ctx.egui_wants_keyboard_input()
            && self.confirm.is_none()
            && self.exp.is_none()
            && ctx.input(|i| i.key_pressed(egui::Key::Delete))
        {
            let keys: Vec<Key> =
                self.selected_items().iter().filter(|i| matches!(i.key, Key::Tex(_) | Key::File(_))).map(|i| i.key).collect();
            if !keys.is_empty() {
                self.confirm = Some(keys);
            }
        }
        if !ctx.egui_wants_keyboard_input()
            && self.confirm.is_none()
            && self.exp.is_none()
            && ctx.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.sel.clear();
        }
        if self.dirty || self.last_refresh.elapsed() > Duration::from_millis(500) {
            self.last_refresh = Instant::now();
            self.refresh(cx);
            self.refreshed = true;
        }
        self.atlas.begin_frame();
        self.poll_job();
        self.bar(ui);
        let w = ui.available_width();
        egui::Panel::left("lib_left")
            .default_size((w * 0.16).clamp(190.0, 250.0))
            .size_range(180.0..=320.0)
            .frame(egui::Frame::new().fill(panel_bg()).inner_margin(8.0))
            .show(ui, |ui| crate::theme::fixed_panel(ui, |ui| self.left_panel(ui, cx)));
        egui::Panel::right("lib_right")
            .default_size((w * 0.22).clamp(240.0, 330.0))
            .size_range(230.0..=400.0)
            .resizable(true)
            .frame(egui::Frame::new().fill(panel_bg()).inner_margin(8.0))
            .show(ui, |ui| crate::theme::fixed_panel(ui, |ui| self.details(ui, cx)));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(INK0).inner_margin(8.0)).show(ui, |ui| {
            let n = self.sel.len();
            if n > 0 {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(crate::pl(format!("{n} selected"))).color(accent()));
                    if crate::theme::quiet_button(ui, "Deselect", "Esc").clicked() {
                        self.sel.clear();
                    }
                });
            }
            if let Some(j) = &self.job {
                let d = j.progress.load(Ordering::Relaxed);
                ui.add(egui::ProgressBar::new(d as f32 / j.total.max(1) as f32).text(format!("Exporting {} ({d}/{})", j.label, j.total)));
                ctx.request_repaint();
            } else if let Some(j) = &self.import {
                let (d, t) = (j.progress.load(Ordering::Relaxed), j.total.load(Ordering::Relaxed));
                ui.add(egui::ProgressBar::new(if t == 0 { 0.0 } else { d as f32 / t as f32 }).text(if t == 0 {
                    "Scanning folders…".to_string()
                } else {
                    format!("Importing {d}/{t}")
                }));
                ctx.request_repaint();
            } else if !self.status.is_empty() {
                ui.label(RichText::new(&self.status).small().color(Color32::GRAY));
            }
            ui.add_space(2.0);
            self.grid(ui, cx);
            if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
                let r = ui.max_rect();
                ui.painter().rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(255, 138, 42, 40));
                ui.painter().text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    "Drop to import",
                    FontId::proportional(crate::theme::text::TITLE),
                    Color32::WHITE,
                );
            }
        });
        self.export_dialog(&ctx, cx);
        self.confirm_dialog(&ctx);
        self.apply_acts(cx);
        flush_status(&mut self.status);
        if self.live_drawn > 0 || self.focus.and_then(|k| self.item(k)).is_some_and(|i| i.animated) || self.atlas.pending() > 0 {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }
    fn open_path(&mut self, p: &Path, cx: &mut TabCtx) -> bool {
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        if p.is_dir() || is_image_ext(&ext) || matches!(classify(&ext), Some(Kind::Audio | Kind::Model | Kind::Shader | Kind::Dialogue)) {
            self.import_paths(vec![p.to_path_buf()], cx)
        } else {
            false
        }
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        let used: HashMap<&String, &Meta> = self
            .meta
            .iter()
            .filter(|(_, m)| !m.folder.is_empty() || !m.category.is_empty() || !m.tags.is_empty() || !m.origin.is_empty())
            .collect();
        let mut pre = vec![];
        if !used.is_empty() || !self.folders.is_empty() {
            pre.push((
                "meta.json".to_string(),
                serde_json::to_vec(&serde_json::json!({"meta": used, "folders": self.folders})).unwrap_or_default(),
            ));
        }
        if self.files.is_empty() {
            return pre;
        }
        let meta = serde_json::json!({"files": self.files.iter().map(|f| serde_json::json!({"id": f.id, "name": f.name, "ext": f.ext})).collect::<Vec<_>>(), "next": self.next_file});
        let mut out = vec![("library.json".to_string(), serde_json::to_vec(&meta).unwrap_or_default())];
        for f in &self.files {
            out.push((format!("file/{}", f.id), (*f.bytes).clone()));
        }
        out.extend(pre);
        out
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        self.meta.clear();
        self.folders.clear();
        self.dirty = true;
        if let Some(m) = e.get("meta.json").and_then(|b| crate::project::parse::<serde_json::Value>(b)) {
            self.meta = serde_json::from_value(m["meta"].clone()).unwrap_or_default();
            self.folders = serde_json::from_value(m["folders"].clone()).unwrap_or_default();
        }
        if !e.contains_key("library.json") {
            self.files.clear();
            return;
        }
        let Some(v) = e.get("library.json").and_then(|b| crate::project::parse::<serde_json::Value>(b)) else {
            notify(Level::Error, "The Library data of this project could not be read. The file may be damaged: restore it from git");
            return;
        };
        self.files.clear();
        for f in v["files"].as_array().cloned().unwrap_or_default() {
            let id = f["id"].as_u64().unwrap_or(0) as u32;
            if let Some(b) = e.get(&format!("file/{id}")) {
                self.files.push(FileAsset {
                    id,
                    name: f["name"].as_str().unwrap_or("file").into(),
                    ext: f["ext"].as_str().unwrap_or("bin").into(),
                    bytes: Arc::new(b.clone()),
                });
            }
        }
        self.next_file = v["next"].as_u64().unwrap_or(1).max(self.files.iter().map(|f| f.id as u64 + 1).max().unwrap_or(1)) as u32;
        self.dirty = true;
        self.atlas.forget_all();
        self.src.clear();
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        self.files.clear();
        self.next_file = 1;
        self.meta.clear();
        self.folders.clear();
        self.sel.clear();
        self.focus = None;
        self.anchor = None;
        self.confirm = None;
        self.exp = None;
        self.acts.clear();
        self.import = None;
        self.anims.clear();
        self.src.clear();
        self.atlas.forget_all();
        self.dirty = true;
        self.status.clear();
        self.rename_buf = (None, String::new());
        self.quick_for = None;
        true
    }
    fn revision(&self) -> Option<u64> {
        let mut h = self.next_file as u64;
        for f in &self.files {
            h = h.wrapping_mul(1099511628211) ^ (f.id as u64) ^ ((f.bytes.len() as u64) << 20);
            for c in f.name.bytes() {
                h = h.wrapping_mul(31) ^ c as u64;
            }
        }
        let mut ks: Vec<(&String, &Meta)> = self.meta.iter().collect();
        ks.sort_by(|a, b| a.0.cmp(b.0));
        for (k, m) in ks {
            for c in
                k.bytes().chain(m.folder.bytes()).chain(m.category.bytes()).chain(m.origin.bytes()).chain(m.tags.join(",").into_bytes())
            {
                h = h.wrapping_mul(31) ^ c as u64;
            }
        }
        for f in &self.folders {
            for c in f.bytes() {
                h = h.wrapping_mul(37) ^ c as u64;
            }
        }
        Some(h)
    }
    fn load_example(&mut self, cx: &mut TabCtx) {
        for (name, base, line) in
            [("brick", [168u8, 82, 52], [92u8, 66, 54]), ("stone", [128, 124, 118], [78, 74, 70]), ("planks", [164, 120, 76], [96, 68, 44])]
        {
            let px: Vec<u8> = (0..64u32 * 64)
                .flat_map(|i| {
                    let (x, y) = (i % 64, i / 64);
                    let row = y / 16;
                    let seam = y % 16 == 0 || (x + row * 16) % 32 == 0;
                    let c = if seam { line } else { base };
                    let shade = ((x * 7 + y * 13) % 9) as u8;
                    [c[0].saturating_add(shade), c[1].saturating_add(shade), c[2].saturating_add(shade), 255]
                })
                .collect();
            cx.shared.add_texture(name, 64, 64, px);
        }
        let id = self.next_file;
        self.next_file += 1;
        self.files.push(FileAsset {
            id,
            name: "read me".into(),
            ext: "txt".into(),
            bytes: Arc::new(b"This is the Assets example. The three textures are made by Kiln, free to use in anything.".to_vec()),
        });
        self.dirty = true;
        self.refresh(cx);
    }
    fn test_scenario(&mut self, cx: &mut TabCtx) {
        let kinds = ["scroll", "water", "pulse", "flicker", "flipbook", "spin", "blink", "breathe"];
        for i in 0..72u32 {
            let s = [16u32, 32, 64, 128, 256][(i % 5) as usize];
            let mut px = vec![255u8; (s * s * 4) as usize];
            for y in 0..s {
                for x in 0..s {
                    let o = ((y * s + x) * 4) as usize;
                    let f = (x / (s / 8).max(1) + y / (s / 8).max(1)) & 1;
                    let h = i as f32 / 72.0;
                    let g = (x * 255 / s) as u8;
                    px[o] = if f == 0 { (60.0 + 190.0 * h) as u8 } else { g };
                    px[o + 1] = if f == 0 { g } else { (200.0 * (1.0 - h)) as u8 };
                    px[o + 2] = ((y * 255 / s) as u8).wrapping_add((i * 9) as u8);
                    px[o + 3] = if i % 11 == 5 && f == 1 { 0 } else { 255 };
                }
            }
            let id = cx.shared.add_texture(
                &format!("{}_{i:02}", ["brick", "moss", "metal", "lava", "water", "sand"][(i % 6) as usize]),
                s,
                s,
                px,
            );
            if i % 4 == 0 {
                let q = QuickOpts { kind: kinds[(i / 4) as usize % kinds.len()].into(), ..Default::default() };
                anim::store_set(id, anim::build_quick(&q));
            }
        }
        {
            let h = crate::gfx::scene3d::scene_handle();
            if let Ok(mut sc) = h.write() {
                use crate::gfx::scene3d::emesh::*;
                let m = sc.new_material("crate_mat", Some(3));
                let m2 = sc.new_material("flat_red", None);
                sc.materials.last_mut().unwrap().color = [0.8, 0.2, 0.15];
                for (n, mesh, mat) in [
                    ("Crate", make_box(1.0, 1.0, 1.0), m),
                    ("Pillar", make_cylinder(0.3, 2.0, 10, true, true, None), m2),
                    ("Arch", make_arch(2.0, 2.0, 0.5, 8), m),
                    ("Ball", make_sphere(0.6, 12, 8), m2),
                ] {
                    let id = sc.add_mesh_object(n, mesh);
                    for f in sc.obj_mut(id).unwrap().mesh_mut().faces.iter_mut() {
                        f.m = Some(mat);
                    }
                }
                sc.touch();
            }
        }
        let mut wav = vec![0u8; 44];
        wav.extend(std::iter::repeat_n(0u8, 2000));
        for (n, e) in [("explosion", "wav"), ("theme", "mid"), ("water_flow", "gdshader"), ("intro", "kdlg"), ("notes", "txt")] {
            let id = self.next_file;
            self.next_file += 1;
            self.files.push(FileAsset { id, name: n.into(), ext: e.into(), bytes: Arc::new(wav.clone()) });
        }
        provide(
            "music-demo",
            vec![Provided {
                source: "music".into(),
                kind: Kind::Audio,
                name: "Overworld song".into(),
                detail: "tracker, 120 bpm".into(),
                files: Arc::new(|| vec![("overworld.wav".into(), vec![0; 64])]),
            }],
        );
        self.dirty = true;
        self.refresh(cx);
        self.focus = self.items.iter().find(|i| i.animated).map(|i| i.key);
        if let Some(k) = self.focus {
            self.sel.insert(k);
        }
        for it in self.items.iter().filter(|i| i.kind == Kind::Model).take(1) {
            self.sel.insert(it.key);
        }
        self.tile = 100.0;
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/assets/tabs/library/tests.rs"]
mod tests;
