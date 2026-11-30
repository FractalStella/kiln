use super::library;
use super::{Tab, TabCtx};
use crate::theme;
use crate::{doc::*, export, gpu::*, import, model::*, project, rig::*, texgen::animenc::Format};
use eframe::{egui, egui_wgpu, wgpu};
use egui::{Color32, Pos2, Rect, Stroke, pos2, vec2};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
};
mod assets;
mod attach;
pub mod bend;
mod bonesui;
mod camera;
mod canvasbar;
mod chain;
mod chrome;
mod curves;
mod drive_ui;
mod exportui;
pub mod ext;
pub mod fx_layers;
mod fx_tracks;
mod images;
mod inspector;
mod keyops;
pub mod liquid;
pub mod liquid2;
mod liquid2ui;
mod lists;
pub mod masks;
mod meshui;
mod minipv;
mod multi;
mod opacity;
mod qa;
mod qol;
mod scene_tracks;
pub mod scene_ui;
mod selection;
mod smartsel;
mod switch;
mod sync;
pub mod text;
mod timeline;
mod tools;
mod visib;
mod x2;
mod x2ui;

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Select,
    Bone,
    Mesh,
    Weights,
    Pivot,
    Liquid,
    Mask,
    Hole,
    Text,
}
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Setup,
    Animate,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Target {
    Node(Id),
    Bone(u32),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sel {
    None,
    Node(Id),
    Bone(u32),
}
enum Drag {
    Pan,
    Move { t: Target, w0: V2, x0: f32, y0: f32, pw: Aff },
    Rot { t: Target, rot0: f32, a0: f32 },
    Scale { t: Target, sx0: f32, sy0: f32, d0: f32 },
    BoneHead { id: u32 },
    BoneTail { id: u32, rot0: f32, a0: f32 },
    BoneSpin { id: u32, rot0: f32, a0: f32 },
    Ik { id: u32 },
    BoneDraw { head: V2, tail: V2, parent: Option<u32> },
    Mesh(meshui::MDrag),
    Paint,
    Ext,
    Group(selection::GroupDrag),
    Band,
    Pivot { id: Id, w: V2 },
}

pub struct Rig2d {
    gpu: Gpu,
    rs: egui_wgpu::RenderState,
    comp: Compositor,
    tex_id: Option<egui::TextureId>,
    clean: bool,
    mini: minipv::Mini,
    pick_rx: Option<mpsc::Receiver<Option<PathBuf>>>,
    export_rx: Option<mpsc::Receiver<Option<String>>>,
    ectx: Option<egui::Context>,
    text_edit: Option<Id>,
    text_drag: bool,
    text_focus: bool,
    text_preset: String,
    font_query: String,
    doc: Option<Doc>,
    dirty: bool,
    zoom: f32,
    pan: egui::Vec2,
    fit_next: bool,
    sel: Sel,
    tool: Tool,
    mode: Mode,
    anim: Option<u32>,
    t: f32,
    playing: bool,
    fx_on: bool,
    show_bones: bool,
    show_mesh: bool,
    opts: ImportOpts,
    status: String,
    loading: Option<(PathBuf, mpsc::Receiver<anyhow::Result<ImpDoc>>, std::time::Instant)>,
    drag: Option<Drag>,
    pose: Option<Pose>,
    layer_world: Vec<(Id, Vec<V2>)>,
    x: timeline::Ext,
    soft: f32,
    bind_set: HashSet<u32>,
    sharp: f32,
    undo: Vec<String>,
    redo: Vec<String>,
    ppu: f32,
    cutout: bool,
    sheet_scale: f32,
    last_frame: std::time::Instant,
    space: bool,
    onion: bool,
    onion_n: u32,
    onion_a: f32,
    wp_bone: Option<u32>,
    wp_mode: u8,
    wp_radius: f32,
    wp_strength: f32,
    snap_cache: std::cell::RefCell<Option<(u64, Arc<RigSnap>)>>,
    ext_ui: tools::ExtUi,
    multi: selection::Multi,
    dr: drive_ui::DriveUi,
    sc: scene_ui::State,
    qa: qa::Qa,
    ex: exportui::ExportUi,
}

const BG: [f32; 3] = [0.078, 0.067, 0.055];
const UNDO_BUDGET: usize = 768 << 20;
fn accent() -> Color32 {
    Color32::from_rgb(255, 138, 42)
}

impl Rig2d {
    pub fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Self {
        let (gpu, rs) = (gpu.clone(), rs.clone());
        let comp = Compositor::new(&gpu);
        procs::init(&gpu);
        Self {
            gpu,
            rs,
            comp,
            tex_id: None,
            clean: false,
            mini: Default::default(),
            pick_rx: None,
            export_rx: None,
            ectx: None,
            text_edit: None,
            text_drag: false,
            text_focus: false,
            text_preset: "Speech".into(),
            font_query: String::new(),
            doc: None,
            dirty: false,
            zoom: 0.25,
            pan: vec2(0.0, 0.0),
            fit_next: false,
            sel: Sel::None,
            tool: Tool::Select,
            mode: Mode::Setup,
            anim: None,
            t: 0.0,
            playing: false,
            fx_on: true,
            show_bones: true,
            show_mesh: true,
            opts: ImportOpts::default(),
            status: "Open a .clip, .psd or image (Ctrl+O) or drop it on the window".into(),
            loading: None,
            drag: None,
            pose: None,
            layer_world: vec![],
            x: Default::default(),
            soft: 90.0,
            bind_set: HashSet::new(),
            sharp: 2.0,
            undo: vec![],
            redo: vec![],
            ppu: 100.0,
            cutout: false,
            sheet_scale: 1.0,
            last_frame: std::time::Instant::now(),
            space: false,
            onion: false,
            onion_n: 1,
            onion_a: 0.35,
            wp_bone: None,
            wp_mode: 0,
            wp_radius: 40.0,
            wp_strength: 0.35,
            snap_cache: Default::default(),
            ext_ui: Default::default(),
            multi: Default::default(),
            dr: Default::default(),
            sc: Default::default(),
            qa: Default::default(),
            ex: Default::default(),
        }
    }
    fn start_open(&mut self, path: PathBuf) {
        let (tx, rx) = mpsc::channel();
        let p = path.clone();
        let o = self.opts;
        std::thread::spawn(move || {
            let _ = tx.send(import::open(&p, &o));
        });
        self.status = format!("Loading {}…", path.display());
        self.loading = Some((path, rx, std::time::Instant::now()));
    }
    fn poll_loading(&mut self) {
        self.record_export();
        if let Some(rx) = &self.export_rx {
            match rx.try_recv() {
                Ok(m) => {
                    self.export_rx = None;
                    if let Some(m) = m {
                        self.status = m;
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => self.export_rx = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some(rx) = &self.pick_rx {
            match rx.try_recv() {
                Ok(Some(p)) => {
                    self.pick_rx = None;
                    if self.doc.is_some() {
                        self.ask_open(p);
                    } else {
                        self.start_open(p);
                    }
                }
                Ok(None) | Err(mpsc::TryRecvError::Disconnected) => self.pick_rx = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let Some((path, rx, t0)) = &self.loading else { return };
        let res = match rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err(anyhow::anyhow!("the importer stopped unexpectedly (the file may be corrupt)")),
        };
        let (path, t0) = (path.clone(), *t0);
        self.loading = None;
        match res {
            Ok(imp) => {
                let t1 = std::time::Instant::now();
                let mut doc = Doc::from_import(&self.gpu, imp);
                sync::link(&mut doc, &path);
                let (mut l, mut g) = (0, 0);
                for n in &doc.nodes {
                    match n.kind {
                        Kind::Layer(_) => l += 1,
                        Kind::Group { .. } => g += 1,
                    }
                }
                self.status = format!(
                    "{} - {}×{} px, {} layers, {} groups · imported in {:.0} ms, uploaded in {:.0} ms{}",
                    path.file_name().unwrap_or_default().to_string_lossy(),
                    doc.width,
                    doc.height,
                    l,
                    g,
                    (t1 - t0).as_secs_f64() * 1000.0,
                    t1.elapsed().as_secs_f64() * 1000.0,
                    if doc.notes.is_empty() { String::new() } else { crate::pl(format!(" · {} note(s)", doc.notes.len())) }
                );
                self.multi.undo_rev += 1;
                self.undo.clear();
                self.redo.clear();
                self.undo.push(doc.snapshot());
                let first = doc.anims.first().map(|a| a.id);
                self.doc = Some(doc);
                self.sel = Sel::None;
                self.dirty = true;
                self.fit_next = true;
                self.anim = first;
                self.t = 0.0;
                self.mode = Mode::Setup;
                self.playing = false;
                bump_rev();
            }
            Err(e) => self.status = format!("Could not open {}: {e}", path.display()),
        }
    }
    fn cur_anim(&self) -> Option<&Anim> {
        let id = self.anim?;
        self.doc.as_ref()?.anims.iter().find(|a| a.id == id)
    }
    fn show_anim(&self) -> bool {
        self.mode == Mode::Animate || self.playing
    }
    fn commit(&mut self) {
        if let Some(d) = self.doc.as_mut() {
            d.sync_switches();
        }
        let Some(d) = &self.doc else { return };
        let s = d.snapshot();
        if self.undo.last() != Some(&s) {
            self.undo.push(s);
            self.redo.clear();
            self.multi.undo_rev += 1;
            let mut bytes: usize = self.undo.iter().map(|u| u.len()).sum();
            while self.undo.len() > 2 && (self.undo.len() > 200 || bytes > UNDO_BUDGET) {
                bytes -= self.undo.remove(0).len();
            }
        }
        self.dirty = true;
    }
    fn do_undo(&mut self) {
        self.cancel_drag();
        self.multi.undo_rev += 1;
        if self.undo.len() > 1 {
            let cur = self.undo.pop().unwrap();
            self.redo.push(cur);
            let s = self.undo.last().unwrap().clone();
            if let Some(d) = &mut self.doc {
                d.restore(&self.gpu, &s);
            }
            self.dirty = true;
            self.fix_sel();
        }
    }
    fn do_redo(&mut self) {
        self.cancel_drag();
        self.multi.undo_rev += 1;
        if let Some(s) = self.redo.pop() {
            if let Some(d) = &mut self.doc {
                d.restore(&self.gpu, &s);
            }
            self.undo.push(s);
            self.dirty = true;
            self.fix_sel();
        }
    }
    fn cancel_drag(&mut self) {
        self.drag = None;
        self.multi.band = None;
    }
    fn fix_sel(&mut self) {
        let Some(d) = &self.doc else { return };
        match self.sel {
            Sel::Node(i) if i >= d.nodes.len() => self.sel = Sel::None,
            Sel::Bone(b) if !d.bones.iter().any(|x| x.id == b) => self.sel = Sel::None,
            _ => {}
        }
        if let Some(a) = self.anim {
            if !d.anims.iter().any(|x| x.id == a) {
                self.anim = d.anims.first().map(|a| a.id);
            }
        }
        self.x.ksel.clear();
        self.dr.on_restore();
        self.prune_multi();
    }
    fn pose_t(&self) -> f32 {
        if !self.show_anim() && self.tool == Tool::Weights && self.x.wp_bend != 0.0 && self.wp_bone.is_some() {
            -1.0
        } else if !self.show_anim() && self.t <= 0.0 {
            1e-5
        } else {
            self.t
        }
    }

    fn recompose(&mut self) {
        let Some(doc) = &self.doc else { return };
        let show = self.show_anim();
        let anim_owned = if show { self.anim.and_then(|id| doc.anims.iter().find(|a| a.id == id).cloned()) } else { None };
        let anim = anim_owned.as_ref();
        let pt = self.pose_t();
        let camv = if self.sc.cam_view { doc.active_camera().and_then(|c| doc.camera_view(c, anim, pt)) } else { None };
        let (tw, th) = match &camv {
            Some(v) => {
                let ow = (v.res.0 as f32).min(1600.0);
                (ow as u32, (ow * v.h / v.w).round().max(1.0) as u32)
            }
            None => (doc.width, doc.height),
        };
        if self.comp.resize(tw, th) {
            let mut r = self.rs.renderer.write();
            if let Some(id) = self.tex_id.take() {
                r.free_texture(&id);
            }
            self.tex_id =
                Some(r.register_native_texture(&self.gpu.device, self.comp.display_view.as_ref().unwrap(), wgpu::FilterMode::Linear));
        }
        let (dw, dh) = (doc.width as f32, doc.height as f32);
        let to_px: Box<dyn Fn(V2) -> V2> = match camv {
            Some(v) => {
                let ow = tw as f32;
                Box::new(move |p: V2| v.to_px(p, ow))
            }
            None => Box::new(move |p: V2| [p[0] + dw / 2.0, dh / 2.0 - p[1]]),
        };
        let (list, pose) = doc.draw_list(anim, pt, show && self.fx_on, &*to_px);
        let mut ghosts: Vec<DrawLayer<'_>> = vec![];
        doc.ext.frozen.store(true, std::sync::atomic::Ordering::Relaxed);
        if let (true, Some(a)) = (self.onion && self.mode == Mode::Animate && !self.playing, anim) {
            let step = (a.fps / 12.0).round().max(1.0) / a.fps.max(1.0);
            for k in (1..=self.onion_n as i32).rev() {
                for (dir, tint) in [(-1.0f32, [1.0, 0.35, 0.35]), (1.0, [0.35, 0.6, 1.0])] {
                    let t = self.t + dir * step * k as f32;
                    if t < 0.0 || t > a.length + 1e-4 {
                        continue;
                    }
                    let (mut g, _) = doc.draw_list(Some(a), t, false, &*to_px);
                    let fade = self.onion_a * (1.0 - (k - 1) as f32 * 0.25).max(0.3);
                    for l in &mut g {
                        l.opacity *= fade;
                        for c in 0..3 {
                            l.tint[c] *= tint[c];
                        }
                    }
                    ghosts.append(&mut g);
                }
            }
        }
        doc.ext.frozen.store(false, std::sync::atomic::Ordering::Relaxed);
        let list: Vec<DrawLayer<'_>> = ghosts.into_iter().chain(list).collect();
        self.comp.compose(&list, BG, false);
        crate::screenfx::set_clock(None);
        let mut lw: Vec<(Id, Vec<V2>)> = Vec::new();
        let mut live = vec![false; doc.nodes.len()];
        let mut stack: Vec<Id> = doc.roots.clone();
        while let Some(i) = stack.pop() {
            if i < live.len() && !live[i] {
                live[i] = true;
                stack.extend_from_slice(doc.children(i));
            }
        }
        for (id, n) in doc.nodes.iter().enumerate() {
            if live[id] && matches!(n.kind, Kind::Layer(_)) && !pose.nodes[id].hidden {
                let d = doc.deform(id, anim, pt, &pose, show && self.fx_on);
                lw.push((id, d.world));
            }
        }
        self.layer_world = lw;
        self.pose = Some(pose);
        self.dirty = false;
    }
    fn refresh_pose(&mut self) {
        let Some(doc) = &self.doc else { return };
        let anim = if self.show_anim() { self.cur_anim() } else { None };
        self.pose = Some(doc.eval_pose(anim, self.pose_t()));
    }

    fn cur_val(&self, t: Target, c: Chan) -> f32 {
        let (Some(pose), Some(doc)) = (&self.pose, &self.doc) else { return 0.0 };
        let drv = doc.drive_eval(if self.show_anim() { self.cur_anim() } else { None }, self.pose_t());
        let dd = match t {
            Target::Node(i) => drv.node(i, c),
            Target::Bone(b) => drv.bone(b, c),
        };
        dd * -1.0
            + match t {
                Target::Node(i) => pose.nodes.get(i).map_or(0.0, |p| match c {
                    Chan::X => p.xf.x,
                    Chan::Y => p.xf.y,
                    Chan::Rot => p.xf.rot,
                    Chan::Sx => p.xf.sx,
                    Chan::Sy => p.xf.sy,
                    Chan::Alpha => p.xf.alpha,
                }),
                Target::Bone(b) => pose.bones.get(&b).map_or(0.0, |p| match c {
                    Chan::X => p.x,
                    Chan::Y => p.y,
                    Chan::Rot => p.prot,
                    Chan::Sx => p.sx,
                    Chan::Sy => p.sy,
                    Chan::Alpha => 1.0,
                }),
            }
            .max(if let Target::Node(_) = t { f32::MIN } else { f32::MIN })
            .min(if doc.nodes.is_empty() && doc.bones.is_empty() { 0.0 } else { f32::MAX })
    }
    fn ensure_anim(&mut self) -> Option<u32> {
        if let Some(a) = self.anim {
            return Some(a);
        }
        let doc = self.doc.as_mut()?;
        let id = doc.new_id();
        let n = doc.anims.len() + 1;
        doc.anims.push(Anim::new(id, &format!("anim{n}")));
        self.anim = Some(id);
        Some(id)
    }
    fn set_chan(&mut self, t: Target, c: Chan, v: f32) -> bool {
        let ok = self.set_chan_nr(t, c, v);
        if ok {
            bump_rev();
            self.dirty = true;
            self.refresh_pose();
        }
        ok
    }
    fn set_chan_nr(&mut self, t: Target, c: Chan, v: f32) -> bool {
        let ok = self.set_chan_one(t, c, v);
        if ok {
            if let Target::Bone(b) = t {
                if let Some((o, m)) = self.mirror_of(b).and_then(|(o, l)| l.value(c, v).map(|m| (o, m))) {
                    self.set_chan_one(Target::Bone(o), c, m);
                }
            }
        }
        ok
    }
    fn set_chan_one(&mut self, t: Target, c: Chan, v: f32) -> bool {
        if self.mode == Mode::Animate {
            if let Target::Node(i) = t {
                if c != Chan::Alpha && self.doc.as_ref().is_some_and(|d| d.is_bound(i)) {
                    self.nudge(
                        "This layer is skinned to bones: in Animate, pose the bones instead (move the layer itself in Setup)",
                        Some(Mode::Setup),
                    );
                    return false;
                }
            }
            let Some(aid) = self.ensure_anim() else { return false };
            let time = self.t;
            let rest = if self.qa.rest_key && time > 1e-4 { self.rest_val(t, c) } else { None };
            let Some(doc) = self.doc.as_mut() else { return false };
            let Some(a) = doc.anims.iter_mut().find(|a| a.id == aid) else { return false };
            let tr = match t {
                Target::Node(i) => a.nodes.entry(i).or_default(),
                Target::Bone(b) => a.bones.entry(b).or_default(),
            };
            let ch = tr.chan_mut(c);
            if ch.is_empty() {
                if let Some(r) = rest {
                    set_key(ch, 0.0, r);
                }
            }
            set_key(ch, time, v);
        } else if let Some(doc) = self.doc.as_mut() {
            match t {
                Target::Node(i) => {
                    let x = &mut doc.nodes[i].xf;
                    match c {
                        Chan::X => x.x = v,
                        Chan::Y => x.y = v,
                        Chan::Rot => x.rot = v,
                        Chan::Sx => x.sx = v,
                        Chan::Sy => x.sy = v,
                        Chan::Alpha => x.alpha = v,
                    }
                }
                Target::Bone(b) => {
                    if let Some(bn) = doc.bones.iter_mut().find(|x| x.id == b) {
                        match c {
                            Chan::X => bn.x = v,
                            Chan::Y => bn.y = v,
                            Chan::Rot => bn.rot = v,
                            Chan::Sx => bn.sx = v,
                            Chan::Sy => bn.sy = v,
                            Chan::Alpha => {}
                        }
                    }
                }
            }
        }
        true
    }
    fn key_selected(&mut self) {
        let t = match self.sel {
            Sel::Node(i) => Target::Node(i),
            Sel::Bone(b) => Target::Bone(b),
            Sel::None => return,
        };
        if self.mode != Mode::Animate {
            self.set_mode(Mode::Animate);
        }
        for c in [Chan::X, Chan::Y, Chan::Rot, Chan::Sx, Chan::Sy] {
            let v = self.cur_val(t, c);
            self.set_chan(t, c, v);
        }
        self.commit();
    }
    fn w2s(&self, origin: Pos2, p: V2) -> Pos2 {
        let d = self.doc.as_ref().unwrap();
        origin + vec2(p[0] + d.width as f32 / 2.0, d.height as f32 / 2.0 - p[1]) * self.zoom
    }
    fn s2w(&self, origin: Pos2, p: Pos2) -> V2 {
        let d = self.doc.as_ref().unwrap();
        let q = (p - origin) / self.zoom;
        [q.x - d.width as f32 / 2.0, d.height as f32 / 2.0 - q.y]
    }

    fn pick(&self, w: V2) -> Option<Id> {
        self.pick_stack(w).first().copied()
    }
    fn bone_ends(&self, id: u32) -> Option<(V2, V2, Aff)> {
        let pose = self.pose.as_ref()?;
        let b = self.doc.as_ref()?.bones.iter().find(|b| b.id == id)?;
        let w = pose.bones.get(&id)?.world;
        Some((apply(&w, 0.0, 0.0), apply(&w, b.len, 0.0), w))
    }
    fn node_handles(&self, origin: Pos2, id: Id) -> Option<(Pos2, Pos2, Pos2)> {
        if self.doc.as_ref().is_some_and(|d| d.ext.scene.cameras.contains_key(&id)) {
            return self.camera_handles(origin, id);
        }
        let p = self.pose.as_ref()?.nodes.get(id)?;
        let o = self.w2s(origin, [p.world[4], p.world[5]]);
        let r = p.world[1].atan2(p.world[0]);
        Some((o, o + vec2(-r.sin(), -r.cos()) * 64.0, o + vec2(r.cos(), -r.sin()) * 64.0))
    }

    fn add_group(&mut self) {
        let Some(doc) = self.doc.as_mut() else { return };
        let (parent, wrap) = match self.sel {
            Sel::Node(i) => (doc.nodes[i].parent, Some(i)),
            _ => (None, None),
        };
        let id = doc.nodes.len();
        let mut xf = Xf::default();
        if let Some(w) = wrap {
            xf.x = doc.nodes[w].xf.x;
            xf.y = doc.nodes[w].xf.y;
            doc.nodes[w].xf.x = 0.0;
            doc.nodes[w].xf.y = 0.0;
        }
        doc.nodes.push(Node { name: format!("Group {}", id), parent, hidden: false, xf, kind: Kind::Group { children: vec![] } });
        let siblings = match parent {
            Some(p) => {
                if let Kind::Group { children } = &mut doc.nodes[p].kind {
                    children
                } else {
                    return;
                }
            }
            None => &mut doc.roots,
        };
        if let Some(w) = wrap {
            if let Some(pos) = siblings.iter().position(|x| *x == w) {
                siblings[pos] = id;
            } else {
                siblings.push(id);
            }
            doc.nodes[w].parent = Some(id);
            if let Kind::Group { children } = &mut doc.nodes[id].kind {
                children.push(w);
            }
        } else {
            siblings.push(id);
        }
        self.sel = Sel::Node(id);
        self.commit();
    }
    fn move_in_parent(&mut self, id: Id, dir: i32) {
        let Some(doc) = self.doc.as_mut() else { return };
        let parent = doc.nodes[id].parent;
        let siblings = match parent {
            Some(p) => {
                if let Kind::Group { children } = &mut doc.nodes[p].kind {
                    children
                } else {
                    return;
                }
            }
            None => &mut doc.roots,
        };
        if let Some(i) = siblings.iter().position(|x| *x == id) {
            let j = i as i32 + dir;
            if j >= 0 && (j as usize) < siblings.len() {
                siblings.swap(i, j as usize);
            }
        }
        self.commit();
    }
    fn ungroup(&mut self, id: Id) {
        let Some(doc) = self.doc.as_mut() else { return };
        if id >= doc.nodes.len() || doc.ext.scene.cameras.contains_key(&id) {
            return;
        }
        let Kind::Group { children } = &doc.nodes[id].kind else { return };
        let kids = children.clone();
        let parent = doc.nodes[id].parent;
        let rest = doc.eval_pose(None, 0.0);
        let ipw = inv(&parent.map_or(IDENT, |p| rest.nodes[p].world));
        for &k in &kids {
            let d = decompose(&mul(&ipw, &rest.nodes[k].world));
            let n = &mut doc.nodes[k];
            n.parent = parent;
            n.xf.x = d.x;
            n.xf.y = d.y;
            n.xf.rot = d.rot;
            n.xf.sx = d.sx;
            n.xf.sy = d.sy;
        }
        if let Kind::Group { children } = &mut doc.nodes[id].kind {
            children.clear();
        }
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
        let at = sib.iter().position(|x| *x == id).unwrap_or(sib.len());
        sib.retain(|x| *x != id);
        let at = at.min(sib.len());
        for (k, c) in kids.iter().enumerate() {
            sib.insert(at + k, *c);
        }
        doc.nodes[id].parent = None;
        doc.ext.deform.remove(&id);
        doc.ext.groups.remove(&id);
        doc.ext.rigx.switches.remove(&id);
        doc.ext.locked.remove(&id);
        doc.ext.scene.attach.remove(&id);
        doc.ext.masks.retain(|m| m.target != id);
        for a in &mut doc.anims {
            a.nodes.remove(&id);
        }
        let n = kids.len();
        self.set_items(kids, vec![], None);
        self.status = crate::pl(format!("Ungrouped: {n} item(s) moved up (Ctrl+Z undoes)"));
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
        self.commit();
    }
    fn create_bone(&mut self, head: V2, tail: V2, parent: Option<u32>) {
        let (Some(doc), Some(pose)) = (self.doc.as_mut(), self.pose.as_ref()) else { return };
        let pw = parent.and_then(|p| pose.bones.get(&p)).map_or(IDENT, |b| b.world);
        let iv = inv(&pw);
        let lh = apply(&iv, head[0], head[1]);
        let dir = [tail[0] - head[0], tail[1] - head[1]];
        let ld = [iv[0] * dir[0] + iv[2] * dir[1], iv[1] * dir[0] + iv[3] * dir[1]];
        let id = doc.new_id();
        let n = doc.bones.len() + 1;
        if !self.bind_set.is_empty() {
            self.bind_set.insert(id);
        }
        let name = {
            let taken = |s: &str| doc.bones.iter().any(|b| b.name == s);
            match parent.and_then(|p| doc.bones.iter().find(|b| b.id == p)).map(|b| b.name.clone()) {
                Some(pn) => {
                    let (base, k) = match pn.rsplit_once('_') {
                        Some((b, d)) if !b.is_empty() && d.parse::<u32>().is_ok() => (b.to_string(), d.parse::<u32>().unwrap_or(1)),
                        _ => (pn.clone(), 1),
                    };
                    let mut k = k + 1;
                    while taken(&format!("{base}_{k}")) {
                        k += 1;
                    }
                    format!("{base}_{k}")
                }
                None => {
                    let mut k = n;
                    while taken(&format!("bone{k}")) {
                        k += 1;
                    }
                    format!("bone{k}")
                }
            }
        };
        doc.bones.push(Bone {
            id,
            name,
            parent,
            x: lh[0],
            y: lh[1],
            rot: ld[1].atan2(ld[0]).to_degrees(),
            sx: 1.0,
            sy: 1.0,
            len: dir[0].hypot(dir[1]) / pw[0].hypot(pw[1]).max(1e-6),
            phys: Default::default(),
        });
        self.sel = Sel::Bone(id);
        bump_rev();
        self.refresh_pose();
        let g = self.refresh_deform_groups(Some(id));
        if g > 0 {
            self.status = crate::pl(format!("New bone joined {g} deform group(s): re-skinned"));
            self.refresh_pose();
        }
        self.commit();
    }
    fn pivot_at_world(&mut self, id: Id, w: V2) {
        let (Some(doc), Some(pose)) = (&self.doc, &self.pose) else { return };
        let Some(l) = doc.layer(id) else { return };
        if id >= pose.nodes.len() {
            return;
        }
        let loc = apply(&inv(&pose.nodes[id].world), w[0], w[1]);
        let (px, py, lw, lh) = (l.pivot[0], l.pivot[1], l.w as f32, l.h as f32);
        self.set_pivot(id, loc[0] / lw + px, loc[1] / lh + py);
    }
    fn set_pivot(&mut self, id: Id, nx: f32, ny: f32) {
        let Some(doc) = self.doc.as_mut() else { return };
        if doc.anims.iter().any(|a| a.nodes.get(&id).is_some_and(|t| t.animates_trs())) {
            self.status = "Move the pivot before animating this layer (it has keys)".into();
            return;
        }
        let Some(l) = doc.layer(id) else { return };
        let (w, h, pv) = (l.w as f32, l.h as f32, l.pivot);
        let (lx, ly) = ((nx - pv[0]) * w, (ny - pv[1]) * h);
        let rest = doc.eval_pose(None, 0.0);
        let np = &rest.nodes[id];
        let wp = apply(&np.world, lx, ly);
        let lp = apply(&inv(&np.parent_world), wp[0], wp[1]);
        if let Some(l) = doc.layer_mut(id) {
            l.pivot = [nx, ny];
            l.bind = None;
        }
        doc.nodes[id].xf.x = lp[0];
        doc.nodes[id].xf.y = lp[1];
        self.refresh_pose();
        self.commit();
    }
}

impl Rig2d {
    fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let ctx = &ctx;
        self.ectx = Some(ctx.clone());
        self.poll_loading();
        let now = std::time::Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().min(0.1);
        self.last_frame = now;
        if self.loading.is_some() {
            ctx.request_repaint();
        }
        if self.playing {
            self.advance(dt);
            ctx.request_repaint();
            self.dirty = true;
        }
        if let Some(doc) = self.doc.as_mut() {
            let want = if self.ext_ui.liq_preview && !(self.mode == Mode::Animate || self.playing) && !doc.ext.liquids.is_empty() {
                if self.ext_ui.liq_play {
                    self.ext_ui.liq_t += dt;
                    ctx.request_repaint();
                }
                Some(self.ext_ui.liq_t)
            } else {
                None
            };
            if doc.ext.preview_t != want {
                doc.ext.preview_t = want;
                self.dirty = true;
            } else if want.is_some() && self.ext_ui.liq_play {
                self.dirty = true;
            }
        }
        self.poll_images();
        let typing = ctx.text_edit_focused();
        let modal = self.multi.confirm || !self.qa.open_ask.is_empty();
        self.multi.mods = ctx.input(|i| i.modifiers);
        if !typing && !modal {
            if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::A)) && !self.multi.tl_hover {
                self.select_all_layers();
            }
            if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::D)) {
                self.duplicate_selection();
            }
            if ctx.input(|i| i.modifiers.command && i.modifiers.shift && i.key_pressed(egui::Key::I)) {
                self.import_images_dialog(ctx);
            }
            if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::G)) {
                self.group_selection();
            }
            if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Z)) {
                if ctx.input(|i| i.modifiers.shift) { self.do_redo() } else { self.do_undo() }
            }
            if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Y)) {
                self.do_redo();
            }
            let k = |key| ctx.input(|i| i.key_pressed(key) && !i.modifiers.command);
            if k(egui::Key::Q) {
                self.tool = Tool::Select
            }
            if k(egui::Key::B) {
                self.set_tool(Tool::Bone)
            }
            if k(egui::Key::M) {
                self.tool = Tool::Mesh
            }
            if k(egui::Key::O) {
                self.tool = Tool::Pivot
            }
            if !self.qa.simple {
                if k(egui::Key::W) {
                    self.set_tool(Tool::Weights)
                }
                if k(egui::Key::L) {
                    self.set_tool(Tool::Liquid)
                }
                if k(egui::Key::K) {
                    self.set_tool(Tool::Mask)
                }
                if k(egui::Key::J) {
                    self.set_tool(Tool::Hole)
                }
                if k(egui::Key::T) {
                    self.set_tool(Tool::Text)
                }
            }
            if k(egui::Key::H) && !self.multi.tl_hover {
                self.clean = !self.clean;
            }
            if k(egui::Key::P) {
                self.mini.on = !self.mini.on;
            }
            if k(egui::Key::Enter) && self.is_ext_tool() {
                self.ext_enter();
            }
            if ctx.input(|i| i.raw.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Tab, pressed: true, repeat: false, modifiers, .. } if !modifiers.command && !modifiers.alt))) { self.set_mode(if self.mode == Mode::Setup { Mode::Animate } else { Mode::Setup }); }
            for (n, key) in [
                egui::Key::Num1,
                egui::Key::Num2,
                egui::Key::Num3,
                egui::Key::Num4,
                egui::Key::Num5,
                egui::Key::Num6,
                egui::Key::Num7,
                egui::Key::Num8,
                egui::Key::Num9,
            ]
            .into_iter()
            .enumerate()
            {
                if k(key) && self.quick_switch(n + 1) {
                    break;
                }
            }
            if k(egui::Key::Space) {
                self.toggle_play();
            }
            if k(egui::Key::F) {
                self.fit_next = true;
            }
            if k(egui::Key::I) {
                if ctx.input(|i| i.modifiers.shift) {
                    self.key_all();
                } else {
                    self.key_selected();
                }
            }
            if k(egui::Key::Delete) || k(egui::Key::Backspace) {
                if self.xkey_delete() {
                } else {
                    self.delete_pressed();
                }
            }
            if k(egui::Key::R) && !ctx.input(|i| i.modifiers.shift) {
                self.begin_reparent();
            }
            self.qol_keys(ctx);
            if k(egui::Key::Escape) {
                if self.qa.reparent.take().is_some() {
                    self.status = "Re-parent cancelled".into();
                } else if self.sc.cam_view {
                    self.sc.cam_view = false;
                    self.dirty = true;
                } else if self.ext_cancel() {
                } else if self.tool == Tool::Bone && matches!(self.sel, Sel::Bone(_)) {
                    self.sel_only(Sel::None);
                    self.status = "Chain ended: the next bone you draw starts a new root (Esc again leaves the Bone tool)".into();
                } else if self.tool != Tool::Select {
                    self.tool = Tool::Select
                } else {
                    self.sel = Sel::None
                }
            }
        }
        self.space = ctx.input(|i| i.key_down(egui::Key::Space));
        fx_layers::tick(self, ctx);
        {
            let posing = matches!(
                self.drag,
                Some(
                    Drag::BoneHead { .. }
                        | Drag::BoneTail { .. }
                        | Drag::BoneSpin { .. }
                        | Drag::Ik { .. }
                        | Drag::Move { t: Target::Bone(_), .. }
                        | Drag::Rot { t: Target::Bone(_), .. }
                )
            );
            let want = self.x.phys_on && !posing;
            if crate::rig::phys::enabled() != want {
                crate::rig::phys::set_enabled(want);
                self.dirty = true;
            }
            crate::rig::phys::set_pose_test(if self.pose_t() < 0.0 { self.wp_bone.map(|b| (b, self.x.wp_bend)) } else { None });
        }
        if let Some(b) = Some(self.sel_items().1).filter(|b| !b.is_empty()) {
            self.qa.last_bones = b;
        } else if self.sel == Sel::None {
            self.qa.last_bones.clear();
        }
        self.sync_tick(ctx);
        self.weights_prepare();
        self.drive_tick();
        if self.pose.is_none() || self.dirty {
            if self.dirty {
                self.recompose();
            } else {
                self.refresh_pose();
            }
        }

        self.multi.tl_hover = false;
        self.multi.scene_hover = false;
        ui.painter().rect_filled(ui.max_rect(), 0.0, theme::INK0);
        egui::Panel::top("top")
            .frame(if self.mode == Mode::Animate {
                theme::bar_card().stroke(egui::Stroke::new(1.5, self.mode_col().gamma_multiply(0.75)))
            } else {
                theme::bar_card()
            })
            .show(ui, |ui| self.toolbar(ui));
        if self.has_options_bar() {
            egui::Panel::top("ext_options").frame(theme::bar_card()).show(ui, |ui| self.ext_options_bar(ui));
        }
        self.status_bar(ui);
        let (w, h) = (ui.available_width(), ui.available_height());
        let mc = self.mode_col();
        let recording = self.mode == Mode::Animate;
        let mcard = || if recording { theme::card().stroke(egui::Stroke::new(1.5, mc.gamma_multiply(0.75))) } else { theme::card() };
        egui::Panel::bottom("timeline")
            .default_size((h * 0.3).clamp(170.0, 360.0))
            .min_size(140.0)
            .max_size((h * 0.55).max(160.0))
            .frame(mcard().inner_margin(egui::Margin::same(6)))
            .show(ui, |ui| {
                self.timeline(ui);
            });
        egui::Panel::left("layers")
            .default_size((w * 0.24).clamp(230.0, 360.0))
            .min_size(200.0)
            .max_size((w * 0.32).max(220.0))
            .frame(mcard())
            .show(ui, |ui| crate::theme::fixed_panel(ui, |ui| self.layers_panel(ui)));
        egui::Panel::right("inspector")
            .default_size((w * 0.22).clamp(240.0, 320.0))
            .min_size(220.0)
            .max_size((w * 0.3).max(240.0))
            .frame(mcard())
            .show(ui, |ui| {
                crate::theme::fixed_panel(ui, |ui| {
                    egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| self.inspector(ui));
                })
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(theme::INK0).inner_margin(egui::Margin::same(5)))
            .show(ui, |ui| self.canvas(ui));
        self.assets_window(ctx);
        self.confirm_dialog(ctx);
        self.open_ask_dialog(ctx);
        self.drive_window(ctx);
        self.export_window(ctx);
        if self.dirty {
            ctx.request_repaint();
        }
    }
}

impl Rig2d {
    fn scenario(&mut self) {
        let Some(doc) = &self.doc else { return };
        let ids: Vec<Id> = doc.nodes.iter().enumerate().filter(|(_, n)| matches!(n.kind, Kind::Layer(_))).map(|(i, _)| i).collect();
        if ids.len() < 2 {
            return;
        }
        self.refresh_pose();
        self.create_bone([0.0, -700.0], [0.0, -100.0], None);
        let root = if let Sel::Bone(b) = self.sel { b } else { return };
        self.create_bone([0.0, -100.0], [0.0, 500.0], Some(root));
        let all: Vec<u32> = self.doc.as_ref().unwrap().bones.iter().map(|b| b.id).collect();
        let top = ids[ids.len() - 1];
        if let Some(d) = self.doc.as_mut() {
            d.auto_bind(top, &all, 2.0);
        }
        if let Some(d) = self.doc.as_mut() {
            let fid = d.new_id();
            if let Some(l) = d.layer_mut(ids[0]) {
                l.fx.push(Fx::new(fid, "wind"));
            }
            let fid = d.new_id();
            if let Some(l) = d.layer_mut(ids[1]) {
                l.fx.push(Fx::new(fid, "breathe"));
            }
        }
        self.set_mode(Mode::Animate);
        self.sel = Sel::Bone(all[1]);
        for (t, r) in [(0.0, 0.0), (1.0, 25.0), (2.0, 0.0)] {
            self.t = t;
            self.refresh_pose();
            self.set_chan(Target::Bone(all[1]), Chan::Rot, r);
        }
        self.t = 1.0;
        self.sel = Sel::Bone(all[1]);
        self.commit();
        self.dirty = true;
        self.refresh_pose();
        self.status = format!("scenario: {} bones, bound layer {}, anim keys set", all.len(), top);
        if crate::dev_env("KILN_ONION").is_ok() {
            let big = {
                let d = self.doc.as_ref().unwrap();
                let mut v = ids.clone();
                v.sort_by_key(|i| std::cmp::Reverse(d.layer(*i).map_or(0, |l| l.w * l.h)));
                v
            };
            for l in [big[0]] {
                for (t, r) in [(0.0, 0.0), (1.0, 40.0)] {
                    self.t = t;
                    self.refresh_pose();
                    self.set_chan(Target::Node(l), Chan::Rot, r);
                }
            }
            self.onion = true;
            self.onion_n = 3;
            self.onion_a = 0.6;
            self.t = 0.5;
            self.refresh_pose();
            self.dirty = true;
        }
        if crate::dev_env("KILN_EXT").is_ok() {
            self.scenario_ext();
        }
        if crate::dev_env("KILN_WEIGHTS").is_ok() {
            self.scenario_weights(&all);
        }
        if crate::dev_env("KILN_ASSETS").is_ok() {
            self.scenario_assets();
        }
        if crate::dev_env("KILN_SCENE").is_ok() {
            self.scenario_scene(&all, &ids);
        }
        if let Ok(dir) = crate::dev_env("KILN_EXPORT_DIR") {
            let d = self.doc.as_ref().unwrap();
            let anim = d.anims.first().cloned();
            match export::glb(&self.gpu, d, 100.0, false) {
                Ok((n, b, note)) => {
                    let _ = std::fs::write(format!("{dir}/{n}"), &b);
                    println!("glb: {} bytes - {note}", b.len());
                }
                Err(e) => println!("glb failed: {e}"),
            }
            for fm in Format::ALL {
                match export::anim_image(&mut self.comp, d, anim.as_ref(), 0.25, fm) {
                    Ok((n, b, note)) => {
                        let _ = std::fs::write(format!("{dir}/{n}{}", if fm == Format::Apng { ".png" } else { "" }), &b);
                        println!("{n}: {} bytes - {note}", b.len());
                    }
                    Err(e) => println!("anim image failed: {e}"),
                }
            }
            for frames in [false, true] {
                match export::sheet(&self.gpu, &mut self.comp, d, anim.as_ref(), 0.25, frames) {
                    Ok((n, b, note)) => {
                        let _ = std::fs::write(format!("{dir}/{n}"), &b);
                        println!("{n}: {} bytes - {note}", b.len());
                    }
                    Err(e) => println!("sheet failed: {e}"),
                }
            }
        }
    }
    fn scenario_weights(&mut self, all: &[u32]) {
        let big = {
            let d = self.doc.as_ref().unwrap();
            (0..d.nodes.len()).filter(|i| d.layer(*i).is_some()).max_by_key(|i| d.layer(*i).map_or(0, |l| l.w * l.h)).unwrap()
        };
        let g = self.gpu.clone();
        if let Some(d) = self.doc.as_mut() {
            d.auto_bind(big, all, 2.0);
            if let Some(l) = d.layer_mut(big) {
                let full = l.geo.n_idx;
                l.mesh.tight = true;
                l.rebuild_geo(&g);
                println!(
                    "tight mesh: {} cols x {} rows, indices {} -> {} ({} of {} cells kept)",
                    l.mesh.cols,
                    l.mesh.rows,
                    full,
                    l.geo.n_idx,
                    l.mesh.keep.iter().filter(|k| **k).count(),
                    l.mesh.keep.len()
                );
            }
        }
        self.sel = Sel::Node(big);
        self.wp_bone = Some(all[1]);
        self.tool = Tool::Weights;
        self.wp_radius = 120.0;
        self.mode = Mode::Setup;
        self.playing = false;
        self.dirty = true;
        self.recompose();
        let origin = Pos2::ZERO;
        let verts = self.layer_world.iter().find(|(i, _)| *i == big).map(|(_, v)| v.clone()).unwrap();
        let c = self.w2s(origin, verts[verts.len() / 2]);
        let sum = |me: &Self| {
            let b = me.doc.as_ref().unwrap().layer(big).unwrap().bind.as_ref().unwrap().clone();
            let slot = b.bones.iter().position(|x| *x == all[1]);
            let mut t = 0.0f32;
            for v in 0..b.wt.len() / 4 {
                for k in 0..4 {
                    if Some(b.idx[v * 4 + k] as usize) == slot {
                        t += b.wt[v * 4 + k];
                    }
                }
            }
            t
        };
        let normalised = |me: &Self| {
            let b = me.doc.as_ref().unwrap().layer(big).unwrap().bind.as_ref().unwrap().clone();
            (0..b.wt.len() / 4).all(|v| ((0..4).map(|k| b.wt[v * 4 + k]).sum::<f32>() - 1.0).abs() < 1e-3)
        };
        let s0 = sum(self);
        self.wp_mode = 0;
        for _ in 0..3 {
            self.paint_weights(origin, c);
        }
        let s1 = sum(self);
        self.wp_mode = 1;
        for _ in 0..6 {
            self.paint_weights(origin, c);
        }
        let s2 = sum(self);
        self.wp_mode = 2;
        for _ in 0..3 {
            self.paint_weights(origin, c);
        }
        let s3 = sum(self);
        println!(
            "weight brush on bone {}: total weight before {:.2}, after add {:.2}, after subtract {:.2}, after smooth {:.2}, all vertices normalised: {}",
            all[1],
            s0,
            s1,
            s2,
            s3,
            normalised(self)
        );
        self.wp_mode = 0;
        for _ in 0..4 {
            self.paint_weights(origin, c);
        }
        self.commit();
        self.recompose();
        match export::glb(&self.gpu, self.doc.as_ref().unwrap(), 100.0, false) {
            Ok((_, b, note)) => println!("glb with tight + painted layer: {} bytes - {note}", b.len()),
            Err(e) => println!("glb failed: {e}"),
        }
        let g = self.gpu.clone();
        let r = self.doc.as_mut().unwrap().set_contour(&g, big, 3.0, 0.0, 2.0);
        println!("contour mesh: {:?}", r.as_ref().map(|c| *c).map_err(|e| e.to_string()));
        self.apply_phys_preset(all[0], "Hair / tail");
        self.recompose();
        match export::glb(&self.gpu, self.doc.as_ref().unwrap(), 100.0, false) {
            Ok((_, b, note)) => println!("glb with contour mesh + physics: {} bytes - {note}", b.len()),
            Err(e) => println!("glb failed: {e}"),
        }
    }
    fn scenario_assets(&self) {
        let t0 = std::time::Instant::now();
        let list = Tab::assets(self);
        println!("library assets: {} offered in {:.1} ms (cheap poll)", list.len(), t0.elapsed().as_secs_f32() * 1000.0);
        for a in &list {
            let t0 = std::time::Instant::now();
            let f = (a.files)();
            println!(
                "  asset '{}' [{}] -> {} file(s): {} in {:.0} ms",
                a.name,
                a.detail,
                f.len(),
                f.iter().map(|(n, b)| format!("{n}({}KB)", b.len() / 1024)).collect::<Vec<_>>().join(", "),
                t0.elapsed().as_secs_f32() * 1000.0
            );
        }
    }
    fn open_dialog(&mut self, ctx: &egui::Context) {
        if self.pick_rx.is_none() {
            self.pick_rx = Some(super::dialog_thread(ctx, || {
                crate::tabs::fd::Dialog::new()
                    .add_filter("Layered images and rigs", &["clip", "psd", "psb", "png", "jpg", "glb", "gltf"])
                    .pick_file()
            }));
        }
    }
    fn set_tool(&mut self, t: Tool) {
        if t == Tool::Bone && self.mode == Mode::Animate {
            self.set_mode(Mode::Setup);
            self.nudge("Switched to Setup: bones are drawn in Setup (Tab goes back to Animate)", Some(Mode::Animate));
        }
        self.tool = t;
    }
    fn set_mode(&mut self, m: Mode) {
        self.mode = m;
        if m == Mode::Animate {
            self.ensure_anim();
            self.tool = Tool::Select;
        } else {
            self.playing = false;
            if self.tool == Tool::Bone {
                self.tool = Tool::Select;
            }
        }
        self.x.ksel.clear();
        self.dirty = true;
        self.refresh_pose();
    }
    pub(super) fn mode_col(&self) -> egui::Color32 {
        if self.mode == Mode::Animate { egui::Color32::from_rgb(225, 64, 52) } else { theme::TEAL }
    }
    pub(super) fn playhead_locked(&mut self) -> bool {
        if self.mode == Mode::Setup {
            self.nudge(
                "Setup edits the rest pose, so the playhead is locked. Switch to Animate (Tab) to scrub and key",
                Some(Mode::Animate),
            );
            true
        } else {
            false
        }
    }
    fn toggle_play(&mut self) {
        if !self.playing && self.mode == Mode::Setup {
            self.set_mode(Mode::Animate);
            self.nudge("Playing switched to Animate (Tab goes back to Setup)", Some(Mode::Setup));
        }
        self.playing = !self.playing;
        if self.playing {
            if self.cur_anim().is_some_and(|a| self.t >= a.length - 1e-4) {
                self.t = 0.0;
            }
            if let Some(a) = self.cur_anim() {
                crate::sfx::trigger(&a.sfx, self.t - 1e-4, self.t, a.length);
            }
        } else {
            crate::sfx::play::stop();
        }
        self.dirty = true;
    }
    fn advance(&mut self, dt: f32) {
        let (len, looping) = self.cur_anim().map_or((0.0, true), |a| (a.length, a.looping));
        let from = self.t;
        self.t += dt * self.qa.speed;
        if len > 0.0 && self.t >= len {
            if looping {
                self.t %= len;
            } else {
                self.t = len;
                self.playing = false;
            }
        }
        if let Some(a) = self.cur_anim() {
            crate::sfx::trigger(&a.sfx, from, self.t, len);
        }
    }

    fn layers_panel(&mut self, ui: &mut egui::Ui) {
        if ui.ui_contains_pointer() {
            self.multi.scene_hover = true;
        }
        ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 2.0; ui.heading("Layers");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::tool_button(ui, "delete", false, "Delete", "Del", "Delete the selected layers and groups (the same key works anywhere in this tab). In Animate mode you are asked first.").clicked() { self.request_delete(); }
                if theme::tool_button(ui, "duplicate", false, "Duplicate", "Ctrl+D", "Copy the selected layers or groups.").clicked() { self.duplicate_selection(); }
                if theme::tool_button(ui, "assets", false, "Import images", "Ctrl+Shift+I", "Add PNG / JPG / WebP pictures to this rig as new layers (above the selected layer). You can also drop image files on the window.").clicked() { self.import_images_dialog(ui.ctx()); }
                if theme::tool_button(ui, "fxlayer", false, "Add effect layer", "", "Effect layer: applies a Screen FX stack (god rays, rain, bloom...) to everything below it.").clicked() { fx_layers::add_effect_layer(self); }
                if theme::tool_button(ui, "group", false, "Group", "Ctrl+G", "Put the selected layers into a new group. With nothing selected, adds an empty group.").clicked() { self.group_selection(); }
                if theme::tool_button(ui, "switch", false, "Swap set", "", "Swap set: wraps the selected layer or group as one of several options of which only one is shown (mouths, hands, eyes). Hold Shift to make every neighbouring layer an option too. With nothing selected: an empty swap set.").clicked() { let sibs = ui.input(|i| i.modifiers.shift) || self.dr.wrap_sibs; self.new_switch(sibs); }
            });
        });
        let lh = ui.available_height() * 0.62;
        theme::scroll_list(ui, "layers_scroll", lh, |ui| {
            if let Some(d) = &self.doc {
                let roots = d.roots.clone();
                self.layer_tree(ui, roots);
            }
        });
        self.apply_layer_drop();
        ui.separator();
        ui.horizontal(|ui| {
            ui.heading("Bones");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::tool_button(
                    ui,
                    "delete",
                    false,
                    "Delete bones",
                    "Del",
                    "Delete the selected bones and their children (selected layers are kept).",
                )
                .clicked()
                {
                    let b = self.sel_items().1;
                    if !b.is_empty() {
                        self.set_items(vec![], b, None);
                        self.request_delete();
                    }
                }
            });
        });
        let bh = ui.available_height();
        theme::scroll_list(ui, "bones_scroll", bh, |ui| {
            self.bones_list(ui);
        });
    }
    fn layer_tree(&mut self, ui: &mut egui::Ui, ids: Vec<Id>) {
        let sn = self.sel_items().0;
        self.layer_tree_ui(ui, ids, &sn);
    }

    fn canvas(&mut self, ui: &mut egui::Ui) {
        if self.doc.is_none() {
            self.empty_state(ui);
            return;
        }
        let (resp, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
        crate::wallpaper::exclude(resp.rect);
        let rect = resp.rect;
        if resp.hovered() {
            self.multi.scene_hover = true;
        }
        if self.camera_view_active() {
            self.camera_view_canvas(ui, &resp, &painter);
            return;
        }
        let Some(doc) = &self.doc else { return };
        let dsz = vec2(doc.width as f32, doc.height as f32);
        if self.fit_next {
            self.zoom = (rect.width() / dsz.x).min(rect.height() / dsz.y) * 0.95;
            self.pan = (rect.size() - dsz * self.zoom) / 2.0;
            self.fit_next = false;
        }
        if resp.hovered() {
            let sc = ui.input(|i| i.smooth_scroll_delta.y);
            if sc != 0.0 {
                if let Some(m) = resp.hover_pos() {
                    let f = (sc * 0.0015).exp();
                    let before = (m - rect.min - self.pan) / self.zoom;
                    self.zoom = (self.zoom * f).clamp(0.01, 64.0);
                    self.pan = m - rect.min - before * self.zoom;
                }
            }
        }
        let origin = rect.min + self.pan;
        let vm = self.s2w(origin, rect.center());
        self.multi.view_mid = vm;
        let dr = Rect::from_min_size(origin, dsz * self.zoom);
        if let Some(id) = self.tex_id {
            painter.image(id, dr, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }

        let fx_took = fx_layers::light_interact(self, ui, &resp, origin)
            || self.drive_canvas_interact(ui, &resp, origin)
            || self.x2_interact(ui, &resp, origin)
            || self.text_interact(ui, &resp, origin);
        let ptr = resp.interact_pointer_pos().or(resp.hover_pos());
        if fx_took {
        } else if resp.drag_started() {
            let panning = ui.input(|i| i.pointer.middle_down() || i.pointer.secondary_down()) || self.space;
            if let (false, Some(p)) = (panning, ptr) {
                let p = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos()).unwrap_or(p);
                self.drag_begin(origin, p);
            } else {
                self.drag = Some(Drag::Pan);
            }
        } else if resp.double_clicked() && self.is_ext_tool() {
            self.ext_double_click();
        } else if resp.clicked() && self.tool != Tool::Bone {
            if let Some(p) = resp.interact_pointer_pos() {
                self.click(origin, p);
            }
        } else if resp.clicked() && self.tool == Tool::Bone {
            if let Some(p) = resp.interact_pointer_pos() {
                if self.reparent_click(origin, p) {
                } else {
                    match self.hit_bone(origin, p) {
                        Some(b) => self.sel_only(Sel::Bone(b)),
                        None => self.sel_only(Sel::None),
                    }
                }
            }
        }
        if resp.dragged() && !fx_took {
            if let Some(p) = resp.interact_pointer_pos() {
                let d = resp.drag_delta();
                self.drag_move(origin, p, d);
            }
        }
        if resp.drag_stopped() && !fx_took {
            self.drag_end();
        }

        self.mini_preview(ui.ctx(), rect);
        self.mode_overlay(ui, rect);
        if self.clean {
            if let Some(a) = resp.dnd_release_payload::<assets::AssetDrag>() {
                if let Some(p) = ui.ctx().pointer_interact_pos().or(resp.hover_pos()) {
                    let w = self.s2w(origin, p);
                    if let Some(t) = self.ext_ui.shared.iter().find(|t| t.id == a.0).cloned() {
                        self.asset_add_layer(&t, Some(w));
                    }
                }
            }
            return;
        }
        if self.doc.is_none() {
            return;
        }
        let Some(pose) = &self.pose else { return };
        let hov = resp.hover_pos();
        self.mesh_overlay(&painter, origin, hov);
        if self.tool == Tool::Weights {
            self.weights_overlay(&painter, origin);
        }
        if self.doc.is_none() {
            return;
        }
        let bsel = self.sel_items().1;
        if self.show_bones {
            let related = self.bones_of_selection();
            if self.tool != Tool::Weights && self.drag.is_none() {
                for &b in &bsel {
                    let c = images::bone_color(b);
                    for id in self.layers_of_bone(b) {
                        if let Some(bb) = self.node_screen_bounds(origin, id) {
                            painter.rect_filled(bb, 0.0, c.gamma_multiply(0.06));
                            painter.rect_stroke(bb, 0.0, Stroke::new(1.4, c.gamma_multiply(0.9)), egui::StrokeKind::Outside);
                        }
                    }
                }
            }
            let rig_tool = matches!(self.tool, Tool::Bone | Tool::Weights);
            let hb = resp.hover_pos().and_then(|p| self.hit_bone(origin, p));
            let Some(doc) = &self.doc else { return };
            for b in &doc.bones {
                let Some((h, t, _)) = self.bone_ends(b.id) else { continue };
                let (hs, ts) = (self.w2s(origin, h), self.w2s(origin, t));
                let l = (ts - hs).length().max(1.0);
                let wd = (l * 0.14).clamp(3.0, 11.0);
                let dir = (ts - hs) / l;
                let nrm = vec2(-dir.y, dir.x);
                let m = hs + (ts - hs) * 0.18;
                let sel = bsel.contains(&b.id);
                let rel = related.contains(&b.id);
                let c = images::bone_color(b.id);
                let quiet = !rig_tool && !sel && !rel && hb != Some(b.id);
                let fill = if sel {
                    c
                } else if rel {
                    c.gamma_multiply(0.95)
                } else if hb == Some(b.id) {
                    c.gamma_multiply(0.85)
                } else if quiet {
                    c.gamma_multiply(0.12)
                } else if !related.is_empty() {
                    c.gamma_multiply(0.28)
                } else {
                    c.gamma_multiply(0.72)
                };
                let stroke = if sel {
                    Stroke::new(2.0, Color32::WHITE)
                } else if rel {
                    Stroke::new(1.6, Color32::WHITE.gamma_multiply(0.85))
                } else if quiet {
                    Stroke::new(1.0, c.gamma_multiply(if related.is_empty() { 0.55 } else { 0.25 }))
                } else {
                    Stroke::new(1.0, Color32::from_rgb(22, 17, 16))
                };
                painter.add(egui::Shape::convex_polygon(vec![hs, m + nrm * wd, ts, m - nrm * wd], fill, stroke));
                if sel {
                    painter.circle_filled(hs, 5.0, Color32::WHITE);
                    painter.circle_filled(ts, 5.0, Color32::WHITE);
                } else {
                    painter.circle_filled(hs, 2.5, c);
                }
            }
        }
        let Some(doc) = &self.doc else { return };
        if let (Sel::Node(id), true) = (self.sel, self.sel_count() < 2) {
            if let Some((o, r, s)) = self.node_handles(origin, id) {
                let col = if matches!(doc.nodes[id].kind, Kind::Group { .. }) { Color32::from_rgb(229, 140, 255) } else { accent() };
                painter.line_segment([o - vec2(10.0, 0.0), o + vec2(10.0, 0.0)], Stroke::new(1.5, col));
                painter.line_segment([o - vec2(0.0, 10.0), o + vec2(0.0, 10.0)], Stroke::new(1.5, col));
                if self.tool == Tool::Select {
                    painter.line_segment([o, r], Stroke::new(1.0, col));
                    painter.line_segment([o, s], Stroke::new(1.0, col));
                    painter.circle_filled(r, 6.0, col);
                    painter.rect_filled(Rect::from_center_size(s, vec2(10.0, 10.0)), 0.0, col);
                }
            }
        }
        if self.tool == Tool::Weights {
            if let Some(p) = resp.hover_pos().or(ptr) {
                painter.circle_stroke(p, self.wp_radius, Stroke::new(1.5, accent()));
            }
        }
        if let Some(Drag::BoneDraw { head, tail, parent }) = &self.drag {
            painter.line_segment([self.w2s(origin, *head), self.w2s(origin, *tail)], Stroke::new(2.0, accent()));
            self.chain_anchor_overlay(&painter, origin, *parent, Some(self.w2s(origin, *head)));
        } else if self.tool == Tool::Bone && self.drag.is_none() {
            if let Sel::Bone(b) = self.sel {
                if !self.multi.mods.alt {
                    self.chain_anchor_overlay(&painter, origin, Some(b), resp.hover_pos());
                }
            }
        }
        self.bone_labels(&painter, origin);
        fx_layers::light_overlay(self, &painter, origin);
        self.drive_canvas_overlay(&painter, origin);
        self.selection_overlay(&painter, origin);
        let _ = pose;
        self.ext_overlay(&painter, origin, resp.hover_pos());
        self.x2_overlay(&painter, origin);
        self.camera_overlay(&painter, origin);
        self.text_overlay(ui, &painter, origin);
        if let Some(Drag::Pivot { w, .. }) = &self.drag {
            let p = self.w2s(origin, *w);
            painter.circle_stroke(p, 6.0, Stroke::new(2.0, theme::EMBER_HI));
            painter.line_segment([p - vec2(12.0, 0.0), p + vec2(12.0, 0.0)], Stroke::new(1.5, theme::EMBER_HI));
            painter.line_segment([p - vec2(0.0, 12.0), p + vec2(0.0, 12.0)], Stroke::new(1.5, theme::EMBER_HI));
        }
        if self.drag.is_none() && !resp.dragged() {
            self.action_bar(ui, origin, rect);
            self.canvas_bar(ui, origin, rect);
        }
        self.smart_overlay(&painter, origin, resp.hover_pos().or(ptr));
        if let Some(a) = resp.dnd_release_payload::<assets::AssetDrag>() {
            if let Some(p) = ui.ctx().pointer_interact_pos().or(resp.hover_pos()) {
                let w = self.s2w(origin, p);
                if let Some(t) = self.ext_ui.shared.iter().find(|t| t.id == a.0).cloned() {
                    self.asset_add_layer(&t, Some(w));
                }
            }
        }
    }

    fn click(&mut self, origin: Pos2, p: Pos2) {
        if self.reparent_click(origin, p) {
            return;
        }
        let w = self.s2w(origin, p);
        match self.tool {
            Tool::Liquid | Tool::Mask | Tool::Hole | Tool::Text => self.ext_click(origin, p),
            Tool::Pivot => {
                if let Sel::Node(id) = self.sel {
                    self.pivot_at_world(id, w);
                }
            }
            Tool::Weights => {
                if let Some(b) = self.hit_bone(origin, p) {
                    self.wp_bone = Some(b);
                    return;
                }
                if let Sel::Node(id) = self.sel {
                    if self.wp_bone.is_some()
                        && self.doc.as_ref().is_some_and(|d| d.layer(id).is_some_and(|l| l.bind.is_some()))
                        && self.pick(w) == Some(id)
                    {
                        self.paint_weights(origin, p);
                        self.commit();
                        return;
                    }
                }
                self.canvas_select(self.pick(w).map(Sel::Node));
            }
            _ => {
                let hit = self.hit_item(origin, p, w);
                self.canvas_select(hit);
            }
        }
    }
    fn hit_bone(&self, origin: Pos2, p: Pos2) -> Option<u32> {
        let doc = self.doc.as_ref()?;
        let (mut best, mut bd) = (None, 9.0f32);
        for b in &doc.bones {
            if self.bone_locked(b.id) {
                continue;
            }
            if let Some((h, t, _)) = self.bone_ends(b.id) {
                let (a, c) = (self.w2s(origin, h), self.w2s(origin, t));
                let d = seg_dist(p, a, c);
                if d < bd {
                    bd = d;
                    best = Some(b.id);
                }
            }
        }
        best
    }
    fn drag_begin(&mut self, origin: Pos2, p: Pos2) {
        if self.reparent_click(origin, p) {
            return;
        }
        let w = self.s2w(origin, p);
        match self.tool {
            Tool::Liquid | Tool::Mask | Tool::Hole | Tool::Text => self.ext_drag_begin(origin, p),
            Tool::Bone => {
                if self.mode == Mode::Animate {
                    self.nudge("Bones are drawn in Setup", Some(Mode::Setup));
                    return;
                }
                let (mut head, mut parent) = (w, None);
                if !self.multi.mods.alt {
                    if let Sel::Bone(b) = self.sel {
                        if self.bone_ends(b).is_some() {
                            parent = Some(b);
                        }
                        if let Some((_, t, _)) = self.bone_ends(b) {
                            if (self.w2s(origin, t) - p).length() < 24.0 {
                                head = t;
                            }
                        }
                    }
                }
                self.drag = Some(Drag::BoneDraw { head, tail: head, parent });
            }
            Tool::Weights => {
                if let Sel::Node(id) = self.sel {
                    if self.wp_bone.is_some() && self.doc.as_ref().is_some_and(|d| d.layer(id).is_some_and(|l| l.bind.is_some())) {
                        self.drag = Some(Drag::Paint);
                        self.paint_weights(origin, p);
                        return;
                    }
                }
                self.status =
                    "Weights: select a skinned layer, pick the bone in the tool bar (or click a bone), then drag over the mesh".into();
                self.drag = Some(Drag::Pan);
            }
            Tool::Mesh => self.mesh_drag_begin(origin, p),
            _ => {
                if self.multi_drag_begin(origin, p, w) {
                    return;
                }
                match if self.sel_count() < 2 { self.sel } else { Sel::None } {
                    Sel::Node(id) => {
                        if let Some((o, r, s)) = self.node_handles(origin, id) {
                            let t = Target::Node(id);
                            let locked =
                                self.node_locked(id) || (self.mode == Mode::Animate && self.doc.as_ref().is_some_and(|d| d.is_bound(id)));
                            if !locked {
                                if (p - r).length() < 10.0 {
                                    self.drag = Some(Drag::Rot { t, rot0: self.cur_val(t, Chan::Rot), a0: (o.y - p.y).atan2(p.x - o.x) });
                                    return;
                                }
                                if (p - s).length() < 10.0 {
                                    self.drag = Some(Drag::Scale {
                                        t,
                                        sx0: self.cur_val(t, Chan::Sx),
                                        sy0: self.cur_val(t, Chan::Sy),
                                        d0: (p - o).length().max(1.0),
                                    });
                                    return;
                                }
                                if (p - o).length() < 12.0 {
                                    if self.multi.mods.alt && self.doc.as_ref().is_some_and(|d| d.layer(id).is_some()) {
                                        self.drag = Some(Drag::Pivot { id, w });
                                        return;
                                    }
                                    self.begin_move(t, w);
                                    return;
                                }
                            }
                        }
                    }
                    Sel::Bone(id) => {
                        if let (false, Some((h, t, _))) = (self.bone_locked(id), self.bone_ends(id)) {
                            let (hs, ts) = (self.w2s(origin, h), self.w2s(origin, t));
                            if (p - ts).length() < 10.0 && self.qa.ik && self.mode == Mode::Animate {
                                self.drag = Some(Drag::Ik { id });
                                return;
                            }
                            if (p - ts).length() < 10.0 {
                                self.drag = Some(Drag::BoneTail {
                                    id,
                                    rot0: self.cur_val(Target::Bone(id), Chan::Rot),
                                    a0: (w[1] - h[1]).atan2(w[0] - h[0]),
                                });
                                return;
                            }
                            if (p - hs).length() < 10.0 {
                                self.drag = Some(Drag::BoneHead { id });
                                return;
                            }
                        }
                    }
                    Sel::None => {}
                }
                if self.show_bones {
                    if let Some(b) = self.hit_bone(origin, p) {
                        self.sel_only(Sel::Bone(b));
                        if let Some((h, _, _)) = self.bone_ends(b) {
                            self.drag = Some(if self.multi.mods.alt {
                                Drag::BoneHead { id: b }
                            } else if self.qa.ik && self.mode == Mode::Animate {
                                Drag::Ik { id: b }
                            } else {
                                Drag::BoneSpin {
                                    id: b,
                                    rot0: self.cur_val(Target::Bone(b), Chan::Rot),
                                    a0: (w[1] - h[1]).atan2(w[0] - h[0]),
                                }
                            });
                        }
                        return;
                    }
                }
                if let Some(cid) = self.camera_hit(origin, p) {
                    self.sel = Sel::Node(cid);
                    self.begin_move(Target::Node(cid), w);
                    return;
                }
                if let Some(id) = self.pick(w) {
                    self.sel = Sel::Node(id);
                    if self.mode == Mode::Animate && self.doc.as_ref().is_some_and(|d| d.is_bound(id)) {
                        self.nudge(
                            "This layer is skinned to bones: in Animate, drag its bones to pose it (move the layer itself in Setup)",
                            Some(Mode::Setup),
                        );
                        return;
                    }
                    self.begin_move(Target::Node(id), w);
                } else if self.tool == Tool::Select {
                    self.band_begin(origin, p);
                } else {
                    self.sel = Sel::None;
                    self.drag = Some(Drag::Pan);
                }
            }
        }
    }
    fn begin_move(&mut self, t: Target, w: V2) {
        let (x0, y0) = (self.cur_val(t, Chan::X), self.cur_val(t, Chan::Y));
        let pw = match t {
            Target::Node(i) => self.pose.as_ref().map_or(IDENT, |p| p.nodes[i].parent_world),
            Target::Bone(_) => IDENT,
        };
        self.drag = Some(Drag::Move { t, w0: w, x0, y0, pw });
    }
    fn drag_move(&mut self, origin: Pos2, p: Pos2, delta: egui::Vec2) {
        let w = self.s2w(origin, p);
        let Some(d) = self.drag.take() else { return };
        match &d {
            Drag::Pan => {
                self.pan += delta;
            }
            Drag::Move { t, w0, x0, y0, pw } => {
                let s0 = apply(pw, *x0, *y0);
                let l = apply(&inv(pw), s0[0] + w[0] - w0[0], s0[1] + w[1] - w0[1]);
                if self.set_chan(*t, Chan::X, l[0]) {
                    self.set_chan(*t, Chan::Y, l[1]);
                }
            }
            Drag::Rot { t, rot0, a0 } => {
                if let Target::Node(id) = t {
                    if let Some((o, _, _)) = self.node_handles(origin, *id) {
                        let a = (o.y - p.y).atan2(p.x - o.x);
                        self.set_chan(*t, Chan::Rot, rot0 + wrap_deg((a - a0).to_degrees()));
                    }
                }
            }
            Drag::Scale { t, sx0, sy0, d0 } => {
                if let Target::Node(id) = t {
                    if let Some((o, _, _)) = self.node_handles(origin, *id) {
                        let k = ((p - o).length() / d0).max(0.01);
                        self.set_chan(*t, Chan::Sx, sx0 * k);
                        self.set_chan(*t, Chan::Sy, sy0 * k);
                    }
                }
            }
            Drag::BoneHead { id } => {
                let par = self.doc.as_ref().and_then(|d| d.bones.iter().find(|b| b.id == *id)).and_then(|b| b.parent);
                let pw = par.and_then(|p| self.pose.as_ref()?.bones.get(&p)).map_or(IDENT, |b| b.world);
                let l = apply(&inv(&pw), w[0], w[1]);
                if self.set_chan(Target::Bone(*id), Chan::X, l[0]) {
                    self.set_chan(Target::Bone(*id), Chan::Y, l[1]);
                }
            }
            Drag::BoneTail { id, rot0, a0 } => {
                if let Some((h, _, wm)) = self.bone_ends(*id) {
                    let a = (w[1] - h[1]).atan2(w[0] - h[0]);
                    self.set_chan(Target::Bone(*id), Chan::Rot, rot0 + wrap_deg((a - a0).to_degrees()));
                    if self.mode == Mode::Setup {
                        let len = (w[0] - h[0]).hypot(w[1] - h[1]) / wm[0].hypot(wm[1]).max(1e-6);
                        if let Some(b) = self.doc.as_mut().and_then(|d| d.bones.iter_mut().find(|b| b.id == *id)) {
                            b.len = len.max(2.0);
                        }
                        self.dirty = true;
                        self.refresh_pose();
                    }
                }
            }
            Drag::BoneSpin { id, rot0, a0 } => {
                if let Some((h, _, _)) = self.bone_ends(*id) {
                    let a = (w[1] - h[1]).atan2(w[0] - h[0]);
                    self.set_chan(Target::Bone(*id), Chan::Rot, rot0 + wrap_deg((a - a0).to_degrees()));
                }
            }
            Drag::Ik { id } => self.ik_drag(*id, w),
            Drag::BoneDraw { .. } => {}
            Drag::Mesh(m) => self.mesh_drag_move(m, w),
            Drag::Paint => self.paint_weights(origin, p),
            Drag::Ext => self.ext_drag_move(origin, p),
            Drag::Group(g) => self.group_drag_update(g, origin, p),
            Drag::Band => self.band_update(p),
            Drag::Pivot { .. } => {}
        }
        match &d {
            Drag::BoneDraw { head, parent, .. } => self.drag = Some(Drag::BoneDraw { head: *head, tail: w, parent: *parent }),
            Drag::Pivot { id, .. } => self.drag = Some(Drag::Pivot { id: *id, w }),
            _ => self.drag = Some(d),
        }
    }
    fn drag_end(&mut self) {
        let Some(d) = self.drag.take() else { return };
        match d {
            Drag::BoneDraw { head, tail, parent } => {
                if (head[0] - tail[0]).hypot(head[1] - tail[1]) * self.zoom > 8.0 {
                    self.create_bone(head, tail, parent);
                }
            }
            Drag::Pan => {}
            Drag::Ext => self.ext_drag_end(),
            Drag::Band => self.band_end(),
            Drag::Pivot { id, w } => self.pivot_at_world(id, w),
            _ => self.commit(),
        }
        self.dirty = true;
    }

    fn run_export(&mut self, kind: u8) {
        if (1..=7).contains(&kind) || kind == 9 || kind == 10 {
            return self.start_export(kind);
        }
        let Some(doc) = &self.doc else { return };
        let anim = self.cur_anim().cloned().or_else(|| doc.anims.first().cloned());
        if let (0, Some(pipe)) = (kind, crate::unity::pipeline()) {
            match export::glb_plain(&self.gpu, doc, self.ppu, self.cutout) {
                Ok((name, bytes, note)) => {
                    let stem = name.trim_end_matches(".glb").to_string();
                    let mut files = vec![(name.clone(), bytes), (format!("{stem}.kiln.json"), export::unity_model_doc(doc, &name, pipe))];
                    files.extend(export::sfx_files(doc));
                    if self.export_rx.is_none() {
                        if let Some(ctx) = self.ectx.clone() {
                            let (forced, rec) = (self.ex.forced.take(), self.ex.rec.clone());
                            self.status = "Choose the folder to save the Unity export into…".into();
                            self.export_rx = Some(super::dialog_thread(&ctx, move || {
                                let dir = match forced {
                                    Some(d) => d,
                                    None => crate::tabs::fd::Dialog::new()
                                        .set_title("Save the Unity export into this folder (inside your project's Assets)")
                                        .export_folder()?,
                                };
                                if let Ok(mut r) = rec.lock() {
                                    *r = Some((0, dir.clone()));
                                }
                                Some(match crate::unity::write_export(&dir, &files) {
                                    Ok(m) => format!("{m} - {note}"),
                                    Err(e) => format!("Export failed: {e}"),
                                })
                            }));
                        }
                    }
                }
                Err(e) => self.status = format!("Export failed: {e}"),
            }
            self.dirty = true;
            return;
        }
        if kind == 0 {
            match export::glb(&self.gpu, doc, self.ppu, self.cutout) {
                Ok((name, bytes, note)) => {
                    let mut files = vec![(name.clone(), bytes)];
                    let fx = export::glb_needs_script(&files[0].1);
                    if fx {
                        files.push(("kiln_fx.gd".to_string(), export::KILN_FX_SCRIPT.as_bytes().to_vec()));
                    }
                    files.extend(export::sfx_files(doc));
                    if self.export_rx.is_none() {
                        if let Some(ctx) = self.ectx.clone() {
                            let (forced, rec) = (self.ex.forced.take(), self.ex.rec.clone());
                            self.status = "Choose the folder to save the Godot export into…".into();
                            self.export_rx = Some(super::dialog_thread(&ctx, move || {
                                let dir = match forced {
                                    Some(d) => d,
                                    None => crate::tabs::fd::Dialog::new()
                                        .set_title("Save the Godot export into this folder")
                                        .export_folder()?,
                                };
                                if let Ok(mut r) = rec.lock() {
                                    *r = Some((0, dir.clone()));
                                }
                                files.push((
                                    format!("{}.tscn", name.trim_end_matches(".glb")),
                                    export::godot_scene(&name, &export::res_path(&dir), fx).into_bytes(),
                                ));
                                {
                                    let res = export::res_path(&dir);
                                    let script =
                                        format!("{}/kiln_rig_import.gd", res.trim_end_matches('/')).replace("res:/kiln", "res://kiln");
                                    files.push(("kiln_rig_import.gd".to_string(), export::RIG_IMPORT_SCRIPT.as_bytes().to_vec()));
                                    let imp = dir.join(format!("{name}.import"));
                                    let cur = std::fs::read_to_string(&imp).ok();
                                    if let Some(t) = export::rig_import_file(cur.as_deref(), &script) {
                                        files.push((format!("{name}.import"), t.into_bytes()));
                                    }
                                }
                                let mut done = vec![];
                                for (n, b) in &files {
                                    if let Some(d) = dir.join(n).parent() {
                                        let _ = std::fs::create_dir_all(d);
                                    }
                                    match std::fs::write(dir.join(n), b) {
                                        Ok(_) => done.push(n.clone()),
                                        Err(e) => return Some(format!("Write failed for {n}: {e}")),
                                    }
                                }
                                Some(format!("Exported {} to {} - {}", done.join(" + "), dir.display(), note))
                            }));
                        }
                    }
                }
                Err(e) => self.status = format!("Export failed: {e}"),
            }
            self.dirty = true;
            return;
        }
        let res = match kind {
            0 => export::glb(&self.gpu, doc, self.ppu, self.cutout),
            8 => export::glb_plain(&self.gpu, doc, self.ppu, self.cutout),
            3 => export::anim_image(&mut self.comp, doc, anim.as_ref(), self.sheet_scale, Format::Gif),
            4 => export::anim_image(&mut self.comp, doc, anim.as_ref(), self.sheet_scale, Format::Apng),
            5 => export::anim_image(&mut self.comp, doc, anim.as_ref(), self.sheet_scale, Format::Mp4),
            6 => export::anim_image(&mut self.comp, doc, anim.as_ref(), self.sheet_scale, Format::Webm),
            7 => export::anim_image(&mut self.comp, doc, anim.as_ref(), self.sheet_scale, Format::Mov),
            1 => export::sheet(&self.gpu, &mut self.comp, doc, anim.as_ref(), self.sheet_scale, false),
            _ => export::sheet(&self.gpu, &mut self.comp, doc, anim.as_ref(), self.sheet_scale, true),
        };
        match res {
            Ok((name, bytes, note)) => {
                let ext = name.rsplit('.').next().unwrap_or("").to_string();
                let rec = self.ex.rec.clone();
                if let Some(p) = self.ex.forced.take() {
                    match std::fs::write(&p, &bytes) {
                        Ok(_) => {
                            if let Ok(mut r) = rec.lock() {
                                *r = Some((kind, p.clone()));
                            }
                            crate::tabs::notify(crate::tabs::Level::Success, format!("Exported {} - {note}", p.display()));
                        }
                        Err(e) => crate::tabs::notify(crate::tabs::Level::Error, format!("Write failed: {e}")),
                    }
                } else {
                    super::fd::save(
                        move || crate::tabs::fd::Dialog::new().set_file_name(&name).add_filter(ext.to_uppercase(), &[ext.as_str()]),
                        move |p| {
                            std::fs::write(p, &bytes)
                                .map(|_| {
                                    if let Ok(mut r) = rec.lock() {
                                        *r = Some((kind, p.to_path_buf()));
                                    }
                                    format!("Exported {} - {note}", p.display())
                                })
                                .map_err(|e| format!("Write failed: {e}"))
                        },
                    );
                }
            }
            Err(e) => self.status = format!("Export failed: {e}"),
        }
        self.dirty = true;
    }
}

fn heat(w: f32) -> Color32 {
    let w = w.clamp(0.0, 1.0);
    let (r, g, b) = if w < 0.5 { (0.0, w * 2.0, 1.0 - w * 2.0) } else { ((w - 0.5) * 2.0, 1.0 - (w - 0.5) * 2.0, 0.0) };
    Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
}
fn wrap_deg(a: f32) -> f32 {
    ((a + 540.0) % 360.0) - 180.0
}
fn seg_dist(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    crate::geom::segment_distance([p.x, p.y], [a.x, a.y], [b.x, b.y])
}

pub struct RigSnap {
    gpu: Gpu,
    json: String,
    layers: Vec<(Id, GpuTex)>,
    masks: Vec<GpuTex>,
    doc: Mutex<Option<(Doc, Compositor)>>,
}
fn clone_tex(t: &GpuTex) -> GpuTex {
    GpuTex { tex: t.tex.clone(), view: t.view.clone(), w: t.w, h: t.h }
}
impl RigSnap {
    fn new(gpu: &Gpu, doc: &Doc) -> RigSnap {
        let mut masks: Vec<Arc<GpuMask>> = vec![];
        let json = doc.project_json(&mut masks);
        let layers = doc
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(i, n)| if let Kind::Layer(l) = &n.kind { Some((i, clone_tex(&l.color))) } else { None })
            .collect();
        RigSnap { gpu: gpu.clone(), json, layers, masks: masks.iter().map(|m| clone_tex(&m.tex)).collect(), doc: Mutex::new(None) }
    }
    fn with<R>(&self, f: impl FnOnce(&Gpu, &Doc, &mut Compositor) -> anyhow::Result<R>) -> anyhow::Result<R> {
        let mut g = self.doc.lock().map_err(|_| anyhow::anyhow!("rig snapshot poisoned"))?;
        if g.is_none() {
            let gp = &self.gpu;
            let d = Doc::from_project(
                gp,
                &self.json,
                &|id| self.layers.iter().find(|l| l.0 == id).map(|(_, t)| (t.w, t.h, gp.read_tex(t, 4))),
                &|i| self.masks.get(i).map(|t| crate::doc::LoadedMask { w: t.w, h: t.h, a: gp.read_tex(t, 1) }),
            )?;
            *g = Some((d, Compositor::new(gp)));
        }
        let (d, c) = g.as_mut().unwrap();
        f(&self.gpu, d, c)
    }
}

impl Tab for Rig2d {
    fn undo_step(&mut self, redo: bool) -> bool {
        if redo {
            self.do_redo()
        } else {
            self.do_undo()
        }
        true
    }
    fn id(&self) -> &'static str {
        "rig2d"
    }
    fn title(&self) -> &'static str {
        "RIG 2D"
    }
    fn help(&self) -> &'static str {
        "Q select   B bone   M mesh   W weights   O pivot   L liquid   K mask   J hole   T text\nTab - Setup / Animate      Space - play / stop      I - key the selection      Shift+I - key all (whole pose)      F - fit to window\nDrag a bone's body - rotate it (Alt+drag - move it)      R - set the selected bone's parent: click the new parent (empty space = none)\nH - helpers on / off (over the curves: fit the view)      P - mini preview      1-9 - pick a swap-set option\nClick - select      Shift / Ctrl+click - add / toggle      Drag empty space - box select (Alt = fully inside)\nAlt+drag the origin cross - move the pivot      Middle drag / Space+drag - pan      Scroll - zoom\nCtrl+A - select all layers (over the timeline: all keys)      Ctrl+G - group      Ctrl+D - duplicate\nCtrl+Shift+I - import images as new layers (or drop PNG / JPG / WebP files on an open rig)\nSounds lane (under the timeline): right-click to add a sound, drag to move, click to hear, Delete removes; drop WAV / OGG / MP3 on the window to place one at the playhead. Edit / split sounds in Tracker > SOUNDS\nBone colors: each bone keeps one color; the dots on a layer row are the bones it is skinned to, the anchor the bone it is pinned to. Select a layer to light up its bones, a bone to outline its layers\nDel - delete the selection (over the timeline: the selected keys)      Ctrl+C / Ctrl+V - copy / paste keys      Ctrl+Shift+C / Ctrl+Shift+V - copy / paste the pose (selected bones, or all)\n← / → - previous / next frame      Shift+← / Shift+→ - previous / next key      Home / End - start / end of the clip\nShift+R - selected bones (or all) back to the Setup pose at the playhead      IK (Overlays menu, Animate): drag a bone to bend its chain\nCtrl+Z / Ctrl+Shift+Z - undo / redo      Esc - end a bone chain, leave a tool, clear the selection\nRight-click a layer or bone - every action for the selection; drag a layer row to reorder / regroup, double-click to rename"
    }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        if crate::theme::rename_key(ui.ctx()) {
            crate::theme::focus_field(ui.ctx(), "rig_name");
        }
        self.ext_ui.shared = cx.shared.textures.clone();
        if let Some(d) = &self.doc {
            crate::gpu::liq2::sync_overlays(&self.gpu, &self.ext_ui.shared, d.ext.liquids.values().filter_map(|l| l.v2.look.tex));
        }
        self.draw(ui);
    }
    fn open_path_active(&mut self, p: &std::path::Path, cx: &mut TabCtx) -> bool {
        if self.doc.is_some() && crate::sfx::ui::is_audio(p) {
            let (ids, msg) = crate::sfx::ui::import(&[p.to_path_buf()]);
            let t = self.t;
            if !ids.is_empty() {
                if self.anim.is_none() {
                    self.ensure_anim();
                }
                if let Some(a) = self.anim_mut() {
                    for id in ids {
                        let e = crate::sfx::SfxEvent { id: crate::sfx::next_id(&a.sfx), t, sound: id, vol: 1.0, pitch: 0.0, rand: 0.0 };
                        a.sfx.push(e);
                    }
                }
                self.commit();
                self.dirty = true;
            }
            self.status = format!("{msg} - placed at {t:.2} s on the Sounds lane");
            return true;
        }
        if p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("glb") || e.eq_ignore_ascii_case("gltf")) {
            if self.doc.is_some() {
                self.ask_open(p.to_path_buf());
            } else {
                self.start_open(p.to_path_buf());
            }
            return true;
        }
        self.open_path(p, cx)
    }
    fn open_path(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        let ok = p
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| ["clip", "psd", "psb", "png", "jpg", "jpeg", "webp"].contains(&e.to_lowercase().as_str()));
        if ok && self.doc.is_some() {
            self.ask_open(p.to_path_buf());
            return true;
        }
        if ok {
            self.start_open(p.to_path_buf());
        }
        ok
    }
    fn after_save(&mut self, _cx: &mut TabCtx) {
        self.reexport_after_save();
    }
    fn forge_files(&mut self, stem: &str, cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        match &self.doc {
            Some(d) if d.ext.export_to.is_none() => crate::import::rigforge::files(&mut Compositor::new(cx.gpu), d, stem),
            _ => vec![],
        }
    }
    fn exports_itself_on_save(&self) -> bool {
        self.doc.as_ref().and_then(|d| d.ext.export_to.as_ref()).is_some_and(|t| t.on_save)
    }
    fn save_entries(&self, cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        self.doc.as_ref().map(|d| project::entries(cx.gpu, d)).unwrap_or_default()
    }
    fn load_entries(&mut self, e: &std::collections::HashMap<String, Vec<u8>>, cx: &mut TabCtx) {
        if !e.contains_key("doc.json") {
            return;
        }
        match project::from_entries(cx.gpu, e) {
            Ok(doc) => {
                self.multi.undo_rev += 1;
                self.undo.clear();
                self.redo.clear();
                self.undo.push(doc.snapshot());
                self.anim = doc.anims.first().map(|a| a.id);
                self.doc = Some(doc);
                self.sel = Sel::None;
                self.dirty = true;
                self.fit_next = true;
                self.t = 0.0;
                self.mode = Mode::Setup;
                self.playing = false;
                bump_rev();
                self.status = "Rig loaded".into();
            }
            Err(er) => self.status = format!("Could not load rig: {er}"),
        }
    }
    fn ready(&self) -> bool {
        self.doc.is_some() && self.loading.is_none()
    }
    fn assets(&self) -> Vec<library::Provided> {
        let Some(doc) = &self.doc else { return vec![] };
        if self.undo.is_empty() {
            return vec![];
        }
        let h = self.multi.undo_rev;
        let snap = {
            let mut c = self.snap_cache.borrow_mut();
            if c.as_ref().map_or(true, |(k, _)| *k != h) {
                *c = Some((h, Arc::new(RigSnap::new(&self.gpu, doc))));
            }
            c.as_ref().unwrap().1.clone()
        };
        let tag = format!("#{:04x}", h & 0xffff);
        let src = "rig2d".to_string();
        let mut v = vec![];
        let (ppu, cutout) = (self.ppu, self.cutout);
        let s = snap.clone();
        v.push(library::Provided {
            source: src.clone(),
            kind: library::AssetKind::Model,
            name: "Rig 2D character".into(),
            detail: format!("{} bones, glTF skeleton + meshes + clips {tag}", doc.bones.len()),
            files: Arc::new(move || s.with(|g, d, _| export::glb(g, d, ppu, cutout)).map(|(n, b, _)| vec![(n, b)]).unwrap_or_default()),
        });
        let scale = self.sheet_scale;
        for a in &doc.anims {
            let (aid, nm) = (a.id, a.name.clone());
            let find = move |d: &Doc| d.anims.iter().find(|x| x.id == aid).cloned();
            let s = snap.clone();
            let f2 = find.clone();
            v.push(library::Provided {
                source: src.clone(),
                kind: library::AssetKind::Other,
                name: format!("{nm} sprite sheet + .tres"),
                detail: format!("{} frames at {} fps {tag}", a.frames(), a.fps),
                files: Arc::new(move || {
                    s.with(|g, d, c| {
                        let an = f2(d);
                        let sc = an.as_ref().map_or(scale, |a| export::fit_scale(d, a, scale, a.frames(), 8192.0));
                        export::sheet_files(g, c, d, an.as_ref(), sc, false).map(|(_, f, _)| f)
                    })
                    .unwrap_or_default()
                }),
            });
            let s = snap.clone();
            v.push(library::Provided {
                source: src.clone(),
                kind: library::AssetKind::Other,
                name: format!("{nm} animated GIF"),
                detail: format!("transparent, {} fps {tag}", a.fps),
                files: Arc::new(move || {
                    s.with(|_, d, c| {
                        let an = find(d);
                        let sc = an.as_ref().map_or(scale, |a| export::fit_scale(d, a, scale, 1, 512.0));
                        export::anim_image(c, d, an.as_ref(), sc, Format::Gif).map(|(n, b, _)| vec![(n, b)])
                    })
                    .unwrap_or_default()
                }),
            });
        }
        v
    }
    #[cfg(test)]
    fn make_example(&mut self, _cx: &mut TabCtx) {
        let layer = |name: &str, x: i32, y: i32, w: u32, h: u32, colour: [u8; 3], round: bool| {
            let mut rgba = vec![0u8; (w * h * 4) as usize];
            for j in 0..h {
                for i in 0..w {
                    let (u, v) = ((i as f32 + 0.5) / w as f32 * 2.0 - 1.0, (j as f32 + 0.5) / h as f32 * 2.0 - 1.0);
                    let reach = if round { u * u + v * v } else { u.abs().powi(6) + v.abs().powi(6) };
                    if reach <= 1.0 {
                        let k = if reach > 0.82 { 0.55 } else { 1.0 - v * 0.12 };
                        let o = ((j * w + i) * 4) as usize;
                        for c in 0..3 {
                            rgba[o + c] = (colour[c] as f32 * k).clamp(0.0, 255.0) as u8;
                        }
                        rgba[o + 3] = 255;
                    }
                }
            }
            crate::model::ImpNode::Layer {
                name: name.into(),
                opacity: 1.0,
                hidden: false,
                blend: crate::model::Blend::Normal,
                x,
                y,
                w,
                h,
                rgba,
                masks: vec![],
                clip_base: None,
            }
        };
        let nodes = vec![
            layer("Legs", 190, 470, 130, 210, [74, 86, 120], false),
            layer("Body", 156, 270, 200, 240, [214, 106, 52], false),
            layer("Arm", 100, 290, 70, 190, [190, 90, 44], false),
            layer("Head", 166, 90, 180, 190, [238, 196, 160], true),
        ];
        let imp = crate::model::ImpDoc { rig: None, width: 512, height: 720, nodes, notes: vec![] };
        let doc = Doc::from_import(&self.gpu, imp);
        self.undo.clear();
        self.undo.push(doc.snapshot());
        self.doc = Some(doc);
        self.sel = Sel::None;
        self.dirty = true;
        self.fit_next = true;
        self.mode = Mode::Setup;
        self.scenario();
    }
    fn test_scenario(&mut self, cx: &mut TabCtx) {
        if crate::dev_env("KILN_EXT").is_ok() {
            let px: Vec<u8> = (0..64 * 64)
                .flat_map(|i| {
                    let on = ((i % 64) / 16 + (i / 64) / 16) % 2 == 0;
                    if on { [230, 80, 60, 255] } else { [250, 220, 90, 255] }
                })
                .collect();
            cx.shared.add_texture("scenario_checker", 64, 64, px);
            self.ext_ui.shared = cx.shared.textures.clone();
        }
        if let Ok(f) = crate::dev_env("KILN_SHOT_FILE") {
            self.shot_steps(std::path::Path::new(&f));
            return;
        }
        self.scenario();
    }
}
impl Rig2d {
    fn shot_steps(&mut self, f: &std::path::Path) {
        let Ok(imp) = import::open(f, &self.opts) else { return };
        let doc = Doc::from_import(&self.gpu, imp);
        self.undo.clear();
        self.undo.push(doc.snapshot());
        self.anim = doc.anims.first().map(|a| a.id);
        self.doc = Some(doc);
        self.sel = Sel::None;
        self.dirty = true;
        self.fit_next = true;
        self.t = 0.0;
        self.mode = Mode::Setup;
        bump_rev();
        self.refresh_pose();
        let step = crate::dev_env("KILN_SHOT_STEP").unwrap_or_default();
        if step == "open" {
            return;
        }
        let id = |s: &Self, n: &str| s.doc.as_ref().and_then(|d| d.nodes.iter().position(|x| x.name == n));
        let (w, h) = self.doc.as_ref().map_or((900.0, 1300.0), |d| (d.width as f32, d.height as f32));
        let p = |x: f32, y: f32| [x - w * 0.5, y - h * 0.5];
        self.create_bone(p(450.0, 900.0), p(450.0, 560.0), None);
        let Sel::Bone(body) = self.sel else { return };
        self.create_bone(p(450.0, 560.0), p(450.0, 170.0), Some(body));
        let Sel::Bone(head) = self.sel else { return };
        self.create_bone(p(215.0, 580.0), p(215.0, 850.0), Some(body));
        let Sel::Bone(al) = self.sel else { return };
        self.create_bone(p(685.0, 580.0), p(685.0, 850.0), Some(body));
        let Sel::Bone(ar) = self.sel else { return };
        for (n, b) in [("head", head), ("arm left", al), ("arm right", ar), ("body", body), ("leg left", body), ("leg right", body)] {
            if let Some(i) = id(self, n)
                && let Some(d) = self.doc.as_mut()
            {
                d.auto_bind(i, &[b], 2.0);
            }
        }
        self.refresh_pose();
        self.sel = Sel::Bone(head);
        if step == "bones" {
            self.commit();
            return;
        }
        self.set_mode(Mode::Animate);
        for (t, hr, a) in [(0.0, 0.0, 0.0), (0.5, 12.0, -35.0), (1.0, -10.0, 25.0), (1.5, 0.0, 0.0)] {
            self.t = t;
            self.refresh_pose();
            self.set_chan(Target::Bone(head), Chan::Rot, hr);
            self.set_chan(Target::Bone(al), Chan::Rot, a);
            self.set_chan(Target::Bone(ar), Chan::Rot, -a);
        }
        self.t = 0.5;
        self.sel = Sel::Bone(head);
        self.commit();
        self.dirty = true;
        self.refresh_pose();
        if let Some(t) = crate::dev_env("KILN_SHOT_T").ok().and_then(|v| v.parse::<f32>().ok()) {
            self.t = t;
            self.refresh_pose();
        }
        if step == "export" {
            self.ex.open = true;
        }
    }
}
