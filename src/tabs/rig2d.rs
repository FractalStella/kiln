use super::{Tab, TabCtx};
use crate::{doc::*, export, gpu::*, import, model::*, project, rig::*, texgen::animenc::Format};
use eframe::{egui, egui_wgpu, wgpu};
use egui::{pos2, vec2, Color32, Pos2, Rect, Stroke};
use std::{collections::HashSet, path::PathBuf, sync::{mpsc, Arc, Mutex}};
use super::library;
 pub mod ext; pub mod liquid; pub mod masks; mod assets; mod tools; pub mod fx_layers;

#[derive(Clone, Copy, PartialEq)] enum Tool { Select, Bone, Mesh, Weights, Pivot, Liquid, Mask }
#[derive(Clone, Copy, PartialEq)] enum Mode { Setup, Animate }
#[derive(Clone, Copy, PartialEq, Debug)] pub enum Target { Node(Id), Bone(u32) }
#[derive(Clone, Copy, PartialEq, Debug)] pub enum Sel { None, Node(Id), Bone(u32) }
enum Drag {
    Pan, Move { t: Target, w0: V2, x0: f32, y0: f32, pw: Aff }, Rot { t: Target, rot0: f32, a0: f32 }, Scale { t: Target, sx0: f32, sy0: f32, d0: f32 },
    BoneHead { id: u32 }, BoneTail { id: u32, rot0: f32, a0: f32 }, BoneDraw { head: V2, tail: V2, parent: Option<u32> },
    Vert { node: Id, base: Vec<f32>, wts: Vec<f32>, w0: V2, minv: Aff, animate: bool }, Paint, Key, Ext,
}
#[derive(Clone, Copy, PartialEq)] enum KeyRef { Chan(Target, Chan, usize), Ffd(Id, usize) }

pub struct Rig2d {
    gpu: Gpu, rs: egui_wgpu::RenderState, comp: Compositor, tex_id: Option<egui::TextureId>,
    doc: Option<Doc>, dirty: bool, zoom: f32, pan: egui::Vec2, fit_next: bool, sel: Sel, tool: Tool, mode: Mode, anim: Option<u32>, t: f32, playing: bool,
    fx_on: bool, show_bones: bool, show_mesh: bool, opts: ImportOpts, status: String, loading: Option<(PathBuf, mpsc::Receiver<anyhow::Result<ImpDoc>>, std::time::Instant)>,
    drag: Option<Drag>, pose: Option<Pose>, layer_world: Vec<(Id, Vec<V2>)>, key_sel: Option<KeyRef>, soft: f32, bind_set: HashSet<u32>, sharp: f32,
    undo: Vec<String>, redo: Vec<String>, ppu: f32, cutout: bool, sheet_scale: f32, last_frame: std::time::Instant, space: bool,
    onion: bool, onion_n: u32, onion_a: f32, wp_bone: Option<u32>, wp_mode: u8, wp_radius: f32, wp_strength: f32,
    snap_cache: std::cell::RefCell<Option<(u64, Arc<RigSnap>)>>, ext_ui: tools::ExtUi,
}

const BG: [f32; 3] = [0.078, 0.067, 0.055];
fn accent() -> Color32 { Color32::from_rgb(255, 138, 42) }

impl Rig2d {
    pub fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Self {
        let (gpu, rs) = (gpu.clone(), rs.clone());
        let comp = Compositor::new(&gpu); procs::init(&gpu);
        Self { gpu, rs, comp, tex_id: None, doc: None, dirty: false, zoom: 0.25, pan: vec2(0.0, 0.0), fit_next: false, sel: Sel::None, tool: Tool::Select, mode: Mode::Setup, anim: None, t: 0.0, playing: false,
            fx_on: true, show_bones: true, show_mesh: true, opts: ImportOpts::default(), status: "Open a .clip, .psd or image (Ctrl+O) or drop it on the window".into(), loading: None,
            drag: None, pose: None, layer_world: vec![], key_sel: None, soft: 0.0, bind_set: HashSet::new(), sharp: 2.0, undo: vec![], redo: vec![], ppu: 100.0, cutout: false, sheet_scale: 1.0, last_frame: std::time::Instant::now(), space: false, onion: false, onion_n: 1, onion_a: 0.35, wp_bone: None, wp_mode: 0, wp_radius: 40.0, wp_strength: 0.35, snap_cache: Default::default(), ext_ui: Default::default() }
    }
    fn start_open(&mut self, path: PathBuf) {
        let (tx, rx) = mpsc::channel(); let p = path.clone(); let o = self.opts;
        std::thread::spawn(move || { let _ = tx.send(import::open(&p, &o)); });
        self.status = format!("Loading {}…", path.display()); self.loading = Some((path, rx, std::time::Instant::now()));
    }
    fn poll_loading(&mut self) {
        let Some((path, rx, t0)) = &self.loading else { return };
        let Ok(res) = rx.try_recv() else { return };
        let (path, t0) = (path.clone(), *t0); self.loading = None;
        match res {
            Ok(imp) => {
                let t1 = std::time::Instant::now();
                let doc = Doc::from_import(&self.gpu, imp);
                let (mut l, mut g) = (0, 0); for n in &doc.nodes { match n.kind { Kind::Layer(_) => l += 1, Kind::Group { .. } => g += 1 } }
                self.status = format!("{} — {}×{} px, {} layers, {} groups · imported in {:.0} ms, uploaded in {:.0} ms{}", path.file_name().unwrap_or_default().to_string_lossy(), doc.width, doc.height, l, g, (t1 - t0).as_secs_f64() * 1000.0, t1.elapsed().as_secs_f64() * 1000.0, if doc.notes.is_empty() { String::new() } else { format!(" · {} note(s)", doc.notes.len()) });
                self.undo.clear(); self.redo.clear(); self.undo.push(doc.snapshot());
                self.doc = Some(doc); self.sel = Sel::None; self.dirty = true; self.fit_next = true; self.anim = None; self.t = 0.0; self.mode = Mode::Setup; self.playing = false; bump_rev();
            }
            Err(e) => self.status = format!("Could not open {}: {e}", path.display()),
        }
    }
    fn cur_anim(&self) -> Option<&Anim> { let id = self.anim?; self.doc.as_ref()?.anims.iter().find(|a| a.id == id) }
    fn show_anim(&self) -> bool { self.mode == Mode::Animate || self.playing }
    fn commit(&mut self) {
        let Some(d) = &self.doc else { return }; let s = d.snapshot();
        if self.undo.last() != Some(&s) { self.undo.push(s); self.redo.clear(); if self.undo.len() > 200 { self.undo.remove(0); } }
        self.dirty = true;
    }
    fn do_undo(&mut self) { if self.undo.len() > 1 { let cur = self.undo.pop().unwrap(); self.redo.push(cur); let s = self.undo.last().unwrap().clone(); if let Some(d) = &mut self.doc { d.restore(&self.gpu, &s); } self.dirty = true; self.fix_sel(); } }
    fn do_redo(&mut self) { if let Some(s) = self.redo.pop() { if let Some(d) = &mut self.doc { d.restore(&self.gpu, &s); } self.undo.push(s); self.dirty = true; self.fix_sel(); } }
    fn fix_sel(&mut self) {
        let Some(d) = &self.doc else { return };
        match self.sel { Sel::Node(i) if i >= d.nodes.len() => self.sel = Sel::None, Sel::Bone(b) if !d.bones.iter().any(|x| x.id == b) => self.sel = Sel::None, _ => {} }
        if let Some(a) = self.anim { if !d.anims.iter().any(|x| x.id == a) { self.anim = d.anims.first().map(|a| a.id); } }
        self.key_sel = None;
    }

    // ------------------------------------------------------------ rendering
    fn recompose(&mut self) {
        let Some(doc) = &self.doc else { return };
        if self.comp.resize(doc.width, doc.height) {
            let mut r = self.rs.renderer.write();
            if let Some(id) = self.tex_id.take() { r.free_texture(&id); }
            self.tex_id = Some(r.register_native_texture(&self.gpu.device, self.comp.display_view.as_ref().unwrap(), wgpu::FilterMode::Linear));
        }
        let show = self.show_anim(); let anim_owned = if show { self.anim.and_then(|id| doc.anims.iter().find(|a| a.id == id).cloned()) } else { None }; let anim = anim_owned.as_ref();
        let (dw, dh) = (doc.width as f32, doc.height as f32); let to_px = move |p: V2| [p[0] + dw / 2.0, dh / 2.0 - p[1]];
        let (list, pose) = doc.draw_list(anim, self.t, show && self.fx_on, &to_px);
        // onion skin: previous frames tinted red, next frames blue, drawn translucent underneath the current pose by the same compositor
        let mut ghosts: Vec<DrawLayer<'_>> = vec![]; doc.ext.frozen.store(true, std::sync::atomic::Ordering::Relaxed);
        if let (true, Some(a)) = (self.onion && self.mode == Mode::Animate && !self.playing, anim) {
            let step = (a.fps / 12.0).round().max(1.0) / a.fps.max(1.0);
            for k in (1..=self.onion_n as i32).rev() { for (dir, tint) in [(-1.0f32, [1.0, 0.35, 0.35]), (1.0, [0.35, 0.6, 1.0])] {
                let t = self.t + dir * step * k as f32; if t < 0.0 || t > a.length + 1e-4 { continue; }
                let (mut g, _) = doc.draw_list(Some(a), t, false, &to_px); let fade = self.onion_a * (1.0 - (k - 1) as f32 * 0.25).max(0.3);
                for l in &mut g { l.opacity *= fade; for c in 0..3 { l.tint[c] *= tint[c]; } } ghosts.append(&mut g); } }
        }
        doc.ext.frozen.store(false, std::sync::atomic::Ordering::Relaxed);
        let list: Vec<DrawLayer<'_>> = ghosts.into_iter().chain(list).collect();
        self.comp.compose(&list, BG, false); crate::screenfx::set_clock(None);
        // world-space vertices of every layer for picking / overlays
        let mut lw: Vec<(Id, Vec<V2>)> = Vec::new();
        let mut live = vec![false; doc.nodes.len()]; let mut stack: Vec<Id> = doc.roots.clone();   // deleted nodes stay in `nodes` but are unreachable from the roots
        while let Some(i) = stack.pop() { if i < live.len() && !live[i] { live[i] = true; stack.extend_from_slice(doc.children(i)); } }
        for (id, n) in doc.nodes.iter().enumerate() { if live[id] && matches!(n.kind, Kind::Layer(_)) && !pose.nodes[id].hidden { let d = doc.deform(id, anim, self.t, &pose, show && self.fx_on); lw.push((id, d.world)); } }
        self.layer_world = lw; self.pose = Some(pose); self.dirty = false;
    }
    fn refresh_pose(&mut self) {
        let Some(doc) = &self.doc else { return };
        let anim = if self.show_anim() { self.cur_anim() } else { None };
        self.pose = Some(doc.eval_pose(anim, self.t));
    }

    // ------------------------------------------------------------ values & keys
    fn cur_val(&self, t: Target, c: Chan) -> f32 {
        let (Some(pose), Some(doc)) = (&self.pose, &self.doc) else { return 0.0 };
        match t { Target::Node(i) => pose.nodes.get(i).map_or(0.0, |p| match c { Chan::X => p.xf.x, Chan::Y => p.xf.y, Chan::Rot => p.xf.rot, Chan::Sx => p.xf.sx, Chan::Sy => p.xf.sy, Chan::Alpha => p.xf.alpha }),
            Target::Bone(b) => pose.bones.get(&b).map_or(0.0, |p| match c { Chan::X => p.x, Chan::Y => p.y, Chan::Rot => p.rot, Chan::Sx => p.sx, Chan::Sy => p.sy, Chan::Alpha => 1.0 }) }.max(if let Target::Node(_) = t { f32::MIN } else { f32::MIN }).min(if doc.nodes.is_empty() && doc.bones.is_empty() { 0.0 } else { f32::MAX })
    }
    fn ensure_anim(&mut self) -> Option<u32> {
        if let Some(a) = self.anim { return Some(a); }
        let doc = self.doc.as_mut()?; let id = doc.new_id(); let n = doc.anims.len() + 1; doc.anims.push(Anim::new(id, &format!("anim{n}"))); self.anim = Some(id); Some(id)
    }
    /// Setup mode edits the rest pose; animate mode records a key at the playhead.
    fn set_chan(&mut self, t: Target, c: Chan, v: f32) -> bool {
        if self.mode == Mode::Animate {
            if let Target::Node(i) = t { if c != Chan::Alpha && self.doc.as_ref().is_some_and(|d| d.is_bound(i)) { self.status = "This layer follows bones — animate the bones instead".into(); return false; } }
            let Some(aid) = self.ensure_anim() else { return false }; let time = self.t;
            let Some(doc) = self.doc.as_mut() else { return false }; let Some(a) = doc.anims.iter_mut().find(|a| a.id == aid) else { return false };
            let tr = match t { Target::Node(i) => a.nodes.entry(i).or_default(), Target::Bone(b) => a.bones.entry(b).or_default() };
            set_key(tr.chan_mut(c), time, v);
        } else if let Some(doc) = self.doc.as_mut() {
            match t {
                Target::Node(i) => { let x = &mut doc.nodes[i].xf; match c { Chan::X => x.x = v, Chan::Y => x.y = v, Chan::Rot => x.rot = v, Chan::Sx => x.sx = v, Chan::Sy => x.sy = v, Chan::Alpha => x.alpha = v } }
                Target::Bone(b) => if let Some(bn) = doc.bones.iter_mut().find(|x| x.id == b) { match c { Chan::X => bn.x = v, Chan::Y => bn.y = v, Chan::Rot => bn.rot = v, Chan::Sx => bn.sx = v, Chan::Sy => bn.sy = v, Chan::Alpha => {} } },
            }
        }
        bump_rev(); self.dirty = true; self.refresh_pose(); true
    }
    fn key_selected(&mut self) {
        let t = match self.sel { Sel::Node(i) => Target::Node(i), Sel::Bone(b) => Target::Bone(b), Sel::None => return };
        if self.mode != Mode::Animate { self.mode = Mode::Animate; }
        for c in [Chan::X, Chan::Y, Chan::Rot, Chan::Sx, Chan::Sy] { let v = self.cur_val(t, c); self.set_chan(t, c, v); }
        self.commit();
    }
    fn delete_key(&mut self) {
        let (Some(k), Some(aid)) = (self.key_sel, self.anim) else { return };
        if let Some(a) = self.doc.as_mut().and_then(|d| d.anims.iter_mut().find(|a| a.id == aid)) {
            match k { KeyRef::Chan(Target::Node(i), c, ix) => { if let Some(tr) = a.nodes.get_mut(&i) { if ix < tr.chan(c).len() { tr.chan_mut(c).remove(ix); } } }
                KeyRef::Chan(Target::Bone(b), c, ix) => { if let Some(tr) = a.bones.get_mut(&b) { if ix < tr.chan(c).len() { tr.chan_mut(c).remove(ix); } } }
                KeyRef::Ffd(i, ix) => { if let Some(tr) = a.nodes.get_mut(&i) { if ix < tr.ffd.len() { tr.ffd.remove(ix); } } } }
        }
        self.key_sel = None; bump_rev(); self.commit();
    }

    // ------------------------------------------------------------ screen mapping
    fn w2s(&self, origin: Pos2, p: V2) -> Pos2 { let d = self.doc.as_ref().unwrap(); origin + vec2(p[0] + d.width as f32 / 2.0, d.height as f32 / 2.0 - p[1]) * self.zoom }
    fn s2w(&self, origin: Pos2, p: Pos2) -> V2 { let d = self.doc.as_ref().unwrap(); let q = (p - origin) / self.zoom; [q.x - d.width as f32 / 2.0, d.height as f32 / 2.0 - q.y] }

    fn pick(&self, w: V2) -> Option<Id> {
        let doc = self.doc.as_ref()?;
        for (id, verts) in self.layer_world.iter().rev() {
            let l = doc.layer(*id)?; let (cols, rows) = (l.geo.cols as usize, l.geo.rows as usize);
            for j in 0..rows { for i in 0..cols {
                if !l.mesh.kept(i, j) { continue; }
                let a = j * (cols + 1) + i; let q = [a, a + cols + 1, a + 1, a + 1, a + cols + 1, a + cols + 2];
                for tri in q.chunks(3) {
                    let (p0, p1, p2) = (verts[tri[0]], verts[tri[1]], verts[tri[2]]);
                    let d = (p1[1] - p2[1]) * (p0[0] - p2[0]) + (p2[0] - p1[0]) * (p0[1] - p2[1]); if d.abs() < 1e-9 { continue; }
                    let l1 = ((p1[1] - p2[1]) * (w[0] - p2[0]) + (p2[0] - p1[0]) * (w[1] - p2[1])) / d; let l2 = ((p2[1] - p0[1]) * (w[0] - p2[0]) + (p0[0] - p2[0]) * (w[1] - p2[1])) / d; let l3 = 1.0 - l1 - l2;
                    if l1 < 0.0 || l2 < 0.0 || l3 < 0.0 { continue; }
                    let uv = |k: usize| [(k % (cols + 1)) as f32 / cols as f32, (k / (cols + 1)) as f32 / rows as f32];
                    let (u0, u1, u2) = (uv(tri[0]), uv(tri[1]), uv(tri[2]));
                    if l.pick.hit(l1 * u0[0] + l2 * u1[0] + l3 * u2[0], l1 * u0[1] + l2 * u1[1] + l3 * u2[1]) { return Some(*id); }
                }
            } }
        }
        None
    }
    fn bone_ends(&self, id: u32) -> Option<(V2, V2, Aff)> {
        let pose = self.pose.as_ref()?; let b = self.doc.as_ref()?.bones.iter().find(|b| b.id == id)?; let w = pose.bones.get(&id)?.world;
        Some((apply(&w, 0.0, 0.0), apply(&w, b.len, 0.0), w))
    }
    /// screen positions of origin / rotate handle / scale handle for a node
    fn node_handles(&self, origin: Pos2, id: Id) -> Option<(Pos2, Pos2, Pos2)> {
        let p = self.pose.as_ref()?.nodes.get(id)?; let o = self.w2s(origin, [p.world[4], p.world[5]]); let r = p.world[1].atan2(p.world[0]);
        Some((o, o + vec2(-r.sin(), -r.cos()) * 64.0, o + vec2(r.cos(), -r.sin()) * 64.0))
    }

    // ------------------------------------------------------------ editing actions
    fn add_group(&mut self) {
        let Some(doc) = self.doc.as_mut() else { return };
        let (parent, wrap) = match self.sel { Sel::Node(i) => (doc.nodes[i].parent, Some(i)), _ => (None, None) };
        let id = doc.nodes.len(); let mut xf = Xf::default();
        if let Some(w) = wrap { xf.x = doc.nodes[w].xf.x; xf.y = doc.nodes[w].xf.y; doc.nodes[w].xf.x = 0.0; doc.nodes[w].xf.y = 0.0; }
        doc.nodes.push(Node { name: format!("Group {}", id), parent, hidden: false, xf, kind: Kind::Group { children: vec![] } });
        let siblings = match parent { Some(p) => if let Kind::Group { children } = &mut doc.nodes[p].kind { children } else { return }, None => &mut doc.roots };
        if let Some(w) = wrap { if let Some(pos) = siblings.iter().position(|x| *x == w) { siblings[pos] = id; } else { siblings.push(id); } doc.nodes[w].parent = Some(id); if let Kind::Group { children } = &mut doc.nodes[id].kind { children.push(w); } } else { siblings.push(id); }
        self.sel = Sel::Node(id); self.commit();
    }
    fn delete_sel(&mut self) {
        let Some(doc) = self.doc.as_mut() else { return };
        match self.sel {
            Sel::Node(i) => {
                let parent = doc.nodes[i].parent;
                let siblings = match parent { Some(p) => if let Kind::Group { children } = &mut doc.nodes[p].kind { children } else { return }, None => &mut doc.roots };
                siblings.retain(|x| *x != i); doc.nodes[i].parent = None;
                for a in &mut doc.anims { a.nodes.remove(&i); }
            }
            Sel::Bone(b) => {
                let mut gone = vec![b]; loop { let more: Vec<u32> = doc.bones.iter().filter(|x| x.parent.is_some_and(|p| gone.contains(&p)) && !gone.contains(&x.id)).map(|x| x.id).collect(); if more.is_empty() { break; } gone.extend(more); }
                doc.bones.retain(|x| !gone.contains(&x.id));
                for a in &mut doc.anims { for g in &gone { a.bones.remove(g); } }
                for n in &mut doc.nodes { if let Kind::Layer(l) = &mut n.kind { if l.bind.as_ref().is_some_and(|bd| bd.bones.iter().any(|x| gone.contains(x))) { l.bind = None; } } }
            }
            Sel::None => return,
        }
        self.sel = Sel::None; bump_rev(); self.commit();
    }
    fn move_in_parent(&mut self, id: Id, dir: i32) {
        let Some(doc) = self.doc.as_mut() else { return }; let parent = doc.nodes[id].parent;
        let siblings = match parent { Some(p) => if let Kind::Group { children } = &mut doc.nodes[p].kind { children } else { return }, None => &mut doc.roots };
        if let Some(i) = siblings.iter().position(|x| *x == id) { let j = i as i32 + dir; if j >= 0 && (j as usize) < siblings.len() { siblings.swap(i, j as usize); } }
        self.commit();
    }
    fn reparent(&mut self, id: Id, new_parent: Option<Id>) {
        let Some(doc) = self.doc.as_mut() else { return };
        let mut p = new_parent; while let Some(x) = p { if x == id { return; } p = doc.nodes[x].parent; }       // no cycles
        let rest = doc.eval_pose(None, 0.0); let old = rest.nodes[id].world;
        let pw = new_parent.map_or(IDENT, |p| rest.nodes[p].world); let d = decompose(&mul(&inv(&pw), &old));
        let oldp = doc.nodes[id].parent;
        let siblings = match oldp { Some(p) => if let Kind::Group { children } = &mut doc.nodes[p].kind { children } else { return }, None => &mut doc.roots }; siblings.retain(|x| *x != id);
        let target = match new_parent { Some(p) => if let Kind::Group { children } = &mut doc.nodes[p].kind { children } else { return }, None => &mut doc.roots }; target.push(id);
        let n = &mut doc.nodes[id]; n.parent = new_parent; n.xf.x = d.x; n.xf.y = d.y; n.xf.rot = d.rot; n.xf.sx = d.sx; n.xf.sy = d.sy; self.commit();
    }
    fn ungroup(&mut self, id: Id) {
        let Some(doc) = self.doc.as_mut() else { return }; let Kind::Group { children } = &doc.nodes[id].kind else { return }; let kids = children.clone(); let parent = doc.nodes[id].parent;
        for k in kids { let _ = k; }
        self.sel = Sel::Node(id);
        let kids: Vec<Id> = self.doc.as_ref().unwrap().children(id).to_vec();
        for k in kids { self.reparent(k, parent); }
        self.delete_sel();
    }
    fn create_bone(&mut self, head: V2, tail: V2, parent: Option<u32>) {
        let (Some(doc), Some(pose)) = (self.doc.as_mut(), self.pose.as_ref()) else { return };
        let pw = parent.and_then(|p| pose.bones.get(&p)).map_or(IDENT, |b| b.world); let iv = inv(&pw);
        let lh = apply(&iv, head[0], head[1]); let dir = [tail[0] - head[0], tail[1] - head[1]]; let ld = [iv[0] * dir[0] + iv[2] * dir[1], iv[1] * dir[0] + iv[3] * dir[1]];
        let id = doc.new_id(); let n = doc.bones.len() + 1;
        doc.bones.push(Bone { id, name: format!("bone{n}"), parent, x: lh[0], y: lh[1], rot: ld[1].atan2(ld[0]).to_degrees(), sx: 1.0, sy: 1.0, len: dir[0].hypot(dir[1]) / pw[0].hypot(pw[1]).max(1e-6) });
        self.sel = Sel::Bone(id); bump_rev(); self.refresh_pose(); self.commit();
    }
    fn set_pivot(&mut self, id: Id, nx: f32, ny: f32) {
        let Some(doc) = self.doc.as_mut() else { return };
        if doc.anims.iter().any(|a| a.nodes.get(&id).is_some_and(|t| t.animates_trs())) { self.status = "Move the pivot before animating this layer (it has keys)".into(); return; }
        let Some(l) = doc.layer(id) else { return }; let (w, h, pv) = (l.w as f32, l.h as f32, l.pivot);
        let (lx, ly) = ((nx - pv[0]) * w, (ny - pv[1]) * h);                         // new pivot in the old local frame
        let rest = doc.eval_pose(None, 0.0); let np = &rest.nodes[id]; let wp = apply(&np.world, lx, ly); let lp = apply(&inv(&np.parent_world), wp[0], wp[1]);
        if let Some(l) = doc.layer_mut(id) { l.pivot = [nx, ny]; l.bind = None; } doc.nodes[id].xf.x = lp[0]; doc.nodes[id].xf.y = lp[1];
        // existing mesh offsets / rest vertices stay in the same image position because only the origin moved
        self.refresh_pose(); self.commit();
    }
}

impl Rig2d {
    fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone(); let ctx = &ctx;
        self.poll_loading();
        let now = std::time::Instant::now(); let dt = (now - self.last_frame).as_secs_f32().min(0.1); self.last_frame = now;
        if self.loading.is_some() { ctx.request_repaint(); }
        if self.playing { self.advance(dt); ctx.request_repaint(); self.dirty = true; }
        if let Some(doc) = self.doc.as_mut() { let want = if self.ext_ui.liq_preview && !(self.mode == Mode::Animate || self.playing) && !doc.ext.liquids.is_empty() { if self.ext_ui.liq_play { self.ext_ui.liq_t += dt; ctx.request_repaint(); } Some(self.ext_ui.liq_t) } else { None }; if doc.ext.preview_t != want { doc.ext.preview_t = want; self.dirty = true; } else if want.is_some() && self.ext_ui.liq_play { self.dirty = true; } }
        ctx.input(|i| { if let Some(f) = i.raw.dropped_files.first().map(|f| f.path().to_path_buf()) { self.start_open(f); } });
        // only a text field counts as typing; a button that got focus through Tab must not swallow the shortcuts (or keep Space/Enter)
        if let Some(id) = ctx.memory(|m| m.focused()) { if !ctx.text_edit_focused() { ctx.memory_mut(|m| m.surrender_focus(id)); } }
        let typing = ctx.text_edit_focused();
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::O)) { self.open_dialog(); }
        if !typing {
            if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Z)) { if ctx.input(|i| i.modifiers.shift) { self.do_redo() } else { self.do_undo() } }
            if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Y)) { self.do_redo(); }
            let k = |key| ctx.input(|i| i.key_pressed(key) && !i.modifiers.command);
            if k(egui::Key::Q) { self.tool = Tool::Select } if k(egui::Key::B) { self.set_tool(Tool::Bone) } if k(egui::Key::M) { self.tool = Tool::Mesh } if k(egui::Key::W) { self.set_tool(Tool::Weights) } if k(egui::Key::O) { self.tool = Tool::Pivot } if k(egui::Key::L) { self.set_tool(Tool::Liquid) } if k(egui::Key::K) { self.set_tool(Tool::Mask) }
            if k(egui::Key::Enter) && self.is_ext_tool() { self.ext_enter(); }
            // egui's focus navigation consumes Tab from `events`; the raw event list still has it
            if ctx.input(|i| i.raw.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Tab, pressed: true, repeat: false, modifiers, .. } if !modifiers.command && !modifiers.alt))) { self.set_mode(if self.mode == Mode::Setup { Mode::Animate } else { Mode::Setup }); }
            if k(egui::Key::Space) { self.toggle_play(); } if k(egui::Key::F) { self.fit_next = true; } if k(egui::Key::I) { self.key_selected(); }
            if k(egui::Key::Delete) || k(egui::Key::Backspace) { if self.key_sel.is_some() { self.delete_key() } else if self.mode == Mode::Setup { self.delete_sel() } }
            if k(egui::Key::Escape) { if self.ext_cancel() {} else if self.tool != Tool::Select { self.tool = Tool::Select } else { self.sel = Sel::None } }
        }
        self.space = ctx.input(|i| i.key_down(egui::Key::Space));
        fx_layers::tick(self, ctx);
        if self.pose.is_none() || self.dirty { if self.dirty { self.recompose(); } else { self.refresh_pose(); } }

        egui::Panel::top("top").show(ui, |ui| { ui.horizontal_wrapped(|ui| {
            if ui.button("Open…").clicked() { self.open_dialog(); }  if ui.button("Fit").clicked() { self.fit_next = true; }
            ui.separator();
            for (t, l, k) in [(Tool::Select, "Select", "Q"), (Tool::Bone, "Bone", "B"), (Tool::Mesh, "Mesh", "M"), (Tool::Weights, "Weights", "W"), (Tool::Pivot, "Pivot", "O"), (Tool::Liquid, "Liquid", "L"), (Tool::Mask, "Mask", "K")] { if ui.selectable_label(self.tool == t, format!("{l} ({k})")).clicked() { self.set_tool(t); } }
            if ui.selectable_label(self.ext_ui.assets_open, "Assets").clicked() { self.ext_ui.assets_open = !self.ext_ui.assets_open; }
            ui.separator();
            if ui.selectable_label(self.mode == Mode::Setup, "SETUP").clicked() { self.set_mode(Mode::Setup); } if ui.selectable_label(self.mode == Mode::Animate, "ANIMATE").clicked() { self.set_mode(Mode::Animate); }
            ui.separator(); ui.checkbox(&mut self.show_bones, "bones"); ui.checkbox(&mut self.show_mesh, "mesh"); if ui.checkbox(&mut self.fx_on, "fx").changed() { self.dirty = true; }
            if ui.checkbox(&mut self.onion, "onion").on_hover_text("Ghost the previous (red) and next (blue) frames while posing in ANIMATE mode").changed() { self.dirty = true; }
            if self.onion { if ui.add(egui::DragValue::new(&mut self.onion_n).range(1..=4).prefix("+-")).changed() { self.dirty = true; } if ui.add(egui::Slider::new(&mut self.onion_a, 0.1..=0.8).show_value(false)).changed() { self.dirty = true; } }
            ui.separator(); ui.checkbox(&mut self.opts.masks, "masks"); ui.checkbox(&mut self.opts.clip, "clip"); ui.checkbox(&mut self.opts.hidden, "hidden"); ui.checkbox(&mut self.opts.paper, "paper");
            ui.separator(); ui.weak(format!("GPU: {}", self.rs.adapter.get_info().name));
        }); });
        if self.is_ext_tool() { egui::Panel::top("ext_options").show(ui, |ui| self.ext_options_bar(ui)); }
        egui::Panel::bottom("status").show(ui, |ui| { ui.label(&self.status); });
        egui::Panel::bottom("timeline").default_size(210.0).show(ui, |ui| { self.timeline(ui); });
        egui::Panel::left("layers").default_size(270.0).show(ui, |ui| self.layers_panel(ui));
        egui::Panel::right("inspector").default_size(300.0).show(ui, |ui| { egui::ScrollArea::vertical().show(ui, |ui| self.inspector(ui)); });
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(Color32::from_rgb(20, 17, 14))).show(ui, |ui| self.canvas(ui));
        self.assets_window(ctx);

    }
}

impl Rig2d {
    /// Scripted editing session for headless testing: bones, skinning, effects, keys.
    fn scenario(&mut self) {
        let Some(doc) = &self.doc else { return }; let ids: Vec<Id> = doc.nodes.iter().enumerate().filter(|(_, n)| matches!(n.kind, Kind::Layer(_))).map(|(i, _)| i).collect();
        self.refresh_pose();
        self.create_bone([0.0, -700.0], [0.0, -100.0], None); let root = if let Sel::Bone(b) = self.sel { b } else { return };
        self.create_bone([0.0, -100.0], [0.0, 500.0], Some(root));
        let all: Vec<u32> = self.doc.as_ref().unwrap().bones.iter().map(|b| b.id).collect();
        let top = ids[ids.len() - 1];
        if let Some(d) = self.doc.as_mut() { d.auto_bind(top, &all, 2.0); }
        if let Some(d) = self.doc.as_mut() { let fid = d.new_id(); if let Some(l) = d.layer_mut(ids[0]) { l.fx.push(Fx::new(fid, "wind")); } let fid = d.new_id(); if let Some(l) = d.layer_mut(ids[1]) { l.fx.push(Fx::new(fid, "breathe")); } }
        self.set_mode(Mode::Animate); self.sel = Sel::Bone(all[1]);
        for (t, r) in [(0.0, 0.0), (1.0, 25.0), (2.0, 0.0)] { self.t = t; self.refresh_pose(); self.set_chan(Target::Bone(all[1]), Chan::Rot, r); }
        self.t = 1.0; self.sel = Sel::Bone(all[1]); self.commit(); self.dirty = true; self.refresh_pose();
        self.status = format!("scenario: {} bones, bound layer {}, anim keys set", all.len(), top);
        if std::env::var("KILN_ONION").is_ok() { let big = { let d = self.doc.as_ref().unwrap(); let mut v = ids.clone(); v.sort_by_key(|i| std::cmp::Reverse(d.layer(*i).map_or(0, |l| l.w * l.h))); v }; for l in [big[0]] { for (t, r) in [(0.0, 0.0), (1.0, 40.0)] { self.t = t; self.refresh_pose(); self.set_chan(Target::Node(l), Chan::Rot, r); } } self.onion = true; self.onion_n = 3; self.onion_a = 0.6; self.t = 0.5; self.refresh_pose(); self.dirty = true; }
        if std::env::var("KILN_EXT").is_ok() { self.scenario_ext(); }
        if std::env::var("KILN_WEIGHTS").is_ok() { self.scenario_weights(&all); }
        if std::env::var("KILN_ASSETS").is_ok() { self.scenario_assets(); }
        if let Ok(dir) = std::env::var("KILN_EXPORT_DIR") {
            let d = self.doc.as_ref().unwrap(); let anim = d.anims.first().cloned();
            match export::glb(&self.gpu, d, 100.0, false) { Ok((n, b, note)) => { let _ = std::fs::write(format!("{dir}/{n}"), &b); println!("glb: {} bytes — {note}", b.len()); } Err(e) => println!("glb failed: {e}") }
            for fm in Format::ALL { match export::anim_image(&mut self.comp, d, anim.as_ref(), 0.25, fm) { Ok((n, b, note)) => { let _ = std::fs::write(format!("{dir}/{n}{}", if fm == Format::Apng { ".png" } else { "" }), &b); println!("{n}: {} bytes - {note}", b.len()); } Err(e) => println!("anim image failed: {e}") } }
            for frames in [false, true] { match export::sheet(&self.gpu, &mut self.comp, d, anim.as_ref(), 0.25, frames) { Ok((n, b, note)) => { let _ = std::fs::write(format!("{dir}/{n}"), &b); println!("{n}: {} bytes — {note}", b.len()); } Err(e) => println!("sheet failed: {e}") } }
        }
    }
    /// Headless check of tight mesh + weight brush on the largest layer (prints the numbers).
    fn scenario_weights(&mut self, all: &[u32]) {
        let big = { let d = self.doc.as_ref().unwrap(); (0..d.nodes.len()).filter(|i| d.layer(*i).is_some()).max_by_key(|i| d.layer(*i).map_or(0, |l| l.w * l.h)).unwrap() };
        let g = self.gpu.clone();
        if let Some(d) = self.doc.as_mut() { d.auto_bind(big, all, 2.0); if let Some(l) = d.layer_mut(big) { let full = l.geo.n_idx; l.mesh.tight = true; l.rebuild_geo(&g); println!("tight mesh: {} cols x {} rows, indices {} -> {} ({} of {} cells kept)", l.mesh.cols, l.mesh.rows, full, l.geo.n_idx, l.mesh.keep.iter().filter(|k| **k).count(), l.mesh.keep.len()); } }
        self.sel = Sel::Node(big); self.wp_bone = Some(all[1]); self.tool = Tool::Weights; self.wp_radius = 120.0; self.mode = Mode::Setup; self.playing = false; self.dirty = true; self.recompose();
        let origin = Pos2::ZERO; let verts = self.layer_world.iter().find(|(i, _)| *i == big).map(|(_, v)| v.clone()).unwrap(); let c = self.w2s(origin, verts[verts.len() / 2]);
        let sum = |me: &Self| { let b = me.doc.as_ref().unwrap().layer(big).unwrap().bind.as_ref().unwrap().clone(); let slot = b.bones.iter().position(|x| *x == all[1]); let mut t = 0.0f32; for v in 0..b.wt.len() / 4 { for k in 0..4 { if Some(b.idx[v * 4 + k] as usize) == slot { t += b.wt[v * 4 + k]; } } } t };
        let normalised = |me: &Self| { let b = me.doc.as_ref().unwrap().layer(big).unwrap().bind.as_ref().unwrap().clone(); (0..b.wt.len() / 4).all(|v| ((0..4).map(|k| b.wt[v * 4 + k]).sum::<f32>() - 1.0).abs() < 1e-3) };
        let s0 = sum(self); self.wp_mode = 0; for _ in 0..3 { self.paint_weights(origin, c); } let s1 = sum(self);
        self.wp_mode = 1; for _ in 0..6 { self.paint_weights(origin, c); } let s2 = sum(self);
        self.wp_mode = 2; for _ in 0..3 { self.paint_weights(origin, c); } let s3 = sum(self);
        println!("weight brush on bone {}: total weight before {:.2}, after add {:.2}, after subtract {:.2}, after smooth {:.2}, all vertices normalised: {}", all[1], s0, s1, s2, s3, normalised(self));
        self.wp_mode = 0; for _ in 0..4 { self.paint_weights(origin, c); } self.commit(); self.recompose();
        match export::glb(&self.gpu, self.doc.as_ref().unwrap(), 100.0, false) { Ok((_, b, note)) => println!("glb with tight + painted layer: {} bytes - {note}", b.len()), Err(e) => println!("glb failed: {e}") }
    }
    fn scenario_assets(&self) {
        let t0 = std::time::Instant::now(); let list = Tab::assets(self); println!("library assets: {} offered in {:.1} ms (cheap poll)", list.len(), t0.elapsed().as_secs_f32() * 1000.0);
        for a in &list { let t0 = std::time::Instant::now(); let f = (a.files)(); println!("  asset '{}' [{}] -> {} file(s): {} in {:.0} ms", a.name, a.detail, f.len(), f.iter().map(|(n, b)| format!("{n}({}KB)", b.len() / 1024)).collect::<Vec<_>>().join(", "), t0.elapsed().as_secs_f32() * 1000.0); }
    }
    fn open_dialog(&mut self) { if let Some(p) = rfd::FileDialog::new().add_filter("Layered images", &["clip", "psd", "psb", "png", "jpg"]).pick_file() { self.start_open(p); } }
    fn set_tool(&mut self, t: Tool) { if t == Tool::Bone && self.mode == Mode::Animate { self.status = "Draw bones in SETUP mode".into(); return; } self.tool = t; }
    fn set_mode(&mut self, m: Mode) {
        self.mode = m; if m == Mode::Animate { self.ensure_anim(); } else { self.playing = false; if self.tool == Tool::Bone { self.tool = Tool::Select; } }
        self.key_sel = None; self.dirty = true; self.refresh_pose();
    }
    fn toggle_play(&mut self) { self.playing = !self.playing; if self.playing { if let Some(a) = self.cur_anim() { if self.t >= a.length - 1e-4 { self.t = 0.0; } } } self.dirty = true; }
    fn advance(&mut self, dt: f32) {
        let (len, looping) = self.cur_anim().map_or((0.0, true), |a| (a.length, a.looping)); self.t += dt;
        if len > 0.0 && self.t >= len { if looping { self.t %= len; } else { self.t = len; self.playing = false; } }
    }

    fn layers_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| { ui.heading("Layers"); if ui.small_button("+ Group").clicked() { self.add_group(); } if ui.small_button("+ Effect").on_hover_text("Effect layer: applies a Screen FX stack (god rays, rain, bloom...) to everything below it").clicked() { fx_layers::add_effect_layer(self); } if ui.small_button("Delete").clicked() { if let Sel::Node(_) = self.sel { self.delete_sel(); } } });
        egui::ScrollArea::vertical().id_salt("layers_scroll").max_height(ui.available_height() * 0.62).show(ui, |ui| { if let Some(d) = &self.doc { let roots = d.roots.clone(); self.layer_tree(ui, roots); } });
        ui.separator(); ui.horizontal(|ui| { ui.heading("Bones"); if ui.small_button("Delete").clicked() { if let Sel::Bone(_) = self.sel { self.delete_sel(); } } });
        egui::ScrollArea::vertical().id_salt("bones_scroll").show(ui, |ui| {
            let Some(doc) = &self.doc else { return }; let bones: Vec<(u32, String, Option<u32>)> = doc.bones.iter().map(|b| (b.id, b.name.clone(), b.parent)).collect();
            fn walk(app: &mut Rig2d, ui: &mut egui::Ui, bones: &[(u32, String, Option<u32>)], parent: Option<u32>, depth: usize) {
                for (id, name, p) in bones { if *p == parent { ui.horizontal(|ui| { ui.add_space(depth as f32 * 12.0); if ui.selectable_label(app.sel == Sel::Bone(*id), format!("/ {name}")).clicked() { app.sel = Sel::Bone(*id); } }); walk(app, ui, bones, Some(*id), depth + 1); } }
            }
            walk(self, ui, &bones, None, 0);
            if bones.is_empty() { ui.weak("Press B and drag in the view to draw bones."); }
        });
    }
    fn layer_tree(&mut self, ui: &mut egui::Ui, ids: Vec<Id>) {
        for id in ids.into_iter().rev() {
            let (is_group, name, hidden, kids, blended) = { let n = &self.doc.as_ref().unwrap().nodes[id]; (matches!(n.kind, Kind::Group { .. }), n.name.clone(), n.hidden, if let Kind::Group { children } = &n.kind { children.clone() } else { vec![] }, matches!(&n.kind, Kind::Layer(l) if l.blend != Blend::Normal)) };
            ui.horizontal(|ui| {
                let mut vis = !hidden;
                if ui.checkbox(&mut vis, "").changed() { self.doc.as_mut().unwrap().nodes[id].hidden = !vis; self.commit(); }
                if is_group {
                    let resp = egui::CollapsingHeader::new(egui::RichText::new(format!("[+] {name}")).strong()).id_salt(id).default_open(true).show(ui, |ui| { self.layer_tree(ui, kids); });
                    if resp.header_response.clicked() { self.sel = Sel::Node(id); }
                } else if ui.selectable_label(self.sel == Sel::Node(id), format!("{}{}", fx_layers::decorate(self.doc.as_ref().unwrap(), id, &name), if blended { "  (blend)" } else { "" })).clicked() { self.sel = Sel::Node(id); }
            });
        }
    }

    // ------------------------------------------------------------ canvas
    fn canvas(&mut self, ui: &mut egui::Ui) {
        let (resp, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
        let rect = resp.rect;
        let Some(doc) = &self.doc else { return };
        let dsz = vec2(doc.width as f32, doc.height as f32);
        if self.fit_next { self.zoom = (rect.width() / dsz.x).min(rect.height() / dsz.y) * 0.95; self.pan = (rect.size() - dsz * self.zoom) / 2.0; self.fit_next = false; }
        if resp.hovered() { let sc = ui.input(|i| i.smooth_scroll_delta.y); if sc != 0.0 { if let Some(m) = resp.hover_pos() { let f = (sc * 0.0015).exp(); let before = (m - rect.min - self.pan) / self.zoom; self.zoom = (self.zoom * f).clamp(0.01, 64.0); self.pan = m - rect.min - before * self.zoom; } } }
        let origin = rect.min + self.pan;
        let dr = Rect::from_min_size(origin, dsz * self.zoom);
        if let Some(id) = self.tex_id { painter.image(id, dr, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); }

        // ---- interaction
        let fx_took = fx_layers::light_interact(self, ui, &resp, origin);
        let ptr = resp.interact_pointer_pos().or(resp.hover_pos());
        if fx_took {} else if resp.drag_started() {
            let panning = ui.input(|i| i.pointer.middle_down() || i.pointer.secondary_down()) || self.space;
            if let (false, Some(p)) = (panning, ptr) { let p = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos()).unwrap_or(p); self.drag_begin(origin, p); } else { self.drag = Some(Drag::Pan); }
         } else if resp.double_clicked() && self.is_ext_tool() { self.ext_double_click(); } else if resp.clicked() && self.tool != Tool::Bone { if let Some(p) = resp.interact_pointer_pos() { self.click(origin, p); } }
        if resp.dragged() && !fx_took { if let Some(p) = resp.interact_pointer_pos() { let d = resp.drag_delta(); self.drag_move(origin, p, d); } }
        if resp.drag_stopped() && !fx_took { self.drag_end(); }

        // ---- overlays
        let Some(doc) = &self.doc else { return }; let Some(pose) = &self.pose else { return };
        if self.show_mesh || self.tool == Tool::Mesh { if let Sel::Node(id) = self.sel { if let Some((_, v)) = self.layer_world.iter().find(|(i, _)| *i == id) { if let Some(l) = doc.layer(id) {
            let (cols, rows) = (l.geo.cols as usize, l.geo.rows as usize); let s = |k: usize| self.w2s(origin, v[k]); let st = Stroke::new(1.0, Color32::from_rgba_unmultiplied(79, 209, 192, 140));
            if l.mesh.keep.is_empty() {
                for j in 0..=rows { for i in 0..=cols { let k = j * (cols + 1) + i; if i < cols { painter.line_segment([s(k), s(k + 1)], st); } if j < rows { painter.line_segment([s(k), s(k + cols + 1)], st); } } }
                painter.add(egui::Shape::closed_line(vec![s(0), s(cols), s((rows + 1) * (cols + 1) - 1), s(rows * (cols + 1))], Stroke::new(1.5, accent())));
            } else {
                let edge = Stroke::new(1.5, accent());
                for j in 0..rows { for i in 0..cols { if !l.mesh.kept(i, j) { continue; } let k = j * (cols + 1) + i; let (a, b, c, d) = (s(k), s(k + 1), s(k + cols + 2), s(k + cols + 1));
                    for (p0, p1) in [(a, b), (b, c), (c, d), (d, a)] { painter.line_segment([p0, p1], st); }
                    if i == 0 || !l.mesh.kept(i - 1, j) { painter.line_segment([d, a], edge); } if i + 1 == cols || !l.mesh.kept(i + 1, j) { painter.line_segment([b, c], edge); }
                    if j == 0 || !l.mesh.kept(i, j - 1) { painter.line_segment([a, b], edge); } if j + 1 == rows || !l.mesh.kept(i, j + 1) { painter.line_segment([c, d], edge); } } }
            }
            if self.tool == Tool::Weights { if let (Some(bd), Some(bone)) = (&l.bind, self.wp_bone) { if let Some(slot) = bd.bones.iter().position(|b| *b == bone) {
                for k in 0..v.len() { let w: f32 = (0..4).filter(|m| bd.idx[k * 4 + m] as usize == slot).map(|m| bd.wt[k * 4 + m]).sum(); let c = heat(w); painter.circle_filled(s(k), 2.0 + 3.0 * w, c); }
            } } }
            if self.tool == Tool::Mesh { for k in 0..v.len() { painter.rect_filled(Rect::from_center_size(s(k), vec2(5.0, 5.0)), 0.0, Color32::WHITE); } }
        } } } }
        if self.show_bones { for b in &doc.bones {
            let Some((h, t, _)) = self.bone_ends(b.id) else { continue }; let (hs, ts) = (self.w2s(origin, h), self.w2s(origin, t)); let l = (ts - hs).length().max(1.0); let wd = (l * 0.14).clamp(3.0, 11.0);
            let dir = (ts - hs) / l; let nrm = vec2(-dir.y, dir.x); let m = hs + (ts - hs) * 0.18; let sel = self.sel == Sel::Bone(b.id);
            painter.add(egui::Shape::convex_polygon(vec![hs, m + nrm * wd, ts, m - nrm * wd], if sel { Color32::from_rgba_unmultiplied(255, 138, 42, 215) } else { Color32::from_rgba_unmultiplied(63, 184, 168, 180) }, Stroke::new(1.0, Color32::from_rgb(11, 22, 20))));
            if sel { painter.circle_filled(hs, 5.0, Color32::WHITE); painter.circle_filled(ts, 5.0, Color32::WHITE); }
        } }
        if let Sel::Node(id) = self.sel { if let Some((o, r, s)) = self.node_handles(origin, id) {
            let col = if matches!(doc.nodes[id].kind, Kind::Group { .. }) { Color32::from_rgb(229, 140, 255) } else { accent() };
            painter.line_segment([o - vec2(10.0, 0.0), o + vec2(10.0, 0.0)], Stroke::new(1.5, col)); painter.line_segment([o - vec2(0.0, 10.0), o + vec2(0.0, 10.0)], Stroke::new(1.5, col));
            if self.tool == Tool::Select { painter.line_segment([o, r], Stroke::new(1.0, col)); painter.line_segment([o, s], Stroke::new(1.0, col)); painter.circle_filled(r, 6.0, col); painter.rect_filled(Rect::from_center_size(s, vec2(10.0, 10.0)), 0.0, col); }
        } }
        if self.tool == Tool::Weights { if let Some(p) = resp.hover_pos().or(ptr) { painter.circle_stroke(p, self.wp_radius, Stroke::new(1.5, accent())); } }
        if let Some(Drag::BoneDraw { head, tail, .. }) = &self.drag { painter.line_segment([self.w2s(origin, *head), self.w2s(origin, *tail)], Stroke::new(2.0, accent())); }
        fx_layers::light_overlay(self, &painter, origin);
        let _ = pose;
        self.ext_overlay(&painter, origin, resp.hover_pos());
        if let Some(a) = resp.dnd_release_payload::<assets::AssetDrag>() { if let Some(p) = ui.ctx().pointer_interact_pos().or(resp.hover_pos()) { let w = self.s2w(origin, p); if let Some(t) = self.ext_ui.shared.iter().find(|t| t.id == a.0).cloned() { self.asset_add_layer(&t, Some(w)); } } }
    }

    fn click(&mut self, origin: Pos2, p: Pos2) {
        let w = self.s2w(origin, p);
        match self.tool {
            Tool::Liquid | Tool::Mask => self.ext_click(origin, p),
            Tool::Pivot => if let Sel::Node(id) = self.sel { if let (Some(doc), Some(pose)) = (&self.doc, &self.pose) { if let Some(l) = doc.layer(id) {
                let loc = apply(&inv(&pose.nodes[id].world), w[0], w[1]); let (px, py) = (l.pivot[0], l.pivot[1]);
                self.set_pivot(id, (loc[0] / l.w as f32) + px, (loc[1] / l.h as f32) + py); } } },
            Tool::Weights => {
                if let Some(b) = self.hit_bone(origin, p) { self.wp_bone = Some(b); return; }
                if let Sel::Node(id) = self.sel { if self.wp_bone.is_some() && self.doc.as_ref().is_some_and(|d| d.layer(id).is_some_and(|l| l.bind.is_some())) && self.pick(w) == Some(id) { self.paint_weights(origin, p); self.commit(); return; } }
                self.sel = self.pick(w).map_or(Sel::None, Sel::Node);
            }
            _ => {
                if self.show_bones { if let Some(b) = self.hit_bone(origin, p) { self.sel = Sel::Bone(b); return; } }
                self.sel = self.pick(w).map_or(Sel::None, Sel::Node);
            }
        }
    }
    fn hit_bone(&self, origin: Pos2, p: Pos2) -> Option<u32> {
        let doc = self.doc.as_ref()?; let (mut best, mut bd) = (None, 9.0f32);
        for b in &doc.bones { if let Some((h, t, _)) = self.bone_ends(b.id) { let (a, c) = (self.w2s(origin, h), self.w2s(origin, t)); let d = seg_dist(p, a, c); if d < bd { bd = d; best = Some(b.id); } } }
        best
    }
    fn drag_begin(&mut self, origin: Pos2, p: Pos2) {
        let w = self.s2w(origin, p);
        match self.tool {
            Tool::Liquid | Tool::Mask => self.ext_drag_begin(origin, p),
            Tool::Bone => { if self.mode == Mode::Animate { self.status = "Draw bones in SETUP mode".into(); return; }
                let (mut head, mut parent) = (w, None);
                if let Sel::Bone(b) = self.sel { if let Some((_, t, _)) = self.bone_ends(b) { if (self.w2s(origin, t) - p).length() < 16.0 { head = t; parent = Some(b); } } }
                self.drag = Some(Drag::BoneDraw { head, tail: head, parent }); }
            Tool::Weights => {
                if let Sel::Node(id) = self.sel { if self.wp_bone.is_some() && self.doc.as_ref().is_some_and(|d| d.layer(id).is_some_and(|l| l.bind.is_some())) { self.drag = Some(Drag::Paint); self.paint_weights(origin, p); return; } }
                self.status = "Weights: select a skinned layer, pick the bone to paint in the inspector (or click a bone), then drag over the mesh".into(); self.drag = Some(Drag::Pan);
            }
            Tool::Mesh => {
                let Sel::Node(id) = self.sel else { return }; let Some(&(_, ref v)) = self.layer_world.iter().find(|(i, _)| *i == id) else { return };
                let (mut best, mut bd) = (usize::MAX, 12.0f32); for (k, q) in v.iter().enumerate() { let d = (self.w2s(origin, *q) - p).length(); if d < bd { bd = d; best = k; } }
                if best == usize::MAX { return; }
                let (Some(doc), Some(pose)) = (&self.doc, &self.pose) else { return };
                let animate = self.mode == Mode::Animate; let n = v.len();
                let wts: Vec<f32> = (0..n).map(|k| if k == best { 1.0 } else if self.soft > 0.0 { let d = ((v[k][0] - v[best][0]).hypot(v[k][1] - v[best][1])) * self.zoom; (1.0 - d / self.soft).max(0.0).powi(2) } else { 0.0 }).collect();
                let rest = doc.rest_local(id);
                let base: Vec<f32> = if animate { self.cur_anim().and_then(|a| a.nodes.get(&id)).and_then(|t| sample_vec(&t.ffd, self.t, n * 2)).unwrap_or_else(|| vec![0.0; n * 2]) } else { doc.layer(id).map(|l| if l.mesh.off.len() == n * 2 { l.mesh.off.clone() } else { vec![0.0; n * 2] }).unwrap_or_default() };
                let _ = rest;
                let minv = inv(&pose.nodes[id].world);
                if animate { self.ensure_anim(); }
                self.drag = Some(Drag::Vert { node: id, base, wts, w0: w, minv, animate });
            }
            _ => {
                // handles of the selection first
                match self.sel {
                    Sel::Node(id) => if let Some((o, r, s)) = self.node_handles(origin, id) {
                        let t = Target::Node(id); let locked = self.mode == Mode::Animate && self.doc.as_ref().is_some_and(|d| d.is_bound(id));
                        if !locked {
                            if (p - r).length() < 10.0 { self.drag = Some(Drag::Rot { t, rot0: self.cur_val(t, Chan::Rot), a0: (o.y - p.y).atan2(p.x - o.x) }); return; }
                            if (p - s).length() < 10.0 { self.drag = Some(Drag::Scale { t, sx0: self.cur_val(t, Chan::Sx), sy0: self.cur_val(t, Chan::Sy), d0: (p - o).length().max(1.0) }); return; }
                            if (p - o).length() < 12.0 { self.begin_move(t, w); return; }
                        }
                    },
                    Sel::Bone(id) => if let Some((h, t, _)) = self.bone_ends(id) {
                        let (hs, ts) = (self.w2s(origin, h), self.w2s(origin, t));
                        if (p - ts).length() < 10.0 { self.drag = Some(Drag::BoneTail { id, rot0: self.cur_val(Target::Bone(id), Chan::Rot), a0: (w[1] - h[1]).atan2(w[0] - h[0]) }); return; }
                        if (p - hs).length() < 10.0 { self.drag = Some(Drag::BoneHead { id }); return; }
                    },
                    Sel::None => {}
                }
                if self.show_bones { if let Some(b) = self.hit_bone(origin, p) { self.sel = Sel::Bone(b); return; } }
                if let Some(id) = self.pick(w) {
                    self.sel = Sel::Node(id);
                    if self.mode == Mode::Animate && self.doc.as_ref().is_some_and(|d| d.is_bound(id)) { self.status = "This layer follows bones — select a bone to animate it".into(); return; }
                    self.begin_move(Target::Node(id), w);
                } else { self.sel = Sel::None; self.drag = Some(Drag::Pan); }
            }
        }
    }
    /// One brush dab on the selected layer's skin weights (add / subtract / smooth for `wp_bone`), screen-space radius, quadratic falloff.
    fn paint_weights(&mut self, origin: Pos2, p: Pos2) {
        let (Sel::Node(id), Some(bone)) = (self.sel, self.wp_bone) else { return };
        let Some(verts) = self.layer_world.iter().find(|(i, _)| *i == id).map(|(_, v)| v.clone()) else { return };
        let screen: Vec<Pos2> = verts.iter().map(|q| self.w2s(origin, *q)).collect();
        let (r, strength, mode) = (self.wp_radius.max(2.0), self.wp_strength, self.wp_mode);
        let Some(l) = self.doc.as_mut().and_then(|d| d.layer_mut(id)) else { return };
        let (cols, rows) = (l.mesh.cols as usize, l.mesh.rows as usize); let Some(bind) = l.bind.as_mut() else { return };
        if bind.wt.len() != verts.len() * 4 || bind.idx.len() != verts.len() * 4 { return; }
        let slot = match bind.bones.iter().position(|b| *b == bone) { Some(s) => s, None => { if bind.bones.len() >= 250 { return; } bind.bones.push(bone); bind.bones.len() - 1 } };
        let nb = bind.bones.len(); let orig = bind.clone();
        let dense = |v: usize| -> Vec<f32> { let mut d = vec![0.0f32; nb]; for k in 0..4 { let w = orig.wt[v * 4 + k]; if w > 0.0 { d[orig.idx[v * 4 + k] as usize] += w; } } d };
        for v in 0..verts.len() {
            let dist = (screen[v] - p).length(); if dist >= r { continue; }
            let f = (1.0 - dist / r).powi(2) * strength; let mut d = dense(v);
            match mode {
                0 => d[slot] += f,
                1 => d[slot] = (d[slot] - f).max(0.0),
                _ => { let (i, j) = (v % (cols + 1), v / (cols + 1)); let mut nbs = vec![]; if i > 0 { nbs.push(v - 1); } if i < cols { nbs.push(v + 1); } if j > 0 { nbs.push(v - cols - 1); } if j < rows { nbs.push(v + cols + 1); }
                    let mut avg = vec![0.0f32; nb]; for n in &nbs { for (a, b) in avg.iter_mut().zip(dense(*n)) { *a += b / nbs.len() as f32; } }
                    let k = (f * 2.0).min(1.0); for (x, a) in d.iter_mut().zip(avg) { *x += (a - *x) * k; } }
            }
            if d.iter().sum::<f32>() <= 1e-6 { continue; }
            let mut order: Vec<usize> = (0..nb).collect(); order.sort_by(|a, b| d[*b].partial_cmp(&d[*a]).unwrap_or(std::cmp::Ordering::Equal)); order.truncate(4);
            let ts: f32 = order.iter().map(|k| d[*k]).sum();
            for k in 0..4 { if k < order.len() && d[order[k]] > 0.0 { bind.idx[v * 4 + k] = order[k] as u8; bind.wt[v * 4 + k] = d[order[k]] / ts; } else { bind.idx[v * 4 + k] = 0; bind.wt[v * 4 + k] = 0.0; } }
        }
        bump_rev(); self.dirty = true;
    }
    fn begin_move(&mut self, t: Target, w: V2) {
        let (x0, y0) = (self.cur_val(t, Chan::X), self.cur_val(t, Chan::Y));
        let pw = match t { Target::Node(i) => self.pose.as_ref().map_or(IDENT, |p| p.nodes[i].parent_world), Target::Bone(_) => IDENT };
        self.drag = Some(Drag::Move { t, w0: w, x0, y0, pw });
    }
    fn drag_move(&mut self, origin: Pos2, p: Pos2, delta: egui::Vec2) {
        let w = self.s2w(origin, p);
        let Some(d) = self.drag.take() else { return };
        match &d {
            Drag::Pan => { self.pan += delta; }
            Drag::Move { t, w0, x0, y0, pw } => { let s0 = apply(pw, *x0, *y0); let l = apply(&inv(pw), s0[0] + w[0] - w0[0], s0[1] + w[1] - w0[1]); if self.set_chan(*t, Chan::X, l[0]) { self.set_chan(*t, Chan::Y, l[1]); } }
            Drag::Rot { t, rot0, a0 } => if let Target::Node(id) = t { if let Some((o, _, _)) = self.node_handles(origin, *id) { let a = (o.y - p.y).atan2(p.x - o.x); self.set_chan(*t, Chan::Rot, rot0 + wrap_deg((a - a0).to_degrees())); } },
            Drag::Scale { t, sx0, sy0, d0 } => if let Target::Node(id) = t { if let Some((o, _, _)) = self.node_handles(origin, *id) { let k = ((p - o).length() / d0).max(0.01); self.set_chan(*t, Chan::Sx, sx0 * k); self.set_chan(*t, Chan::Sy, sy0 * k); } },
            Drag::BoneHead { id } => {
                let par = self.doc.as_ref().and_then(|d| d.bones.iter().find(|b| b.id == *id)).and_then(|b| b.parent); let pw = par.and_then(|p| self.pose.as_ref()?.bones.get(&p)).map_or(IDENT, |b| b.world);
                let l = apply(&inv(&pw), w[0], w[1]); if self.set_chan(Target::Bone(*id), Chan::X, l[0]) { self.set_chan(Target::Bone(*id), Chan::Y, l[1]); }
            }
            Drag::BoneTail { id, rot0, a0 } => {
                if let Some((h, _, wm)) = self.bone_ends(*id) { let a = (w[1] - h[1]).atan2(w[0] - h[0]); self.set_chan(Target::Bone(*id), Chan::Rot, rot0 + wrap_deg((a - a0).to_degrees()));
                    if self.mode == Mode::Setup { let len = (w[0] - h[0]).hypot(w[1] - h[1]) / wm[0].hypot(wm[1]).max(1e-6); if let Some(b) = self.doc.as_mut().and_then(|d| d.bones.iter_mut().find(|b| b.id == *id)) { b.len = len.max(2.0); } self.dirty = true; self.refresh_pose(); } }
            }
            Drag::BoneDraw { .. } => {}
            Drag::Vert { node, base, wts, w0, minv, animate } => {
                let (dx, dy) = (w[0] - w0[0], w[1] - w0[1]); let (lx, ly) = (minv[0] * dx + minv[2] * dy, minv[1] * dx + minv[3] * dy);
                let mut v = base.clone(); for (i, k) in wts.iter().enumerate() { if *k != 0.0 { v[i * 2] += lx * k; v[i * 2 + 1] += ly * k; } }
                let (time, aid) = (self.t, self.anim);
                if let Some(doc) = self.doc.as_mut() { if *animate { if let Some(a) = aid.and_then(|aid| doc.anims.iter_mut().find(|a| a.id == aid)) { set_vkey(&mut a.nodes.entry(*node).or_default().ffd, time, v); } } else if let Some(l) = doc.layer_mut(*node) { l.mesh.off = v; } }
                bump_rev(); self.dirty = true;
            }
            Drag::Paint => self.paint_weights(origin, p),
            Drag::Key => {}
            Drag::Ext => self.ext_drag_move(origin, p),
        }
        if let Drag::BoneDraw { head, parent, .. } = &d { self.drag = Some(Drag::BoneDraw { head: *head, tail: w, parent: *parent }); } else { self.drag = Some(d); }
    }
    fn drag_end(&mut self) {
        let Some(d) = self.drag.take() else { return };
        match d {
            Drag::BoneDraw { head, tail, parent } => { if (head[0] - tail[0]).hypot(head[1] - tail[1]) * self.zoom > 8.0 { self.create_bone(head, tail, parent); } }
            Drag::Pan | Drag::Key => {}
            Drag::Ext => self.ext_drag_end(),
            _ => self.commit(),
        }
        self.dirty = true;
    }

    // ------------------------------------------------------------ timeline
    fn timeline(&mut self, ui: &mut egui::Ui) {
        // transport
        ui.horizontal_wrapped(|ui| {
            let anims: Vec<(u32, String)> = self.doc.as_ref().map(|d| d.anims.iter().map(|a| (a.id, a.name.clone())).collect()).unwrap_or_default();
            let cur_name = self.cur_anim().map(|a| a.name.clone()).unwrap_or_else(|| "— none —".into());
            egui::ComboBox::from_id_salt("anim").selected_text(cur_name).show_ui(ui, |ui| { for (id, n) in &anims { if ui.selectable_value(&mut self.anim, Some(*id), n).clicked() { self.t = 0.0; self.dirty = true; self.refresh_pose(); } } });
            if ui.button("+").on_hover_text("new animation").clicked() { if let Some(d) = self.doc.as_mut() { let id = d.new_id(); let n = d.anims.len() + 1; d.anims.push(Anim::new(id, &format!("anim{n}"))); self.anim = Some(id); self.t = 0.0; self.commit(); } }
            if ui.button("Dup").on_hover_text("duplicate").clicked() { if let Some(a) = self.cur_anim().cloned() { if let Some(d) = self.doc.as_mut() { let mut c = a; c.id = d.new_id(); c.name = format!("{}_copy", c.name); self.anim = Some(c.id); d.anims.push(c); self.commit(); } } }
            if ui.button("Del").on_hover_text("delete").clicked() { if let (Some(aid), Some(d)) = (self.anim, self.doc.as_mut()) { d.anims.retain(|a| a.id != aid); self.anim = d.anims.first().map(|a| a.id); self.playing = false; self.commit(); } }
            ui.separator();
            if ui.button(if self.playing { "Stop" } else { "Play" }).clicked() { self.toggle_play(); }
            let len = self.cur_anim().map_or(0.0, |a| a.length);
            if ui.add(egui::DragValue::new(&mut self.t).speed(0.01).range(0.0..=len.max(0.0)).suffix(" s").fixed_decimals(2)).changed() { self.dirty = true; self.refresh_pose(); }
            if let Some(aid) = self.anim { let mut changed = false;
                if let Some(a) = self.doc.as_mut().and_then(|d| d.anims.iter_mut().find(|a| a.id == aid)) {
                    changed |= ui.add(egui::DragValue::new(&mut a.length).speed(0.05).range(0.1..=600.0).prefix("len ").suffix(" s")).changed();
                    changed |= ui.add(egui::DragValue::new(&mut a.fps).speed(0.5).range(1.0..=120.0).prefix("fps ")).changed();
                    changed |= ui.checkbox(&mut a.looping, "loop").changed();
                    let n = &mut a.name; ui.add(egui::TextEdit::singleline(n).desired_width(90.0));
                }
                if changed { bump_rev(); self.commit(); } }
            if let Some(KeyRef::Chan(t, c, ix)) = self.key_sel { let cur = self.cur_anim().and_then(|a| match t { Target::Node(i) => a.nodes.get(&i), Target::Bone(b) => a.bones.get(&b) }).and_then(|tr| tr.chan(c).get(ix)).map(|k| k.e);
                if let Some(mut e) = cur { let before = e; egui::ComboBox::from_id_salt("ease").selected_text(format!("{e:?}")).show_ui(ui, |ui| { for x in [Ease::Linear, Ease::Smooth, Ease::In, Ease::Out, Ease::Step] { ui.selectable_value(&mut e, x, format!("{x:?}")); } });
                    if e != before { let aid = self.anim; if let Some(a) = self.doc.as_mut().and_then(|d| d.anims.iter_mut().find(|a| Some(a.id) == aid)) { let tr = match t { Target::Node(i) => a.nodes.get_mut(&i), Target::Bone(b) => a.bones.get_mut(&b) }; if let Some(k) = tr.and_then(|tr| tr.chan_mut(c).get_mut(ix)) { k.e = e; } } bump_rev(); self.commit(); } }
                if ui.button("Delete key").clicked() { self.delete_key(); } }
            if ui.button("Key (I)").clicked() { self.key_selected(); }
        });
        // dope sheet
        let rows: Vec<(String, Option<Chan>)> = match self.sel { Sel::Node(_) => Chan::ALL.iter().map(|c| (c.label().to_string(), Some(*c))).chain(std::iter::once(("Deform".to_string(), None))).collect(), Sel::Bone(_) => Chan::ALL[..5].iter().map(|c| (c.label().to_string(), Some(*c))).collect(), Sel::None => vec![] };
        let (resp, painter) = ui.allocate_painter(vec2(ui.available_width(), ui.available_height()), egui::Sense::click_and_drag());
        let rect = resp.rect; painter.rect_filled(rect, 0.0, Color32::from_rgb(20, 17, 13));
        let Some(a) = self.cur_anim().cloned() else { painter.text(rect.left_center() + vec2(12.0, 0.0), egui::Align2::LEFT_CENTER, "No animation yet — switch to ANIMATE (Tab) and move something, or press +.", egui::FontId::proportional(12.0), Color32::from_rgb(138, 127, 104)); return };
        let (x0, ruler, row_h) = (rect.min.x + 62.0, 20.0, 18.0); let pps = ((rect.width() - 62.0 - 14.0) / a.length.max(0.1)).max(10.0);
        let t2x = |t: f32| x0 + t * pps; let x2t = |x: f32| ((x - x0) / pps).clamp(0.0, a.length);
        let step = if pps > 160.0 { 0.1 } else if pps > 60.0 { 0.25 } else if pps > 28.0 { 0.5 } else { 1.0 };
        let mut t = 0.0; while t <= a.length + 1e-4 { let x = t2x(t); painter.line_segment([pos2(x, rect.min.y + ruler - 5.0), pos2(x, rect.max.y)], Stroke::new(1.0, Color32::from_rgb(58, 50, 39))); painter.text(pos2(x + 3.0, rect.min.y + 9.0), egui::Align2::LEFT_CENTER, format!("{t:.2}"), egui::FontId::proportional(10.0), Color32::from_rgb(138, 127, 104)); t += step; }
        painter.rect_filled(Rect::from_min_max(pos2(t2x(a.length), rect.min.y), rect.max), 0.0, Color32::from_black_alpha(90));
        let tr: Option<&Track> = match self.sel { Sel::Node(i) => a.nodes.get(&i), Sel::Bone(b) => a.bones.get(&b), Sel::None => None };
        let mut keys_px: Vec<(Pos2, KeyRef)> = vec![];
        for (r, (label, chan)) in rows.iter().enumerate() {
            let y = rect.min.y + ruler + r as f32 * row_h; if y + row_h > rect.max.y { break; }
            painter.rect_filled(Rect::from_min_size(pos2(rect.min.x, y), vec2(t2x(a.length) - rect.min.x, row_h)), 0.0, if r % 2 == 1 { Color32::from_rgb(24, 20, 16) } else { Color32::from_rgb(27, 23, 18) });
            painter.text(pos2(rect.min.x + 6.0, y + row_h / 2.0), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(10.0), Color32::from_rgb(185, 173, 148));
            let mut add = |t: f32, kr: KeyRef, ffd: bool| { let p = pos2(t2x(t), y + row_h / 2.0); let on = self.key_sel == Some(kr);
                painter.add(egui::Shape::convex_polygon(vec![p + vec2(0.0, -5.0), p + vec2(5.0, 0.0), p + vec2(0.0, 5.0), p + vec2(-5.0, 0.0)], if on { accent() } else if ffd { Color32::from_rgb(229, 140, 255) } else { Color32::from_rgb(79, 209, 192) }, Stroke::new(1.0, Color32::BLACK))); keys_px.push((p, kr)); };
            if let (Some(tr), Some(c)) = (tr, chan) { let target = match self.sel { Sel::Node(i) => Target::Node(i), Sel::Bone(b) => Target::Bone(b), Sel::None => continue }; for (ix, k) in tr.chan(*c).iter().enumerate() { add(k.t, KeyRef::Chan(target, *c, ix), false); } }
            else if let (Some(tr), None, Sel::Node(i)) = (tr, chan, self.sel) { for (ix, k) in tr.ffd.iter().enumerate() { add(k.t, KeyRef::Ffd(i, ix), true); } }
        }
        let px = t2x(self.t); painter.line_segment([pos2(px, rect.min.y), pos2(px, rect.max.y)], Stroke::new(1.5, Color32::from_rgb(255, 106, 26)));
        if resp.drag_started() || resp.clicked() { if let Some(p) = (if resp.drag_started() { ui.input(|i| i.pointer.press_origin()) } else { None }).or(resp.interact_pointer_pos()) {
            let hit = keys_px.iter().filter(|(k, _)| (k.x - p.x).abs() < 8.0 && (k.y - p.y).abs() < row_h / 2.0).min_by(|a, b| (a.0.x - p.x).abs().partial_cmp(&(b.0.x - p.x).abs()).unwrap());
            if let Some((kp, kr)) = hit { self.key_sel = Some(*kr); self.t = x2t(kp.x); self.drag = Some(Drag::Key); } else { self.key_sel = None; self.drag = Some(Drag::Pan); self.t = x2t(p.x); }
            self.dirty = true; self.refresh_pose();
        } }
        if resp.dragged() { if let Some(p) = resp.interact_pointer_pos() {
            let snap = |t: f32| (t * a.fps).round() / a.fps; let t = snap(x2t(p.x));
            if let (Some(Drag::Key), Some(kr)) = (&self.drag, self.key_sel) { let aid = a.id;
                if let Some(an) = self.doc.as_mut().and_then(|d| d.anims.iter_mut().find(|x| x.id == aid)) {
                    match kr { KeyRef::Chan(tg, c, ix) => { let tr = match tg { Target::Node(i) => an.nodes.get_mut(&i), Target::Bone(b) => an.bones.get_mut(&b) }; if let Some(tr) = tr { let keys = tr.chan_mut(c); if ix < keys.len() { keys[ix].t = t; let moved = keys[ix].v; keys.sort_by(|p, q| p.t.partial_cmp(&q.t).unwrap()); let nix = keys.iter().position(|k| k.t == t && k.v == moved).unwrap_or(ix); self.key_sel = Some(KeyRef::Chan(tg, c, nix)); } } }
                        KeyRef::Ffd(i, ix) => { if let Some(tr) = an.nodes.get_mut(&i) { if ix < tr.ffd.len() { tr.ffd[ix].t = t; tr.ffd.sort_by(|p, q| p.t.partial_cmp(&q.t).unwrap()); } } } }
                } self.t = t; bump_rev();
            } else { self.t = t; }
            self.dirty = true; self.refresh_pose();
        } }
        if resp.drag_stopped() { if matches!(self.drag, Some(Drag::Key)) { self.commit(); } self.drag = None; }
    }

    // ------------------------------------------------------------ inspector
    fn chan_field(&mut self, ui: &mut egui::Ui, t: Target, c: Chan, speed: f32) {
        let mut v = self.cur_val(t, c);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(c.label()).small()); let r = ui.add(egui::DragValue::new(&mut v).speed(speed).max_decimals(2));
            if r.changed() { self.set_chan(t, c, v); } if r.drag_stopped() || r.lost_focus() { self.commit(); }
            if self.mode == Mode::Animate && ui.small_button("key").clicked() { self.set_chan(t, c, v); self.commit(); }
        });
    }
    fn inspector(&mut self, ui: &mut egui::Ui) {
        ui.heading("Inspector");
        match self.sel {
            Sel::None => { ui.weak("Select a layer, group or bone."); }
            Sel::Bone(b) => {
                let Some(bone) = self.doc.as_ref().and_then(|d| d.bones.iter().find(|x| x.id == b)).cloned() else { return };
                let mut name = bone.name.clone(); if ui.text_edit_singleline(&mut name).changed() { if let Some(x) = self.doc.as_mut().and_then(|d| d.bones.iter_mut().find(|x| x.id == b)) { x.name = name; } }
                let t = Target::Bone(b); for c in [Chan::X, Chan::Y, Chan::Rot, Chan::Sx, Chan::Sy] { self.chan_field(ui, t, c, if matches!(c, Chan::Sx | Chan::Sy) { 0.02 } else { 1.0 }); }
                let mut len = bone.len; if ui.add(egui::DragValue::new(&mut len).speed(1.0).range(1.0..=10000.0).prefix("length ")).changed() { if let Some(x) = self.doc.as_mut().and_then(|d| d.bones.iter_mut().find(|x| x.id == b)) { x.len = len; } self.dirty = true; self.refresh_pose(); }
            }
            Sel::Node(id) => self.node_inspector(ui, id),
        }
        ui.separator(); self.export_panel(ui);
    }
    fn node_inspector(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(doc) = &self.doc else { return }; if id >= doc.nodes.len() { return; }
        let is_layer = doc.layer(id).is_some();
        let mut name = doc.nodes[id].name.clone(); let mut hidden = doc.nodes[id].hidden;
        if ui.text_edit_singleline(&mut name).changed() { if let Some(d) = self.doc.as_mut() { d.nodes[id].name = name; } }
        if ui.checkbox(&mut hidden, "hidden").changed() { if let Some(d) = self.doc.as_mut() { d.nodes[id].hidden = hidden; } self.commit(); }
        let t = Target::Node(id); for c in Chan::ALL { self.chan_field(ui, t, c, if matches!(c, Chan::Sx | Chan::Sy | Chan::Alpha) { 0.02 } else { 1.0 }); }
        // move between groups
        let groups: Vec<(Id, String)> = self.doc.as_ref().unwrap().nodes.iter().enumerate().filter(|(i, n)| matches!(n.kind, Kind::Group { .. }) && *i != id && self.doc.as_ref().unwrap().roots.contains(i) || self.doc.as_ref().unwrap().nodes[*i].parent.is_some() && matches!(n.kind, Kind::Group { .. }) && *i != id).map(|(i, n)| (i, n.name.clone())).collect();
        ui.horizontal(|ui| { ui.menu_button("Move to group...", |ui| { if ui.button("(none)").clicked() { self.reparent(id, None); ui.close(); } for (gid, gn) in &groups { if ui.button(gn).clicked() { self.reparent(id, Some(*gid)); ui.close(); } } });
            if ui.small_button("up").clicked() { self.move_in_parent(id, 1); } if ui.small_button("down").clicked() { self.move_in_parent(id, -1); }
            if !is_layer && ui.small_button("Ungroup").clicked() { self.ungroup(id); } });
        self.ext_inspector(ui, id);
        if !is_layer { return; }
        if self.doc.as_ref().is_some_and(|d| d.fx.is_effect(id)) { fx_layers::effect_inspector(self, ui, id); return; }
        ui.separator();
        let (mut blend, mut cols, mut rows_n) = { let l = self.doc.as_ref().unwrap().layer(id).unwrap(); (l.blend, l.mesh.cols, l.mesh.rows) };
        let before = blend;
        egui::ComboBox::from_label("blend").selected_text(blend.label()).show_ui(ui, |ui| { for b in Blend::ALL { ui.selectable_value(&mut blend, b, b.label()); } });
        if blend != before { if let Some(l) = self.doc.as_mut().and_then(|d| d.layer_mut(id)) { l.blend = blend; } self.commit(); }
        if blend != Blend::Normal { ui.weak("Blend modes show in the preview and sprite sheets. glTF has none, so .glb export uses Normal."); }
        ui.collapsing("Mesh & skin", |ui| {
            ui.horizontal(|ui| { let a = ui.add(egui::DragValue::new(&mut cols).range(1..=60).prefix("cols ")); let b = ui.add(egui::DragValue::new(&mut rows_n).range(1..=60).prefix("rows "));
                if a.drag_stopped() || b.drag_stopped() || a.lost_focus() || b.lost_focus() { let g = self.gpu.clone(); if let Some(d) = self.doc.as_mut() { if d.layer(id).is_some_and(|l| l.mesh.cols != cols || l.mesh.rows != rows_n) { d.set_grid(&g, id, cols, rows_n); } } self.commit(); } });
            { let tight = self.doc.as_ref().unwrap().layer(id).is_some_and(|l| l.mesh.tight); let mut t2 = tight;
              if ui.checkbox(&mut t2, "Tight mesh").on_hover_text("Trim the grid to the cells that touch the layer's opaque pixels (fewer triangles, no empty quads in exports); raise cols / rows for a closer fit").changed() {
                  let g = self.gpu.clone(); if let Some(l) = self.doc.as_mut().and_then(|d| d.layer_mut(id)) { l.mesh.tight = t2; l.rebuild_geo(&g); } bump_rev(); self.commit(); } }
            ui.horizontal(|ui| { if ui.button("Reset shape").clicked() { if let Some(l) = self.doc.as_mut().and_then(|d| d.layer_mut(id)) { l.mesh.off.clear(); } bump_rev(); self.commit(); } if ui.button("Mesh tool (M)").clicked() { self.tool = Tool::Mesh; } });
            ui.add(egui::Slider::new(&mut self.soft, 0.0..=400.0).text("soft radius px"));
            ui.horizontal(|ui| { ui.label("pivot"); for (l, x, y) in [("ctr", 0.5, 0.5), ("bottom", 0.5, 0.0), ("top", 0.5, 1.0), ("left", 0.0, 0.5), ("right", 1.0, 0.5)] { if ui.small_button(l).clicked() { self.set_pivot(id, x, y); } } if ui.small_button("pick").clicked() { self.tool = Tool::Pivot; } });
            let bones: Vec<(u32, String)> = self.doc.as_ref().unwrap().bones.iter().map(|b| (b.id, b.name.clone())).collect();
            if bones.is_empty() { ui.weak("Draw bones (B) to skin this layer."); } else {
                if self.bind_set.is_empty() { self.bind_set = bones.iter().map(|b| b.0).collect(); }
                ui.horizontal_wrapped(|ui| { for (bid, bn) in &bones { let mut on = self.bind_set.contains(bid); if ui.checkbox(&mut on, bn).changed() { if on { self.bind_set.insert(*bid); } else { self.bind_set.remove(bid); } } } });
                ui.add(egui::Slider::new(&mut self.sharp, 0.5..=8.0).text("sharpness"));
                ui.separator(); ui.label(egui::RichText::new("Weight brush (W)").strong());
                egui::ComboBox::from_id_salt("wp_bone").selected_text(bones.iter().find(|b| Some(b.0) == self.wp_bone).map_or("- paint bone -", |b| b.1.as_str())).show_ui(ui, |ui| { for (bid, bn) in &bones { ui.selectable_value(&mut self.wp_bone, Some(*bid), bn); } });
                ui.horizontal(|ui| { for (m, l) in [(0u8, "add"), (1, "subtract"), (2, "smooth")] { ui.selectable_value(&mut self.wp_mode, m, l); } });
                ui.add(egui::Slider::new(&mut self.wp_radius, 5.0..=200.0).text("radius px")); ui.add(egui::Slider::new(&mut self.wp_strength, 0.02..=1.0).text("strength"));
                if ui.button("Weights tool (W)").clicked() { self.tool = Tool::Weights; }
                let bound = self.doc.as_ref().unwrap().layer(id).is_some_and(|l| l.bind.is_some());
                ui.horizontal(|ui| { if ui.button(if bound { "Re-bind (auto weights)" } else { "Bind (auto weights)" }).clicked() { let set: Vec<u32> = bones.iter().map(|b| b.0).filter(|b| self.bind_set.contains(b)).collect(); let sh = self.sharp; if let Some(d) = self.doc.as_mut() { d.auto_bind(id, &set, sh); } bump_rev(); self.commit(); }
                    if ui.button("Unbind").clicked() { if let Some(l) = self.doc.as_mut().and_then(|d| d.layer_mut(id)) { l.bind = None; } bump_rev(); self.commit(); } });
            }
        });
        // effects
        ui.separator(); ui.horizontal(|ui| { ui.strong("Effects"); ui.menu_button("+ Add effect", |ui| { for g in FX_GROUPS { ui.label(egui::RichText::new(g).small().weak()); for d in FX.iter().filter(|d| d.group == g) { if ui.button(d.label).on_hover_text(d.desc).clicked() { let fid = self.doc.as_mut().map(|x| x.new_id()).unwrap_or(0); if let Some(l) = self.doc.as_mut().and_then(|d| d.layer_mut(id)) { l.fx.push(Fx::new(fid, d.id)); } bump_rev(); self.commit(); ui.close(); } } } }); });
        if !self.show_anim() { ui.weak("Effects preview while playing (Space) or in ANIMATE mode."); }
        let n_fx = self.doc.as_ref().unwrap().layer(id).map_or(0, |l| l.fx.len()); let mut remove: Option<usize> = None; let mut changed = false; let mut committed = false;
        for i in 0..n_fx {
            let Some(l) = self.doc.as_mut().and_then(|d| d.layer_mut(id)) else { break }; let fx = &mut l.fx[i]; let Some(def) = fx_def(&fx.ty) else { continue };
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| { let on = ui.checkbox(&mut fx.on, "").changed(); changed |= on; committed |= on; ui.label(egui::RichText::new(def.label).strong().color(accent())).on_hover_text(def.desc); if ui.small_button("x").clicked() { remove = Some(i); } });
                for p in def.params {
                    let mut v = fx.param(p.key);
                    if !p.choice.is_empty() { let mut ix = v as usize; egui::ComboBox::from_id_salt((id, i, p.key)).selected_text(p.choice[ix.min(p.choice.len() - 1)]).show_ui(ui, |ui| { for (k, c) in p.choice.iter().enumerate() { if ui.selectable_value(&mut ix, k, *c).changed() { committed = true; } } }); if ix as f32 != v { fx.p.insert(p.key.into(), ix as f32); changed = true; } }
                    else { let r = ui.add(egui::Slider::new(&mut v, p.min..=p.max).text(p.label)); if r.changed() { fx.p.insert(p.key.into(), v); changed = true; } if r.drag_stopped() { committed = true; } }
                }
                if fx.ty == "tint" { let mut c = egui::Color32::from_rgb((fx.color[0] * 255.0) as u8, (fx.color[1] * 255.0) as u8, (fx.color[2] * 255.0) as u8); if ui.color_edit_button_srgba(&mut c).changed() { fx.color = [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0]; changed = true; committed = true; } }
                let r1 = ui.add(egui::Slider::new(&mut fx.amount, 0.0..=3.0).text("amount")); let r2 = ui.add(egui::DragValue::new(&mut fx.start).speed(0.05).range(0.0..=600.0).prefix("from ")); let r3 = ui.add(egui::DragValue::new(&mut fx.end).speed(0.05).range(0.0..=600.0).prefix("to "));
                changed |= r1.changed() || r2.changed() || r3.changed(); committed |= r1.drag_stopped() || r2.lost_focus() || r3.lost_focus();
            });
        }
        if let Some(i) = remove { if let Some(l) = self.doc.as_mut().and_then(|d| d.layer_mut(id)) { l.fx.remove(i); } changed = true; committed = true; }
        if changed { bump_rev(); self.dirty = true; } if committed { self.commit(); }
        fx_layers::layer_shader_section(self, ui, id);
    }
    fn export_panel(&mut self, ui: &mut egui::Ui) {
        ui.heading("Export");
        ui.horizontal(|ui| { ui.add(egui::DragValue::new(&mut self.ppu).range(1.0..=10000.0).prefix("px/unit ")); ui.checkbox(&mut self.cutout, "cutout"); });
        if ui.button("Export .glb (Godot)").clicked() { self.run_export(0); }
        if let Some(k) = fx_layers::glb_warning(self, ui) { self.run_export(k); }
        ui.horizontal(|ui| { ui.add(egui::DragValue::new(&mut self.sheet_scale).range(0.1..=4.0).speed(0.05).prefix("scale ")); });
        ui.horizontal(|ui| { if ui.button("Sprite sheet + .tres").clicked() { self.run_export(1); } if ui.button("PNG frames").clicked() { self.run_export(2); } });
        ui.horizontal(|ui| { if ui.button("Animated GIF").on_hover_text("Transparent, palette quantised in parallel").clicked() { self.run_export(3); } if ui.button("Animated APNG").on_hover_text("Lossless, full alpha").clicked() { self.run_export(4); } });
        ui.horizontal(|ui| { for (k, f, tip) in [(5u8, Format::Mp4, "H.264 (NVENC on the GPU when available), opaque over black"), (6, Format::Webm, "VP9 with alpha"), (7, Format::Mov, "ProRes 4444 with alpha, for video editors")] { if Format::video_available_ui(f) && ui.button(f.label()).on_hover_text(tip).clicked() { self.run_export(k); } } });
    }
    fn run_export(&mut self, kind: u8) {
        let Some(doc) = &self.doc else { return };
        let anim = self.cur_anim().cloned().or_else(|| doc.anims.first().cloned());
        let res = match kind { 0 => export::glb(&self.gpu, doc, self.ppu, self.cutout), 3 => export::anim_image(&mut self.comp, doc, anim.as_ref(), self.sheet_scale, Format::Gif), 4 => export::anim_image(&mut self.comp, doc, anim.as_ref(), self.sheet_scale, Format::Apng), 5 => export::anim_image(&mut self.comp, doc, anim.as_ref(), self.sheet_scale, Format::Mp4), 6 => export::anim_image(&mut self.comp, doc, anim.as_ref(), self.sheet_scale, Format::Webm), 7 => export::anim_image(&mut self.comp, doc, anim.as_ref(), self.sheet_scale, Format::Mov), 1 => export::sheet(&self.gpu, &mut self.comp, doc, anim.as_ref(), self.sheet_scale, false), _ => export::sheet(&self.gpu, &mut self.comp, doc, anim.as_ref(), self.sheet_scale, true) };
        match res { Ok((name, bytes, note)) => {
            if let Some(p) = rfd::FileDialog::new().set_file_name(&name).save_file() { match std::fs::write(&p, &bytes) { Ok(_) => self.status = format!("Exported {} — {}", p.display(), note), Err(e) => self.status = format!("Write failed: {e}") } } }
            Err(e) => self.status = format!("Export failed: {e}") }
        self.dirty = true;
    }
}

/// blue -> cyan -> yellow -> red weight colour
fn heat(w: f32) -> Color32 { let w = w.clamp(0.0, 1.0); let (r, g, b) = if w < 0.5 { (0.0, w * 2.0, 1.0 - w * 2.0) } else { ((w - 0.5) * 2.0, 1.0 - (w - 0.5) * 2.0, 0.0) }; Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8) }
fn wrap_deg(a: f32) -> f32 { ((a + 540.0) % 360.0) - 180.0 }
fn seg_dist(p: Pos2, a: Pos2, b: Pos2) -> f32 { let d = b - a; let l2 = d.length_sq().max(1e-9); let t = (((p - a).x * d.x + (p - a).y * d.y) / l2).clamp(0.0, 1.0); (a + d * t - p).length() }

/// Everything needed to rebuild the rig on a worker thread: the project JSON plus cloned GPU texture handles (cheap; pixels are read back lazily).
pub struct RigSnap { gpu: Gpu, json: String, layers: Vec<(Id, GpuTex)>, masks: Vec<GpuTex>, doc: Mutex<Option<(Doc, Compositor)>> }
fn clone_tex(t: &GpuTex) -> GpuTex { GpuTex { tex: t.tex.clone(), view: t.view.clone(), w: t.w, h: t.h } }
impl RigSnap {
    fn new(gpu: &Gpu, doc: &Doc) -> RigSnap {
        let mut masks: Vec<Arc<GpuMask>> = vec![]; let json = doc.project_json(&mut masks);
        let layers = doc.nodes.iter().enumerate().filter_map(|(i, n)| if let Kind::Layer(l) = &n.kind { Some((i, clone_tex(&l.color))) } else { None }).collect();
        RigSnap { gpu: gpu.clone(), json, layers, masks: masks.iter().map(|m| clone_tex(&m.tex)).collect(), doc: Mutex::new(None) }
    }
    /// Re-load the document (once, on first use) and run `f` with it and a compositor.
    fn with<R>(&self, f: impl FnOnce(&Gpu, &Doc, &mut Compositor) -> anyhow::Result<R>) -> anyhow::Result<R> {
        let mut g = self.doc.lock().map_err(|_| anyhow::anyhow!("rig snapshot poisoned"))?;
        if g.is_none() {
            let gp = &self.gpu;
            let d = Doc::from_project(gp, &self.json, &|id| self.layers.iter().find(|l| l.0 == id).map(|(_, t)| (t.w, t.h, gp.read_tex(t, 4))),
                &|i| self.masks.get(i).map(|t| crate::doc::LoadedMask { w: t.w, h: t.h, a: gp.read_tex(t, 1) }))?;
            *g = Some((d, Compositor::new(gp)));
        }
        let (d, c) = g.as_mut().unwrap(); f(&self.gpu, d, c)
    }
}
fn hash_str(s: &str) -> u64 { use std::hash::{Hash, Hasher}; let mut h = std::collections::hash_map::DefaultHasher::new(); s.hash(&mut h); h.finish() }

impl Tab for Rig2d {
    fn id(&self) -> &'static str { "rig2d" }
    fn title(&self) -> &'static str { "RIG 2D" }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) { self.ext_ui.shared = cx.shared.textures.clone(); self.draw(ui); }
    fn open_path(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        let ok = p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["clip", "psd", "psb", "png", "jpg", "jpeg"].contains(&e.to_lowercase().as_str()));
        if ok { self.start_open(p.to_path_buf()); } ok
    }
    fn save_entries(&self, cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> { self.doc.as_ref().map(|d| project::entries(cx.gpu, d)).unwrap_or_default() }
    fn load_entries(&mut self, e: &std::collections::HashMap<String, Vec<u8>>, cx: &mut TabCtx) {
        if !e.contains_key("doc.json") { return; }
        match project::from_entries(cx.gpu, e) { Ok(doc) => { self.undo.clear(); self.redo.clear(); self.undo.push(doc.snapshot()); self.anim = doc.anims.first().map(|a| a.id); self.doc = Some(doc); self.sel = Sel::None; self.dirty = true; self.fit_next = true; self.t = 0.0; self.mode = Mode::Setup; self.playing = false; bump_rev(); self.status = "Rig loaded".into(); } Err(er) => self.status = format!("Could not load rig: {er}") }
    }
    fn ready(&self) -> bool { self.doc.is_some() && self.loading.is_none() }
    /// The rig as Library assets: .glb on demand, and per clip a sprite sheet + SpriteFrames .tres and an animated GIF. Cheap to poll (the committed undo snapshot is the change token);
    /// the heavy work (GPU readback, re-load, render, encode) happens inside the closures, when the Library actually exports.
    fn assets(&self) -> Vec<library::Provided> {
        let Some(doc) = &self.doc else { return vec![] }; let Some(token) = self.undo.last() else { return vec![] };
        let h = hash_str(token);
        let snap = { let mut c = self.snap_cache.borrow_mut(); if c.as_ref().map_or(true, |(k, _)| *k != h) { *c = Some((h, Arc::new(RigSnap::new(&self.gpu, doc)))); } c.as_ref().unwrap().1.clone() };
        let tag = format!("#{:04x}", h & 0xffff); let src = "rig2d".to_string();
        let mut v = vec![]; let (ppu, cutout) = (self.ppu, self.cutout);
        let s = snap.clone(); v.push(library::Provided { source: src.clone(), kind: library::AssetKind::Model, name: "Rig 2D character".into(), detail: format!("{} bones, glTF skeleton + meshes + clips {tag}", doc.bones.len()),
            files: Arc::new(move || s.with(|g, d, _| export::glb(g, d, ppu, cutout)).map(|(n, b, _)| vec![(n, b)]).unwrap_or_default()) });
        let scale = self.sheet_scale;
        for a in &doc.anims {
            let (aid, nm) = (a.id, a.name.clone()); let find = move |d: &Doc| d.anims.iter().find(|x| x.id == aid).cloned();
            let s = snap.clone(); let f2 = find.clone();
            v.push(library::Provided { source: src.clone(), kind: library::AssetKind::Other, name: format!("{nm} sprite sheet + .tres"), detail: format!("{} frames at {} fps {tag}", a.frames(), a.fps),
                files: Arc::new(move || s.with(|g, d, c| { let an = f2(d); let sc = an.as_ref().map_or(scale, |a| export::fit_scale(d, a, scale, a.frames(), 8192.0)); export::sheet_files(g, c, d, an.as_ref(), sc, false).map(|(_, f, _)| f) }).unwrap_or_default()) });
            let s = snap.clone();
            v.push(library::Provided { source: src.clone(), kind: library::AssetKind::Other, name: format!("{nm} animated GIF"), detail: format!("transparent, {} fps {tag}", a.fps),
                files: Arc::new(move || s.with(|_, d, c| { let an = find(d); let sc = an.as_ref().map_or(scale, |a| export::fit_scale(d, a, scale, 1, 512.0)); export::anim_image(c, d, an.as_ref(), sc, Format::Gif).map(|(n, b, _)| vec![(n, b)]) }).unwrap_or_default()) });
        }
        v
    }
    fn test_scenario(&mut self, cx: &mut TabCtx) {
        if std::env::var("KILN_EXT").is_ok() { let px: Vec<u8> = (0..64 * 64).flat_map(|i| { let on = ((i % 64) / 16 + (i / 64) / 16) % 2 == 0; if on { [230, 80, 60, 255] } else { [250, 220, 90, 255] } }).collect(); cx.shared.add_texture("scenario_checker", 64, 64, px); self.ext_ui.shared = cx.shared.textures.clone(); }
        self.scenario();
    }
}
