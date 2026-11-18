//! ANIMATE workspace: clips of object / bone / shape-key keyframe tracks for the shared Build scene.
//!
//! * Clips live in `BuildScene::anims` (see `clip.rs`); they are saved with the Build scene and exported into the GLB by `glb::export_glb`.
//! * The tab shows a *posed clone* of the scene (`posed`, meshes shared by `Arc`) rendered through Build's renderer. Evaluating a frame only touches
//!   the animated objects of that clone (never the real scene), so Build always shows / edits the rest pose. Scrubbing and playing are
//!   O(animated tracks) on the CPU plus the renderer's usual instance-matrix refresh.
//! * Transforming an object with the gizmo / inspector keys the changed channels at the playhead (auto-key). `I` keys the selection and the
//!   keys the user asked for with `I` in Build's Pose mode (`take_key_requests`) are consumed here.
use super::*;
#[cfg(test)] use crate::tabs::build::emesh::EMesh;
use crate::tabs::build::{self, camera::Cam, gizmo, multisel, helpers::HelperGeo, model::*, picker::Picker, render, sel::{GizmoMode, Sel}};
use crate::tabs::world::preview;
use egui::{pos2, vec2, Color32, Key, Rect, Stroke};
use glam::{Mat4, Quat, Vec2, Vec3};
use std::{collections::HashSet, sync::RwLock, time::Instant};

pub mod clip; pub mod export;
use clip::*;

pub fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> {
    let mut view = render::ViewOpts::default(); view.shading = 0;
    Box::new(AnimateTab { gpu: gpu.clone(), rs: rs.clone(), handle: build::scene_handle(), cur: None, time: 0.0, playing: false, auto_key: true, sel: Sel::default(), selkeys: HashSet::new(), clipboard: vec![],
        cam: Cam::default(), view, picker: Picker::default(), transient: HelperGeo::default(), gizmo_mode: GizmoMode::Rotate, local: false, snap: false, gdrag: None, gizmo_hover: None,
        posed: None, base_key: (0, 0), pose_key: None, rev: 1, overridden: HashSet::new(), undo: vec![], undo_idx: 0, pending_commit: false,
        tl_zoom: 1.0, tl_scroll: 0.0, tl_drag: None, order: (0, vec![]), filter: String::new(), toast: None, rename: None, framed: false, marq: None, anchor: None, sfx_lane: Default::default(), sfx_was: false, export_msg: String::new() })
}

struct GDrag { d: gizmo::Drag, objs: Vec<(ObjId, Mat4, Mat4)> }
enum TlDrag { Scrub, Keys { last: f32 }, Box { start: egui::Pos2, add: bool } }

pub struct AnimateTab {
    gpu: Gpu, rs: egui_wgpu::RenderState, handle: Arc<RwLock<BuildScene>>,
    cur: Option<u32>, time: f32, playing: bool, auto_key: bool, sel: Sel, selkeys: HashSet<KeyId>, clipboard: Vec<ClipKey>,
    cam: Cam, view: render::ViewOpts, picker: Picker, transient: HelperGeo, gizmo_mode: GizmoMode, local: bool, snap: bool, gdrag: Option<GDrag>, gizmo_hover: Option<gizmo::Handle>,
    /// Posed clone of the scene that is rendered; `base_key` = (sgen, xgen) of the real scene it was cloned from.
    posed: Option<BuildScene>, base_key: (u64, u64), pose_key: Option<(Option<u32>, u64, u32)>, rev: u64, overridden: HashSet<ObjId>,
    undo: Vec<Vec<Anim>>, undo_idx: usize, pending_commit: bool,
    tl_zoom: f32, tl_scroll: f32, tl_drag: Option<TlDrag>, order: (u64, Vec<(usize, usize)>), filter: String, toast: Option<(String, Instant)>, rename: Option<String>, framed: bool, marq: Option<egui::Pos2>, anchor: Option<ObjId>,
    /// the Sounds lane under the tracks; whether playback was running last frame (sounds at the start time fire when it starts)
    sfx_lane: crate::sfx::ui::Lane, sfx_was: bool,
    /// What the last export said (shown in the Export menu).
    export_msg: String,
}

// ---------------------------------------------------------------- pose helpers (pure-ish, unit tested)
/// Shape-key blended copy of an object's mesh: `base + sum(w_i * (key_i - base))`. (The viewport / picker blend on their own from the
/// weights; this is for code that needs the blended geometry as a mesh.)
#[cfg(test)] pub fn blend_mesh(o: &Object) -> EMesh {
    let mut m = (*o.mesh).clone(); let n = m.verts.len();
    for mo in o.morphs.iter().filter(|mo| mo.weight != 0.0 && mo.verts.len() == n) { let w = mo.weight; for (i, v) in m.verts.iter_mut().enumerate() { let (b, k) = (o.mesh.verts[i], mo.verts[i]); for c in 0..3 { v[c] += w * (k[c] - b[c]); } } }
    m
}

/// Pose `posed` (a clone of `real`) with clip `a` at time `t`. Objects posed by a previous call but not by this one are reset to `real`.
pub fn eval_pose(real: &BuildScene, p: &mut BuildScene, a: Option<&Anim>, t: f32, overridden: &mut HashSet<ObjId>) {
    for id in overridden.drain() {
        if let (Some(ro), Some(po)) = (real.obj(id), p.obj_mut(id)) {
            po.pos = ro.pos; po.rot = ro.rot; po.scl = ro.scl;
            if !Arc::ptr_eq(&po.mesh, &ro.mesh) { po.mesh = ro.mesh.clone(); po.rev = next_gen(); }
            for (pm, rm) in po.morphs.iter_mut().zip(&ro.morphs) { pm.weight = rm.weight; }
        }
    }
    if let Some(a) = a {
        for (&id, tr) in &a.tracks {
            let (Some(ro), Some(po)) = (real.obj(id), p.obj_mut(id)) else { continue }; let s = tr.sample(t);
            if let Some(v) = s.pos { po.pos = v; } if let Some(v) = s.rot { po.rot = v; } if let Some(v) = s.scl { po.scl = v; }
            // shape keys: only the weights are set; the renderer blends them (vertex buffer rebuilt only when a weight changes) and the
            // picker blends the same way, so nothing is baked here (baking + weights would apply the keys twice)
            if ro.is_mesh() { for (n, w) in &s.morph { if let Some(m) = po.morphs.iter_mut().find(|m| &m.name == n) { m.weight = *w; } } }
            overridden.insert(id);
        }
    }
    p.touch_xf();
}

fn trs_of(o: &Object, c: &Chan) -> [f32; 3] { match c { Chan::Pos => o.pos, Chan::Rot => o.rot, Chan::Scl => o.scl, Chan::Morph(n) => [o.morphs.iter().find(|m| &m.name == n).map(|m| m.weight).unwrap_or(0.0), 0.0, 0.0] } }
fn differs(c: &Chan, a: [f32; 3], b: [f32; 3]) -> bool {
    if *c == Chan::Rot { quat_of(a).angle_between(quat_of(b)) > 2e-4 } else { a.iter().zip(&b).any(|(x, y)| (x - y).abs() > 1e-5) }
}

impl AnimateTab {
    fn toast(&mut self, s: impl Into<String>) { self.toast = Some((s.into(), Instant::now())); }
    fn anim<'a>(&self, s: &'a BuildScene) -> Option<&'a Anim> { let id = self.cur?; s.anims.iter().find(|a| a.id == id) }
    fn anim_mut<'a>(&self, s: &'a mut BuildScene) -> Option<&'a mut Anim> { let id = self.cur?; s.anims.iter_mut().find(|a| a.id == id) }
    /// Mark the clips edited: the pose is re-evaluated and Build gets a transform-counter bump (one "external edit" undo step there).
    fn touch(&mut self, s: &mut BuildScene) { self.rev += 1; s.touch_xf(); self.base_key = (s.sgen, s.xgen); }
    fn commit(&mut self, s: &mut BuildScene) {
        self.undo.truncate(self.undo_idx + 1); self.undo.push(s.anims.clone()); if self.undo.len() > 100 { self.undo.remove(0); } self.undo_idx = self.undo.len() - 1; self.pending_commit = false;
    }
    fn do_undo(&mut self, s: &mut BuildScene, redo: bool) {
        if redo { if self.undo_idx + 1 >= self.undo.len() { return; } self.undo_idx += 1; } else { if self.undo_idx == 0 { return; } self.undo_idx -= 1; }
        s.anims = self.undo[self.undo_idx].clone(); if self.cur.is_some_and(|c| !s.anims.iter().any(|a| a.id == c)) { self.cur = s.anims.first().map(|a| a.id); } self.selkeys.clear(); self.touch(s);
    }
    fn new_anim(&mut self, s: &mut BuildScene, name: &str) -> u32 {
        let id = s.anims.iter().map(|a| a.id + 1).max().unwrap_or(1); s.anims.push(Anim::new(id, name)); self.cur = Some(id); self.time = 0.0; self.selkeys.clear(); self.touch(s); self.commit(s); id
    }

    // ------------------------------------------------------------ posed clone
    fn sync_posed(&mut self, real: &BuildScene) {
        if self.posed.is_none() || (real.sgen, real.xgen) != self.base_key {
            let external = self.posed.is_some(); self.posed = Some(real.clone()); self.base_key = (real.sgen, real.xgen); self.overridden.clear(); self.pose_key = None; self.gdrag = None;
            if external { self.picker.invalidate(); }
            if self.undo.is_empty() || external { self.undo = vec![real.anims.clone()]; self.undo_idx = 0; }
            self.sel.validate(real);
        }
        if self.cur.is_none_or(|c| !real.anims.iter().any(|a| a.id == c)) { self.cur = real.anims.first().map(|a| a.id); }
    }
    /// Evaluate the current clip at the playhead into the posed clone (only animated objects are touched).
    fn apply_pose(&mut self, real: &BuildScene) {
        let key = (self.cur, self.rev, self.time.to_bits()); if self.pose_key == Some(key) { return; } self.pose_key = Some(key);
        let Some(p) = self.posed.as_mut() else { return }; let a = self.cur.and_then(|c| real.anims.iter().find(|a| a.id == c));
        eval_pose(real, p, a, self.time, &mut self.overridden);
    }

    // ------------------------------------------------------------ keying
    fn ensure_anim(&mut self, s: &mut BuildScene) { if self.anim(s).is_none() { let n = format!("clip{}", s.anims.len() + 1); self.new_anim(s, &n); } }
    /// Key `chan` of `id` at the playhead with `v`; on a fresh channel a rest key at 0 keeps the motion starting from the layout pose.
    fn key_chan(&mut self, s: &mut BuildScene, id: ObjId, chan: &Chan, v: [f32; 3]) {
        let t = self.time; let rest = s.obj(id).map(|o| trs_of(o, chan)).unwrap_or(v);
        let Some(a) = self.anim_mut(s) else { return }; let keys = a.tracks.entry(id).or_default().chan_mut(chan);
        if keys.is_empty() && t > 1e-4 { set_key(keys, 0.0, rest, None); } set_key(keys, t, v, None);
    }
    /// Key the current pose of the given objects (pos / rot / scl plus every shape key that already has a track).
    fn key_objects(&mut self, s: &mut BuildScene, ids: &[ObjId]) {
        self.ensure_anim(s); let mut n = 0;
        for &id in ids {
            let Some(po) = self.posed.as_ref().and_then(|p| p.obj(id)).cloned() else { continue };
            let morphs: Vec<String> = self.anim(s).and_then(|a| a.tracks.get(&id)).map(|t| t.morph.keys().cloned().collect()).unwrap_or_default();
            for c in [Chan::Pos, Chan::Rot, Chan::Scl].into_iter().chain(morphs.into_iter().map(Chan::Morph)) { let v = trs_of(&po, &c); self.key_chan(s, id, &c, v); }
            n += 1;
        }
        if n > 0 { self.touch(s); self.commit(s); self.toast(crate::pl(format!("keyed {n} object(s) at {:.2}s", self.time))); }
    }
    /// After the posed clone was edited (gizmo / inspector): key every channel that now differs from the evaluated value.
    fn commit_live(&mut self, s: &mut BuildScene, ids: &[ObjId]) {
        if !self.auto_key { return; } self.ensure_anim(s); let mut any = false;
        for &id in ids {
            let (Some(po), Some(ro)) = (self.posed.as_ref().and_then(|p| p.obj(id)).cloned(), s.obj(id).cloned()) else { continue };
            let samp = self.anim(s).map(|a| a.sample(id, self.time)).unwrap_or_default();
            let mut chans = vec![(Chan::Pos, samp.pos), (Chan::Rot, samp.rot), (Chan::Scl, samp.scl)];
            for m in &po.morphs { chans.push((Chan::Morph(m.name.clone()), samp.morph.iter().find(|(n, _)| *n == m.name).map(|(_, w)| [*w, 0.0, 0.0]))); }
            for (c, cur) in chans { let new = trs_of(&po, &c); let cur = cur.unwrap_or_else(|| trs_of(&ro, &c)); if differs(&c, new, cur) { self.key_chan(s, id, &c, new); any = true; } }
        }
        if any { self.touch(s); self.pending_commit = true; }
    }
    fn delete_selected_keys(&mut self, s: &mut BuildScene) {
        if self.selkeys.is_empty() { return; } let sel = std::mem::take(&mut self.selkeys);
        if let Some(a) = self.anim_mut(s) { a.delete_keys(&sel); } self.touch(s); self.commit(s);
    }
    fn do_copy(&mut self, s: &BuildScene) { if let Some(a) = self.anim(s) { self.clipboard = a.copy_keys(&self.selkeys); let n = self.clipboard.len(); self.toast(crate::pl(format!("copied {n} key(s)"))); } }
    fn do_paste(&mut self, s: &mut BuildScene) {
        if self.clipboard.is_empty() { return; } let (t, clip, onto) = (self.time, self.clipboard.clone(), self.sel.active());
        let ids = self.anim_mut(s).map(|a| a.paste_keys(&clip, t, onto)).unwrap_or_default(); self.selkeys = ids.into_iter().collect(); self.touch(s); self.commit(s); self.toast(crate::pl(format!("pasted {} key(s)", self.clipboard.len())));
    }

    // ------------------------------------------------------------ input
    fn handle_keys(&mut self, ctx: &egui::Context, s: &mut BuildScene) {
        if ctx.text_edit_focused() || self.gdrag.is_some() { return; }
        if let Some(id) = ctx.memory(|m| m.focused()) { ctx.memory_mut(|m| m.surrender_focus(id)); }
        let (m, pressed, copy, paste): (egui::Modifiers, Vec<Key>, bool, bool) = ctx.input(|i| (i.modifiers, i.events.iter().filter_map(|e| if let egui::Event::Key { key, pressed: true, repeat, .. } = e { if *repeat && !matches!(key, Key::ArrowLeft | Key::ArrowRight) { None } else { Some(*key) } } else { None }).collect(),
            i.events.iter().any(|e| matches!(e, egui::Event::Copy)), i.events.iter().any(|e| matches!(e, egui::Event::Paste(_)))));
        let ctrl = m.command || m.ctrl; let fps = self.anim(s).map(|a| a.fps).unwrap_or(30.0); let len = self.anim(s).map(|a| a.length).unwrap_or(0.0);
        if copy { self.do_copy(s); } if paste { self.do_paste(s); }
        for k in pressed {
            if ctrl { match k { Key::Z => self.do_undo(s, m.shift), Key::Y => self.do_undo(s, true), Key::A => { let ids = s.objects.iter().filter(|o| !o.locked).map(|o| o.id).collect(); self.sel.set_objs(ids, s); } Key::C if !copy => self.do_copy(s), Key::V if !paste => self.do_paste(s), _ => {} } continue; }
            match k {
                Key::Space => { self.playing = !self.playing; if self.playing && self.anim(s).is_some_and(|a| !a.looped) && self.time >= len - 1e-4 { self.time = 0.0; } }
                Key::ArrowRight => { self.time = if m.shift { len } else { (self.time + 1.0 / fps).min(len) }; self.playing = false; } Key::ArrowLeft => { self.time = if m.shift { 0.0 } else { (self.time - 1.0 / fps).max(0.0) }; self.playing = false; }
                Key::Period | Key::Comma => { if let Some(a) = self.anim(s) { let ts = a.key_times(); let t = self.time; let n = if k == Key::Period { ts.iter().copied().find(|x| *x > t + 1e-4) } else { ts.iter().rev().copied().find(|x| *x < t - 1e-4) }; if let Some(n) = n { self.time = n; } } }
                Key::I => { let ids = self.sel.objs.clone(); if ids.is_empty() { self.toast("select an object first"); } else { self.key_objects(s, &ids); } }
                Key::Delete | Key::Backspace => self.delete_selected_keys(s),
                Key::W if !ctx.input(|i| i.pointer.secondary_down()) => self.gizmo_mode = GizmoMode::Translate, Key::E if !ctx.input(|i| i.pointer.secondary_down()) => self.gizmo_mode = GizmoMode::Rotate, Key::R if !ctx.input(|i| i.pointer.secondary_down()) => self.gizmo_mode = GizmoMode::Scale,
                Key::Escape => { self.selkeys.clear(); }
                _ => {}
            }
        }
    }

    // ------------------------------------------------------------ viewport
    fn gizmo_frame(&self, p: &BuildScene) -> Option<(Vec3, [Vec3; 3])> {
        let id = self.sel.active()?; p.obj(id)?; let w = p.world_of(id);
        let basis = if self.local { let q = w.to_scale_rotation_translation().1; [q * Vec3::X, q * Vec3::Y, q * Vec3::Z] } else { [Vec3::X, Vec3::Y, Vec3::Z] };
        let org = if self.gizmo_mode == GizmoMode::Translate || self.sel.objs.len() < 2 { w.transform_point3(Vec3::ZERO) } else { self.sel.objs.iter().filter_map(|i| p.obj(*i).map(|_| p.world_of(*i).transform_point3(Vec3::ZERO))).sum::<Vec3>() / self.sel.objs.len() as f32 };
        Some((org, basis))
    }
    fn viewport(&mut self, ui: &mut egui::Ui, real: &mut BuildScene, cx: &mut TabCtx) {
        let ctx = ui.ctx().clone(); let (rect, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        let (w, h) = (rect.width().max(1.0), rect.height().max(1.0)); let size = Vec2::new(w, h);
        preview::navigate(ui, &resp, &mut self.cam, real, cx.dt);
        let ptr = ctx.input(|i| i.pointer.latest_pos()); let local = |p: egui::Pos2| Vec2::new(p.x - rect.min.x, p.y - rect.min.y);
        let (pressed, down, released) = ctx.input(|i| (i.pointer.button_pressed(egui::PointerButton::Primary), i.pointer.primary_down(), i.pointer.button_released(egui::PointerButton::Primary)));
        let mods = ctx.input(|i| i.modifiers); let ndc = |p: egui::Pos2| Vec2::new((p.x - rect.min.x) / w * 2.0 - 1.0, 1.0 - (p.y - rect.min.y) / h * 2.0);
        let frame = self.posed.as_ref().and_then(|p| self.gizmo_frame(p));
        self.gizmo_hover = None;
        if let (Some((org, basis)), Some(p), true, true) = (&frame, ptr, resp.hovered(), self.gdrag.is_none()) { let v = gizmo::GView { cam: &self.cam, size, origin: *org, basis: *basis }; self.gizmo_hover = gizmo::hit_test(self.gizmo_mode, &v, local(p)); }
        if pressed && resp.hovered() { if let Some(p) = ptr.filter(|p| rect.contains(*p)) {
            if let (Some(hd), Some((org, basis)), Some(po)) = (self.gizmo_hover, frame, self.posed.as_ref()) {
                let ray = self.cam.ray(ndc(p), w / h); let v = gizmo::GView { cam: &self.cam, size, origin: org, basis }; let d = gizmo::begin(self.gizmo_mode, hd, &v, ray, local(p));
                let selset: HashSet<ObjId> = self.sel.objs.iter().copied().collect();
                let has_anc = |o: &Object| { let mut q = o.parent.and_then(|q| po.obj(q)); let mut n = 0; while let Some(a) = q { if selset.contains(&a.id) { return true; } n += 1; if n > 64 { break; } q = a.parent.and_then(|q| po.obj(q)); } false };
                let objs = self.sel.objs.iter().filter(|id| po.obj(**id).is_some_and(|o| !has_anc(o))).map(|&id| { let o = po.obj(id).unwrap(); let pinv = o.parent.map(|q| po.world_of(q).inverse()).unwrap_or(Mat4::IDENTITY); (id, po.world_of(id), pinv) }).collect();
                self.gdrag = Some(GDrag { d, objs }); self.playing = false;
            } else if let Some(po) = self.posed.as_ref() {
                let ray = self.cam.ray(ndc(p), w / h); let (wm, vis) = (po.world_matrices(), po.effective_visible());
                let skip: Vec<ObjId> = if !mods.shift && !mods.ctrl && !mods.command && self.sel.objs.len() == 1 && po.obj(self.sel.objs[0]).is_some_and(|o| !o.is_mesh()) { self.sel.objs.clone() } else { vec![] };
                let hv = self.view.helpers; let hit = self.picker.pick_select(po, &wm, &vis, ray.0, ray.1, &|_| true, &skip, hv).or_else(|| if skip.is_empty() { None } else { self.picker.pick_select(po, &wm, &vis, ray.0, ray.1, &|_| true, &[], hv) }).map(|h| h.id);
                if let Some(h) = hit { let fresh = !self.sel.objs.contains(&h); let ids = multisel::click_ids(&self.sel.objs, hit, mods); self.sel.set_objs(ids, real);
                    if fresh && !mods.shift && !mods.ctrl && !mods.command && po.obj(h).is_some_and(|o| !o.is_mesh()) { self.toast("Click again to select what's behind it"); } } else { self.marq = Some(p); }
            }
        } }
        if let (Some(a), true) = (self.marq, released) { self.marq = None; let b = ptr.unwrap_or(a);
            if a.distance(b) < 4.0 { let ids = multisel::click_ids(&self.sel.objs, None, mods); self.sel.set_objs(ids, real); }
            else if let Some(po) = self.posed.as_ref() { let r = Rect::from_two_pos(pos2(a.x - rect.min.x, a.y - rect.min.y), pos2(b.x - rect.min.x, b.y - rect.min.y)); let hv = self.view.helpers; let ids = multisel::box_ids(po, &self.cam, size, r, &move |o| hv || o.is_mesh());
                let all = multisel::merge(&self.sel.objs, ids, mods.shift || mods.command || mods.ctrl); self.sel.set_objs(all, real); } }
        if let (Some(g), Some(p)) = (&self.gdrag, ptr) {
            let ray = self.cam.ray(ndc(p), w / h); let snap = if self.snap { real.grid.max(0.0001) } else { 0.0 };
            if let Some(delta) = gizmo::update(&g.d, ray, local(p), snap) {
                let (o, b) = (g.d.origin, g.d.basis);
                let m = match delta {
                    gizmo::Delta::Translate(t) => Mat4::from_translation(t),
                    gizmo::Delta::Rotate { axis, angle } => Mat4::from_translation(o) * Mat4::from_quat(Quat::from_axis_angle(axis.normalize(), angle)) * Mat4::from_translation(-o),
                    gizmo::Delta::Scale(s) => { let bm = Mat4::from_cols(b[0].extend(0.0), b[1].extend(0.0), b[2].extend(0.0), glam::Vec4::W); Mat4::from_translation(o) * bm * Mat4::from_scale(s) * bm.inverse() * Mat4::from_translation(-o) }
                };
                if let Some(po) = self.posed.as_mut() { for (id, w0, pinv) in &g.objs { if let Some(ob) = po.obj_mut(*id) { ob.set_local(*pinv * m * *w0); } } po.touch_xf(); }
            }
        }
        if released && self.gdrag.is_some() { let ids: Vec<ObjId> = self.gdrag.take().map(|g| g.objs.iter().map(|o| o.0).collect()).unwrap_or_default();
            if self.auto_key { self.commit_live(real, &ids); self.pose_key = None; } else { self.toast("auto-key is off: edit is preview only (it is lost when the time changes)"); } }
        // ---- draw
        let sel_for_render = if self.sel.objs.is_empty() { Sel::default() } else { self.sel.clone() };
        if let Some(po) = self.posed.as_ref() { preview::paint(ui, rect, &self.gpu, &self.rs, po, cx.shared, &self.cam, &self.view, &sel_for_render, &self.transient); }
        let painter = ui.painter_at(rect);
        if let (Some((org, basis)), Some(po)) = (self.posed.as_ref().and_then(|p| self.gizmo_frame(p)), self.posed.as_ref()) { let _ = po;
            let v = gizmo::GView { cam: &self.cam, size, origin: org, basis }; gizmo::draw(&painter, rect, self.gizmo_mode, &v, self.gizmo_hover, self.gdrag.as_ref().map(|g| g.d.handle)); }
        if let (Some(a), Some(b)) = (self.marq, ptr) { multisel::draw_marquee(&painter, a, b); }
        let a = self.anim(real); let hud = match a { Some(a) => format!("{}  |  {:.2}s / {:.2}s  frame {}  |  {}{}", a.name, self.time, a.length, (self.time * a.fps).round() as i32, if self.playing { "playing" } else { "paused" }, if self.auto_key { "  |  auto-key" } else { "" }), None => "no clip - press + in the timeline".into() };
        painter.text(rect.left_top() + vec2(10.0, 8.0), egui::Align2::LEFT_TOP, hud, egui::FontId::monospace(12.0), Color32::from_rgb(255, 200, 120));
        // controls hint along the bottom edge, only when it fits (it used to collide with the clip readout at the top)
        { let hint = "LMB select / gizmo   RMB orbit   MMB pan   wheel zoom   W/E/R mode   I key   Space play"; let g = painter.layout_no_wrap(hint.into(), egui::FontId::proportional(10.5), Color32::from_gray(150));
          if g.size().x + 20.0 < rect.width() { painter.galley(rect.left_bottom() + vec2(10.0, -8.0 - g.size().y), g, Color32::from_gray(150)); } }
        for w in render::take_warnings() { self.toast(w); }
        if let Some((t, at)) = &self.toast { if at.elapsed().as_secs_f32() < 3.0 { let r = Rect::from_center_size(rect.center_bottom() - vec2(0.0, 30.0), vec2(7.5 * t.len() as f32 + 24.0, 26.0)); painter.rect_filled(r, 5.0, Color32::from_black_alpha(200)); painter.text(r.center(), egui::Align2::CENTER_CENTER, t, egui::FontId::proportional(13.0), Color32::WHITE); } }
        let _ = down;
    }

    // ------------------------------------------------------------ side panel: outliner on top, pose properties below (Blender's animation layout)
    fn outliner(&mut self, ui: &mut egui::Ui, real: &mut BuildScene, h: f32) {
        let top = ui.cursor().top();
        ui.horizontal(|ui| { ui.label(egui::RichText::new("OUTLINER").size(10.0).extra_letter_spacing(1.4).color(crate::theme::BONE3)); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Find…").desired_width(110.0)); }); });
        if self.order.0 != real.sgen { self.order = (real.sgen, real.ordered()); }
        let filt = self.filter.to_lowercase(); let animated: HashSet<ObjId> = self.anim(real).map(|a| a.tracks.keys().copied().collect()).unwrap_or_default();
        if real.objects.is_empty() { ui.add_space(12.0); ui.label(egui::RichText::new("Nothing to animate yet. Objects you make in Model appear here.").color(crate::theme::BONE2)); if ui.button("Open Model").clicked() { crate::tabs::request_tab("model"); } return; }
        let rows: Vec<(usize, usize)> = if filt.is_empty() { self.order.1.clone() } else { self.order.1.iter().copied().filter(|(i, _)| real.objects[*i].name.to_lowercase().contains(&filt)).collect() };
        let rh = ui.text_style_height(&egui::TextStyle::Body) + 6.0; let mut click: Option<(ObjId, egui::Modifiers)> = None;
        egui::ScrollArea::vertical().id_salt("anim_outliner").max_height((h - (ui.cursor().top() - top)).max(60.0)).auto_shrink([false, false]).show_rows(ui, rh, rows.len(), |ui, range| {
            for &(i, d) in &rows[range] {
                let o = &real.objects[i]; let on = self.sel.objs.contains(&o.id); let kind = match o.kind { ObjKind::Mesh => "mesh", ObjKind::Light => "light", ObjKind::Spawn => "spawn", ObjKind::Empty => "empty", ObjKind::Bone => "bone", ObjKind::Camera => "camera" };
                ui.horizontal(|ui| { if filt.is_empty() { ui.add_space(d as f32 * 12.0); } crate::theme::kind_icon(ui, kind, if on { crate::theme::EMBER_HI } else { crate::theme::BONE3 });
                    let mut txt = egui::RichText::new(o.name.as_str()); if animated.contains(&o.id) { txt = txt.color(crate::theme::GOLD); }
                    let r = ui.selectable_label(on, txt); let r = if animated.contains(&o.id) { r.on_hover_text("Has keys in this clip") } else { r }; if r.clicked() { click = Some((o.id, ui.input(|i| i.modifiers))); } });
            }
        });
        if let Some((id, m)) = click { let order: Vec<ObjId> = rows.iter().map(|(i, _)| real.objects[*i].id).collect(); let ids = multisel::list_click(&self.sel.objs, &order, &mut self.anchor, id, m); self.sel.set_objs(ids, real); }
    }

    fn inspector(&mut self, ui: &mut egui::Ui, real: &mut BuildScene) {
        let Some(id) = self.sel.active() else { ui.add_space(16.0); ui.vertical_centered(|ui| { ui.label(egui::RichText::new("Nothing selected").strong().color(crate::theme::BONE2)); ui.label(egui::RichText::new("Click an object in the view or the outliner to pose and key it.").small().color(crate::theme::BONE3)); }); return };
        let Some(po) = self.posed.as_ref().and_then(|p| p.obj(id)).cloned() else { return };
        crate::theme::section(ui, "Pose");
        ui.label(egui::RichText::new(format!("{}  ({})", po.name, po.kind.label())).strong());
        let animated = self.anim(real).and_then(|a| a.tracks.get(&id)).cloned(); let mut edit: Option<Object> = None; let mut key: Option<Chan> = None; let mut changed = false;
        let mut o = po.clone();
        for (c, label) in [(Chan::Pos, "position"), (Chan::Rot, "rotation"), (Chan::Scl, "scale")] {
            let has = animated.as_ref().is_some_and(|t| t.chan(&c).is_some_and(|k| !k.is_empty()));
            ui.horizontal(|ui| { ui.label(egui::RichText::new(label).color(if has { crate::theme::GOLD } else { crate::theme::BONE2 }));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if key_dot(ui, has, &format!("Key {label} at the playhead")).clicked() { key = Some(c.clone()); } }); });
            ui.horizontal(|ui| {
                let (v, speed, deg) = match c { Chan::Pos => (&mut o.pos, 0.02, false), Chan::Rot => (&mut o.rot, 0.5, true), _ => (&mut o.scl, 0.01, false) };
                for k in 0..3 { if deg { let mut d = v[k].to_degrees(); if ui.add(crate::theme::drag_value(&mut d).speed(speed).max_decimals(1).suffix("\u{b0}")).changed() { v[k] = d.to_radians(); changed = true; } }
                    else if ui.add(crate::theme::drag_value(&mut v[k]).speed(speed).max_decimals(3)).changed() { changed = true; } }
            });
        }
        if changed { edit = Some(o.clone()); }
        let mut morph_edit: Option<(usize, f32)> = None;
        if !po.morphs.is_empty() { crate::theme::section(ui, "Shape keys");
            for (i, m) in po.morphs.iter().enumerate() { let has = animated.as_ref().is_some_and(|t| t.morph.contains_key(&m.name)); ui.horizontal(|ui| {
                ui.add_sized([66.0, 18.0], egui::Label::new(egui::RichText::new(&m.name).color(if has { crate::theme::GOLD } else { crate::theme::BONE2 })).truncate());
                let mut w = m.weight; if ui.add(crate::theme::slider(&mut w, 0.0..=1.0)).changed() { morph_edit = Some((i, w)); }
                if key_dot(ui, has, &format!("Key {} at the playhead", m.name)).clicked() { key = Some(Chan::Morph(m.name.clone())); } }); } }
        if let Some(e) = edit { if let Some(p) = self.posed.as_mut() { if let Some(ob) = p.obj_mut(id) { ob.pos = e.pos; ob.rot = e.rot; ob.scl = e.scl; } p.touch_xf(); self.commit_live(real, &[id]); if !self.auto_key { self.toast("auto-key is off: preview only"); } } }
        if let Some((i, w)) = morph_edit { if let Some(p) = self.posed.as_mut() { if let Some(ob) = p.obj_mut(id) { ob.morphs[i].weight = w; } p.touch_xf(); self.commit_live(real, &[id]); } }
        if let Some(c) = key { self.ensure_anim(real); let v = self.posed.as_ref().and_then(|p| p.obj(id)).map(|o| trs_of(o, &c)).unwrap_or([0.0; 3]); self.key_chan(real, id, &c, v); self.touch(real); self.commit(real); }
        crate::theme::section(ui, "Keys");
        ui.horizontal_wrapped(|ui| {
            if ui.button("Key selected").on_hover_text("I. Keys the current pose (position / rotation / scale + animated shape keys) of every selected object at the playhead").clicked() { let ids = self.sel.objs.clone(); self.key_objects(real, &ids); }
            if ui.button("Clear this object's keys").clicked() { if let Some(a) = self.anim_mut(real) { a.tracks.remove(&id); } self.selkeys.retain(|k| k.obj != id); self.touch(real); self.commit(real); } });
    }

    // ------------------------------------------------------------ top bar: clip, transform tools, view | Export
    fn top_bar(&mut self, ui: &mut egui::Ui, real: &mut BuildScene, cx: &mut TabCtx) {
        let me = std::cell::RefCell::new((&mut *self, &mut *real, &mut *cx));
        crate::theme::top_bar(ui, "animate", |ui| {
            let mut g = me.borrow_mut(); let (this, real, _) = &mut *g;
            let names: Vec<(u32, String)> = real.anims.iter().map(|a| (a.id, a.name.clone())).collect(); let curname = this.anim(real).map(|a| a.name.clone()).unwrap_or_else(|| "No clip".into());
            ui.label(egui::RichText::new("Clip").color(crate::theme::BONE3));
            if let Some(r) = &mut this.rename { let r2 = ui.add(egui::TextEdit::singleline(r).desired_width(140.0)); if r2.lost_focus() { let n = r.trim().to_string(); if !n.is_empty() { if let Some(a) = this.anim_mut(real) { a.name = n; } this.touch(real); this.commit(real); } this.rename = None; } else { r2.request_focus(); } }
            else { egui::ComboBox::from_id_salt("clipsel").selected_text(curname).width(140.0).show_ui(ui, |ui| { for (id, n) in &names { if ui.selectable_label(this.cur == Some(*id), n).clicked() { this.cur = Some(*id); this.time = 0.0; this.selkeys.clear(); this.rev += 1; } } }).response.on_hover_text("The clip you are editing. Every clip exports with the model"); }
            if crate::theme::tool_button(ui, "plus", false, "New clip", "", "An empty clip: pose objects to key them").clicked() { let n = format!("clip{}", real.anims.len() + 1); this.new_anim(real, &n); }
            let has = this.cur.is_some();
            crate::theme::more_menu(ui, "Clip", |ui| {
                if ui.add_enabled(has, egui::Button::new("Rename")).clicked() { this.rename = this.anim(real).map(|a| a.name.clone()); ui.close(); }
                if ui.add_enabled(has, egui::Button::new("Duplicate")).clicked() { if let Some(a) = this.anim(real).cloned() { let id = real.anims.iter().map(|a| a.id + 1).max().unwrap_or(1); let mut b = a; b.id = id; b.name = format!("{}_copy", b.name); real.anims.push(b); this.cur = Some(id); this.touch(real); this.commit(real); } ui.close(); }
                if ui.add_enabled(has, egui::Button::new("Delete")).clicked() { if let Some(c) = this.cur { real.anims.retain(|a| a.id != c); this.cur = real.anims.first().map(|a| a.id); this.selkeys.clear(); this.touch(real); this.commit(real); } ui.close(); }
            });
            ui.add_space(10.0); ui.spacing_mut().item_spacing.x = 2.0;
            for (m, icon, l, k) in [(GizmoMode::Translate, "move", "Move", "W"), (GizmoMode::Rotate, "rotate", "Rotate", "E"), (GizmoMode::Scale, "scale", "Scale", "R")] { if crate::theme::tool_button(ui, icon, this.gizmo_mode == m, l, k, "Gizmo for the selection. With auto-key on, every change is keyed").clicked() { this.gizmo_mode = m; } }
            ui.spacing_mut().item_spacing.x = 6.0; ui.add_space(6.0);
            ui.menu_button(this.view.menu_label(), |ui| { ui.set_min_width(300.0); render::view_ui(ui, "animate", &mut this.view, render::ViewUi { game: true, xray: false, shading: false }); ui.separator(); ui.checkbox(&mut this.local, "Local gizmo axes"); ui.checkbox(&mut this.snap, "Snap"); }); if this.view.filter_animates() { ui.ctx().request_repaint(); }
        }, |ui| {
            let mut g = me.borrow_mut(); let (this, real, cx) = &mut *g;
            let r = crate::theme::primary_button(ui, "export", "Export", "Export the model with its clips: glTF for any 3D app, or a ready-to-drag engine bundle");
            egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| { ui.set_min_width(280.0); this.export_menu(ui, real, cx); });
        });
        if let Some(d) = crate::tabs::fd::take("anim_bundle") { let msg = match write_bundle(real, cx.shared, &d) { Ok(n) => { real.godot_dir = Some(d.clone()); format!("Wrote {n} files to {}", d.display()) } Err(e) => format!("Export failed: {e}") }; self.export_msg = msg.clone(); self.toast(msg); }
    }
    fn export_menu(&mut self, ui: &mut egui::Ui, real: &mut BuildScene, cx: &mut TabCtx) {
        let engine = crate::unity::name();
        crate::theme::section(ui, "Clips in this export");
        if real.anims.is_empty() { ui.label(egui::RichText::new("No clips yet: the model exports without animation.").small().color(crate::theme::BONE3)); }
        for a in &real.anims { ui.label(egui::RichText::new(format!("{}   {:.2} s{}", a.name, a.length, if a.looped { "   loops" } else { "" })).color(crate::theme::BONE2)); }
        crate::theme::section(ui, "Export as");
        if ui.add(egui::Button::new(egui::RichText::new("glTF (.glb)…").strong()).min_size(vec2(ui.available_width(), 26.0))).on_hover_text("A standard .glb for any 3D app (Blender, Unity, Unreal, three.js): the model with its bones, shape keys and every clip").clicked() {
            match build::glb::export_glb_plain(real, cx.shared) { Ok(b) => { let note = build::glb::export_note(real); if !note.is_empty() { notify(Level::Warn, note.trim_start_matches(" - ").to_string()); } let n = format!("{}.glb", build::glb::slug(&real.name)); crate::tabs::fd::save_bytes(move || rfd::FileDialog::new().add_filter("glTF binary", &["glb"]).set_file_name(&n), b); } Err(e) => self.toast(format!("Export failed: {e}")) } ui.close(); }
        ui.label(egui::RichText::new("For any 3D app: Blender, Unreal, three.js").small().color(crate::theme::BONE3)); ui.add_space(4.0);
        if ui.add(egui::Button::new(egui::RichText::new(format!("{engine} bundle…")).strong()).min_size(vec2(ui.available_width(), 26.0))).on_hover_text("Pick a folder inside your project: the model, its clips (looping clips get -loop), textures and a ready-to-drag scene").clicked() {
            crate::tabs::fd::pick_folder("anim_bundle", move || rfd::FileDialog::new().set_title(format!("Export the {engine} bundle into this folder (inside your {engine} project)"))); ui.close(); }
        ui.label(egui::RichText::new(format!("Ready to drag into {engine}, with an AnimationPlayer")).small().color(crate::theme::BONE3));
        if !self.export_msg.is_empty() { ui.add_space(4.0); ui.label(egui::RichText::new(&self.export_msg).small().color(crate::theme::BONE2)); }
    }

    // ------------------------------------------------------------ transport row (Blender's timeline header): keying left, playback centred, clip settings right
    fn jump_key(&mut self, s: &BuildScene, fwd: bool) { if let Some(a) = self.anim(s) { let ts = a.key_times(); let t = self.time; let n = if fwd { ts.iter().copied().find(|x| *x > t + 1e-4) } else { ts.iter().rev().copied().find(|x| *x < t - 1e-4) }; if let Some(n) = n { self.time = n; self.playing = false; } } }
    fn transport(&mut self, ui: &mut egui::Ui, real: &mut BuildScene) {
        let row = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 30.0)); ui.advance_cursor_after_rect(row);
        let (len, fps) = self.anim(real).map(|a| (a.length, a.fps)).unwrap_or((0.0, 30.0)); let has = self.cur.is_some() && self.anim(real).is_some();
        // left: keying
        let mut left = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
        if crate::theme::icon_text_button(&mut left, "key", "Auto-key", self.auto_key, "Auto-key: moving, rotating or scaling keys the change at the playhead. Off = preview only").clicked() { self.auto_key = !self.auto_key; }
        if left.add(egui::Button::new("Insert key")).on_hover_text("I. Keys the current pose of every selected object at the playhead").clicked() { let ids = self.sel.objs.clone(); if ids.is_empty() { self.toast("select an object first"); } else { self.key_objects(real, &ids); } }
        let nk = self.selkeys.len();
        left.menu_button("Keys", |ui| { ui.set_min_width(220.0);
            ui.label(egui::RichText::new(if nk == 0 { "Click keys on the tracks to select them".to_string() } else { crate::pl(format!("{nk} key(s) selected")) }).small().color(crate::theme::BONE3));
            if ui.add_enabled(nk > 0, egui::Button::new("Copy").shortcut_text("Ctrl+C")).clicked() { self.do_copy(real); ui.close(); }
            if ui.add_enabled(!self.clipboard.is_empty(), egui::Button::new("Paste at playhead").shortcut_text("Ctrl+V")).clicked() { self.do_paste(real); ui.close(); }
            if ui.add_enabled(nk > 0, egui::Button::new("Delete").shortcut_text("Del")).clicked() { self.delete_selected_keys(real); ui.close(); }
            ui.separator(); ui.label(egui::RichText::new("Easing into the selected keys").small().color(crate::theme::BONE3));
            for e in Ease::ALL { if ui.add_enabled(nk > 0, egui::Button::new(e.label())).clicked() { let sel = self.selkeys.clone(); if let Some(a) = self.anim_mut(real) { a.set_ease(&sel, e); } self.touch(real); self.commit(real); ui.close(); } }
        });
        let left_end = left.min_rect().right();
        // right: clip settings
        let mut right = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::right_to_left(egui::Align::Center)));
        let mut ch = false;
        if let Some(a) = self.anim_mut(real) {
            ch |= right.checkbox(&mut a.looped, "Loop").on_hover_text("The clip loops in the engine").changed();
            ch |= right.add(crate::theme::drag_value(&mut a.fps).speed(0.5).range(1.0..=240.0).max_decimals(0)).changed(); a.fps = a.fps.round().max(1.0); right.label(egui::RichText::new("FPS").color(crate::theme::BONE3));
            ch |= right.add(crate::theme::drag_value(&mut a.length).speed(0.05).range(0.1..=600.0).max_decimals(2).suffix(" s")).changed(); right.label(egui::RichText::new("Length").color(crate::theme::BONE3));
        }
        if ch { self.touch(real); self.pending_commit = true; }
        let right_start = right.min_rect().left();
        // centre: transport + time
        let w = 7.0 * 30.0 + 6.0 * 2.0 + 150.0; let x = (row.center().x - w / 2.0).max(left_end + 16.0).min(right_start - 16.0 - w).max(left_end + 8.0);
        let mut mid = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(egui::pos2(x, row.min.y), vec2(w, row.height()))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        mid.spacing_mut().item_spacing.x = 2.0; mid.add_enabled_ui(has, |ui| {
            if transport_btn(ui, 0, false, "Jump to start  Shift+Left").clicked() { self.time = 0.0; self.playing = false; }
            if transport_btn(ui, 1, false, "Previous key  ,").clicked() { self.jump_key(real, false); }
            if transport_btn(ui, 2, false, "Back one frame  Left").clicked() { self.time = (self.time - 1.0 / fps).max(0.0); self.playing = false; }
            if transport_btn(ui, if self.playing { 7 } else { 3 }, self.playing, "Play / pause  Space").clicked() { self.playing = !self.playing; if self.playing && self.time >= len - 1e-4 { self.time = 0.0; } }
            if transport_btn(ui, 4, false, "Forward one frame  Right").clicked() { self.time = (self.time + 1.0 / fps).min(len); self.playing = false; }
            if transport_btn(ui, 5, false, "Next key  .").clicked() { self.jump_key(real, true); }
            if transport_btn(ui, 6, false, "Jump to end  Shift+Right").clicked() { self.time = len; self.playing = false; }
            ui.add_space(8.0);
            let mut f = (self.time * fps).round() as i32; let last = (len * fps).round() as i32;
            if ui.add(crate::theme::drag_value(&mut f).range(0..=last.max(0)).prefix("frame ")).on_hover_text("The playhead's frame. Drag or type").changed() { self.time = (f as f32 / fps).clamp(0.0, len); self.playing = false; }
            ui.label(egui::RichText::new(format!("{:.2} s", self.time)).monospace().color(crate::theme::BONE3));
        });
    }
    fn timeline(&mut self, ui: &mut egui::Ui, real: &mut BuildScene) {
        const LW: f32 = 190.0; const RH: f32 = 20.0; const TOP: f32 = 24.0;
        let avail = ui.available_size(); let (rect, resp) = ui.allocate_exact_size(avail, egui::Sense::click_and_drag()); let painter = ui.painter_at(rect); let ctx = ui.ctx().clone();
        painter.rect_filled(rect, 0.0, Color32::from_rgb(20, 16, 15));
        let Some(a) = self.anim(real).cloned() else { if crate::theme::empty_state(ui, rect, "No clip yet", "A clip is one animation: walk, jump, open. Make one, then pose objects to key them.", &["New clip"]) == Some(0) { let n = format!("clip{}", real.anims.len() + 1); self.new_anim(real, &n); } return };
        // rows: animated objects + selected objects (scene order)
        let mut ids: Vec<ObjId> = a.tracks.keys().copied().chain(self.sel.objs.iter().copied()).filter(|i| real.obj(*i).is_some()).collect(); ids.sort_by_key(|i| real.idx(*i)); ids.dedup();
        let mut rows: Vec<(ObjId, Option<Chan>)> = vec![]; for id in ids { rows.push((id, None)); if let Some(t) = a.tracks.get(&id) { for c in t.chans() { rows.push((id, Some(c))); } } }
        let pps = ((rect.width() - LW - 40.0) / a.length.max(0.1) * self.tl_zoom).max(10.0); let x0 = rect.left() + LW + 12.0;
        // zoom / scroll
        if resp.hovered() { let (sc, ctrl, sx) = ctx.input(|i| (i.smooth_scroll_delta.y, i.modifiers.command, i.smooth_scroll_delta.x));
            if ctrl && sc != 0.0 { self.tl_zoom = (self.tl_zoom * (sc * 0.004).exp()).clamp(1.0, 40.0); } else if sx != 0.0 || sc != 0.0 { self.tl_scroll -= (sx + if self.tl_zoom > 1.0 { sc } else { 0.0 }) / pps; } }
        self.tl_scroll = self.tl_scroll.clamp(0.0, (a.length - (rect.width() - LW - 40.0) / pps).max(0.0));
        let sc0 = self.tl_scroll; let t2x = |t: f32| x0 + (t - sc0) * pps; let x2t = |x: f32| (x - x0) / pps + sc0;
        let row_y = |i: usize| rect.top() + TOP + i as f32 * RH;
        // background: ruler, clip end
        painter.rect_filled(Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + TOP)), 0.0, Color32::from_rgb(29, 23, 21));
        painter.rect_filled(Rect::from_min_max(pos2(t2x(a.length).min(rect.right()), rect.top() + TOP), rect.max), 0.0, Color32::from_rgba_unmultiplied(255, 106, 26, 18));
        let step = [0.05f32, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0].into_iter().find(|s| s * pps >= 56.0).unwrap_or(60.0);
        let mut t = (self.tl_scroll / step).floor() * step; while t <= a.length + step { let x = t2x(t); if x > rect.left() + LW && x < rect.right() { painter.line_segment([pos2(x, rect.top() + TOP - 6.0), pos2(x, rect.bottom())], Stroke::new(1.0, Color32::from_rgb(41, 33, 31))); if x + 36.0 < rect.right() { painter.text(pos2(x + 3.0, rect.top() + 4.0), egui::Align2::LEFT_TOP, format!("{t:.2}s"), egui::FontId::monospace(10.0), Color32::from_gray(170)); } } t += step; }
        // rows + keys
        let sel_objs: HashSet<ObjId> = self.sel.objs.iter().copied().collect(); let mut key_px: Vec<(egui::Pos2, usize, KeyId)> = vec![];
        let lane_h = crate::sfx::ui::LANE_H; let vis_rows = ((rect.height() - TOP - lane_h) / RH).ceil() as usize + 1;
        for (ri, (id, ch)) in rows.iter().enumerate().take(vis_rows) {
            let y = row_y(ri); let Some(o) = real.obj(*id) else { continue }; let rr = Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), RH));
            if ch.is_none() { painter.rect_filled(rr, 0.0, Color32::from_rgb(39, 31, 29)); }
            painter.line_segment([pos2(rect.left(), y + RH), pos2(rect.right(), y + RH)], Stroke::new(1.0, Color32::from_rgb(44, 35, 33)));
            let lab = painter.with_clip_rect(Rect::from_min_size(pos2(rect.left(), y), vec2(LW, RH)));
            match ch { None => { lab.text(pos2(rect.left() + 8.0, y + RH / 2.0), egui::Align2::LEFT_CENTER, &o.name, egui::FontId::monospace(11.0), if sel_objs.contains(id) { Color32::from_rgb(255, 106, 26) } else { Color32::from_rgb(232, 222, 196) }); }
                Some(c) => { lab.text(pos2(rect.left() + 22.0, y + RH / 2.0), egui::Align2::LEFT_CENTER, c.label(), egui::FontId::monospace(10.5), Color32::from_gray(140)); } }
            let keys: Vec<(Chan, clip::Key)> = match (a.tracks.get(id), ch) { (Some(t), None) => t.chans().into_iter().flat_map(|c| t.chan(&c).cloned().unwrap_or_default().into_iter().map(move |k| (c.clone(), k))).collect(), (Some(t), Some(c)) => t.chan(c).cloned().unwrap_or_default().into_iter().map(|k| (c.clone(), k)).collect(), _ => vec![] };
            for (c, k) in keys { let x = t2x(k.t); if x < rect.left() + LW - 4.0 || x > rect.right() + 6.0 { continue; } let kid = KeyId { obj: *id, chan: c, ms: ms(k.t) }; let on = self.selkeys.contains(&kid); let p = pos2(x, y + RH / 2.0);
                let col = if on { Color32::from_rgb(185, 227, 75) } else if ch.is_none() { Color32::from_rgb(168, 68, 15) } else if k.e == Ease::Step { Color32::from_rgb(110, 170, 240) } else { Color32::from_rgb(255, 106, 26) };
                painter.add(egui::Shape::convex_polygon(vec![p + vec2(0.0, -5.5), p + vec2(5.5, 0.0), p + vec2(0.0, 5.5), p + vec2(-5.5, 0.0)], col, Stroke::new(1.0, Color32::from_black_alpha(160)))); key_px.push((p, ri, kid)); }
        }
        painter.rect_filled(Rect::from_min_size(rect.min, vec2(LW, TOP)), 0.0, Color32::from_rgb(29, 23, 21)); painter.text(rect.min + vec2(8.0, 6.0), egui::Align2::LEFT_TOP, "TRACKS", egui::FontId::monospace(10.0), Color32::from_gray(120));
        // playhead
        let px = t2x(self.time); if px >= rect.left() + LW - 1.0 && px <= rect.right() { painter.line_segment([pos2(px, rect.top()), pos2(px, rect.bottom())], Stroke::new(1.5, Color32::from_rgb(185, 227, 75))); painter.rect_filled(Rect::from_center_size(pos2(px, rect.top() + 8.0), vec2(40.0, 14.0)), 2.0, Color32::from_rgb(185, 227, 75)); painter.text(pos2(px, rect.top() + 8.0), egui::Align2::CENTER_CENTER, format!("{:.2}", self.time), egui::FontId::monospace(10.0), Color32::BLACK); }
        // Sounds lane along the bottom (same time axis)
        { let lane = Rect::from_min_max(pos2(rect.left(), rect.bottom() - lane_h), rect.max); let mut evs = a.sfx.clone(); let len = a.length;
          let o = crate::sfx::ui::lane(ui, lane, &t2x, &|x| x2t(x).clamp(0.0, len), a.length, a.fps, &mut evs, &mut self.sfx_lane);
          if o.changed { if let Some(m) = self.anim_mut(real) { m.sfx = evs; } } if o.commit { self.commit(real); } }
        // ---- interaction
        let ptr = ctx.input(|i| i.pointer.latest_pos()); let mods = ctx.input(|i| i.modifiers);
        let hit_key = |p: egui::Pos2| key_px.iter().filter(|(kp, _, _)| (kp.x - p.x).abs() < 7.0 && (kp.y - p.y).abs() < RH / 2.0).min_by(|a, b| (a.0.x - p.x).abs().partial_cmp(&(b.0.x - p.x).abs()).unwrap()).map(|(_, ri, k)| (*ri, k.clone()));
        let select_key = |this: &mut Self, ri: usize, k: &KeyId, extend: bool| {
            if !extend && !this.selkeys.contains(k) { this.selkeys.clear(); } this.selkeys.insert(k.clone());
            if rows[ri].1.is_none() { if let Some(t) = a.tracks.get(&k.obj) { for c in t.chans() { if t.chan(&c).is_some_and(|ks| ks.iter().any(|kk| ms(kk.t) == k.ms)) { this.selkeys.insert(KeyId { obj: k.obj, chan: c, ms: k.ms }); } } } }
        };
        let pressed = resp.hovered() && ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary));
        if pressed { if let Some(p) = ptr { self.playing = false;
            if p.y < rect.top() + TOP || (p.x < rect.left() + LW) {
                if p.x < rect.left() + LW && p.y >= rect.top() + TOP { if let Some((id, _)) = rows.get(((p.y - rect.top() - TOP) / RH) as usize) { let id = *id; let mut v = self.sel.objs.clone(); if mods.shift || mods.command { if let Some(k) = v.iter().position(|x| *x == id) { v.remove(k); } else { v.push(id); } } else { v = vec![id]; } self.sel.set_objs(v, real); } }
                else { self.tl_drag = Some(TlDrag::Scrub); self.time = a.snap(x2t(p.x)); }
            } else if let Some((ri, k)) = hit_key(p) { select_key(self, ri, &k, mods.shift || mods.command); self.tl_drag = Some(TlDrag::Keys { last: x2t(p.x) }); }
            else if mods.shift { self.tl_drag = Some(TlDrag::Box { start: p, add: true }); }
            else { self.selkeys.clear(); self.tl_drag = Some(TlDrag::Scrub); self.time = a.snap(x2t(p.x)); } } }
        if let (Some(d), Some(p)) = (&mut self.tl_drag, ptr) { if ctx.input(|i| i.pointer.primary_down()) { match d {
            TlDrag::Scrub => { self.time = a.snap(x2t(p.x)); }
            TlDrag::Keys { last } => { let dt = ((x2t(p.x) - *last) * a.fps).round() / a.fps; if dt.abs() > 1e-5 { *last += dt; let sel = self.selkeys.clone(); if let Some(an) = self.anim_mut(real) { let ns = an.move_keys(&sel, dt); self.selkeys = ns; } self.touch(real); self.pending_commit = true; } }
            TlDrag::Box { start, .. } => { let r = Rect::from_two_pos(*start, p); painter.rect(r, 0.0, Color32::from_rgba_unmultiplied(255, 106, 26, 30), Stroke::new(1.0, Color32::from_rgb(255, 106, 26)), egui::StrokeKind::Inside); }
        } } }
        if ctx.input(|i| i.pointer.button_released(egui::PointerButton::Primary)) { if let Some(TlDrag::Box { start, .. }) = &self.tl_drag { if let Some(p) = ptr { let r = Rect::from_two_pos(*start, p); for (kp, _, k) in &key_px { if r.contains(*kp) { self.selkeys.insert(k.clone()); } } } } self.tl_drag = None; }
        if resp.secondary_clicked() { if let Some(p) = ptr { if let Some((ri, k)) = hit_key(p) { if !self.selkeys.contains(&k) { select_key(self, ri, &k, false); } } } }
        let mut act: Option<u8> = None; let mut ease: Option<Ease> = None;
        resp.context_menu(|ui| { if self.selkeys.is_empty() { ui.label("right-click a key"); } else {
            ui.label(crate::pl(format!("{} key(s)", self.selkeys.len()))); for e in Ease::ALL { if ui.button(format!("ease: {}", e.label())).clicked() { ease = Some(e); ui.close(); } }
            ui.separator(); if ui.button("Copy").clicked() { act = Some(0); ui.close(); } if ui.button("Delete").clicked() { act = Some(1); ui.close(); } }
            if !self.clipboard.is_empty() && ui.button("Paste at playhead").clicked() { act = Some(2); ui.close(); } });
        if let Some(e) = ease { let sel = self.selkeys.clone(); if let Some(an) = self.anim_mut(real) { an.set_ease(&sel, e); } self.touch(real); self.commit(real); }
        match act { Some(0) => self.do_copy(real), Some(1) => self.delete_selected_keys(real), Some(2) => self.do_paste(real), _ => {} }
    }
}

/// Engine bundle of the Model scene with its clips (same files as Model's Export > bundle).
fn write_bundle(scene: &BuildScene, shared: &Shared, dir: &std::path::Path) -> Result<usize, String> {
    let files = build::glb::engine_bundle(scene, shared, dir).map_err(|e| e.to_string())?;
    if crate::unity::is_unity() { let msg = crate::unity::write_export(dir, &files).map_err(|e| e.to_string())?; if crate::unity::project_root(dir).is_none() { notify(Level::Warn, msg); } return Ok(files.len()); }
    let n = build::glb::write_files(dir, &files).map_err(|e| e.to_string())?; let note = build::glb::export_note(scene); if !note.is_empty() { notify(Level::Warn, note.trim_start_matches(" - ").to_string()); } Ok(n)
}
/// Transport button of the timeline header: 0 start, 1 previous key, 2 back a frame, 3 play, 4 forward a frame, 5 next key, 6 end, 7 pause.
fn transport_btn(ui: &mut egui::Ui, kind: u8, on: bool, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 28.0), egui::Sense::click()); let p = ui.painter(); let en = ui.is_enabled(); let hot = resp.hovered() && en;
    if on { p.rect_filled(rect, 6.0, crate::theme::a_ember(30)); p.rect_stroke(rect, 6.0, Stroke::new(1.0, crate::theme::a_ember(110)), egui::StrokeKind::Inside); }
    else if resp.is_pointer_button_down_on() && en { p.rect_filled(rect, 6.0, Color32::from_rgb(91, 72, 67)); } else if hot { p.rect_filled(rect, 6.0, crate::theme::INK3); }
    let col = if !en { crate::theme::BONE3 } else if on || kind == 3 { crate::theme::EMBER_HI } else if hot { Color32::WHITE } else { crate::theme::BONE2 };
    let c = rect.center(); let tri = |x: f32, s: f32, right: bool| { let d = if right { 1.0 } else { -1.0 }; egui::Shape::convex_polygon(vec![pos2(c.x + x - d * s * 0.5, c.y - s * 0.6), pos2(c.x + x + d * s * 0.5, c.y), pos2(c.x + x - d * s * 0.5, c.y + s * 0.6)], col, Stroke::NONE) };
    let bar = |x: f32| p.rect_filled(Rect::from_center_size(pos2(c.x + x, c.y), vec2(2.0, 10.0)), 0.0, col);
    let dia = |x: f32| p.add(egui::Shape::convex_polygon(vec![pos2(c.x + x, c.y - 4.5), pos2(c.x + x + 4.5, c.y), pos2(c.x + x, c.y + 4.5), pos2(c.x + x - 4.5, c.y)], col, Stroke::NONE));
    match kind {
        0 => { bar(-5.0); p.add(tri(1.5, 10.0, false)); }
        1 => { p.add(tri(-4.0, 8.0, false)); dia(4.0); }
        2 => { p.add(tri(-1.0, 8.0, false)); bar(4.5); }
        3 => { p.add(tri(1.0, 12.0, true)); }
        4 => { bar(-4.5); p.add(tri(1.0, 8.0, true)); }
        5 => { dia(-4.0); p.add(tri(4.0, 8.0, true)); }
        6 => { p.add(tri(-1.5, 10.0, true)); bar(5.0); }
        _ => { p.rect_filled(Rect::from_center_size(pos2(c.x - 3.0, c.y), vec2(3.0, 11.0)), 0.5, col); p.rect_filled(Rect::from_center_size(pos2(c.x + 3.0, c.y), vec2(3.0, 11.0)), 0.5, col); }
    }
    resp.on_hover_text(tip)
}
/// Small keyframe diamond button: filled gold when the channel already has keys.
fn key_dot(ui: &mut egui::Ui, has: bool, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(20.0, 18.0), egui::Sense::click()); let p = ui.painter(); let c = rect.center(); let hot = resp.hovered();
    let pts = vec![pos2(c.x, c.y - 5.5), pos2(c.x + 5.5, c.y), pos2(c.x, c.y + 5.5), pos2(c.x - 5.5, c.y)];
    let col = if hot { Color32::WHITE } else if has { crate::theme::GOLD } else { crate::theme::BONE3 };
    if has { p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE)); } else { p.add(egui::Shape::closed_line(pts, Stroke::new(1.3, col))); }
    resp.on_hover_text(tip)
}

impl Tab for AnimateTab {
    fn id(&self) -> &'static str { "animate" }
    fn help(&self) -> &'static str { "+ (timeline) - new clip      Space - play / stop      Left / Right - step a frame\nW / E / R - move / rotate / scale gizmo      I - key the selection (auto-key keys every change)\nClick keys to select, Shift-click to add, drag to move them; Ctrl+C / Ctrl+V copy and paste keys; Del deletes them\nCtrl+wheel on the timeline zooms, wheel scrolls\nSounds lane (bottom of the timeline): right-click to add a sound, drag to move; drop an audio file to place it at the playhead\nClips export with the GLB / Godot bundle (looping clips get -loop)" }
    /// An audio file dropped while ANIMATE is open: into the sound bank and onto the current clip at the playhead.
    fn open_path_active(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        if !crate::sfx::ui::is_audio(p) { return false; }
        let (ids, msg) = crate::sfx::ui::import(&[p.to_path_buf()]); let h = self.handle.clone(); let mut g = h.write().unwrap_or_else(|e| e.into_inner()); let t = self.time;
        let placed = match self.anim_mut(&mut g) { Some(a) => { for id in &ids { let e = crate::sfx::SfxEvent { id: crate::sfx::next_id(&a.sfx), t, sound: *id, vol: 1.0, pitch: 0.0, rand: 0.0 }; a.sfx.push(e); } !ids.is_empty() } None => false };
        if placed { self.commit(&mut g); }
        self.toast = Some((if placed { format!("{msg} - placed at {t:.2} s on the Sounds lane") } else { format!("{msg} to the sound bank (create a clip to place it)") }, std::time::Instant::now())); true
    }
    fn title(&self) -> &'static str { "ANIMATE" }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        let handle = self.handle.clone(); let mut g = handle.write().unwrap_or_else(|e| e.into_inner()); let real: &mut BuildScene = &mut g; let ctx = ui.ctx().clone();
        self.sync_posed(real);
        if !self.framed && !real.objects.is_empty() { self.framed = true; preview::frame_all(&mut self.cam, real); }
        // keys requested with `I` in Build's Pose mode
        let reqs = build::take_key_requests(); if !reqs.is_empty() { let ids: Vec<ObjId> = reqs.into_iter().filter(|i| real.obj(*i).is_some()).collect(); self.apply_pose(real); self.key_objects(real, &ids); self.sync_posed(real); }
        self.handle_keys(&ctx, real);
        // playback
        if self.playing { if let Some(a) = self.anim(real) { if !self.sfx_was { crate::sfx::trigger(&a.sfx, self.time - 1e-4, self.time, a.length); }
            let (t, keep) = a.advance(self.time, cx.dt); crate::sfx::trigger(&a.sfx, self.time, t, a.length); self.time = t; self.playing = keep && a.length > 0.0; } else { self.playing = false; } ctx.request_repaint(); }
        self.sfx_was = self.playing;
        self.apply_pose(real);
        // Blender's animation layout: top bar, timeline across the bottom (transport centred), outliner + pose properties right, viewport fills
        self.top_bar(ui, real, cx);
        egui::Panel::bottom("anim_tl").resizable(true).default_size(240.0).size_range(150.0..=520.0).frame(crate::theme::card().inner_margin(egui::Margin::symmetric(10, 6))).show(ui, |ui| { self.transport(ui, real); ui.add_space(4.0); self.timeline(ui, real); });
        { let w = (ui.available_width() * 0.22).clamp(240.0, 340.0); egui::Panel::right("anim_side").default_size(w).size_range(220.0..=400.0).frame(crate::theme::card()).show(ui, |ui| crate::theme::fixed_panel(ui, |ui| {
            let h = (ui.available_height() * 0.42).clamp(100.0, 320.0); ui.allocate_ui(vec2(ui.available_width(), h), |ui| { ui.set_min_height(h); self.outliner(ui, real, h); }); ui.separator();
            egui::ScrollArea::vertical().id_salt("anim_insp").auto_shrink([false, false]).show(ui, |ui| self.inspector(ui, real)); })); }
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| self.viewport(ui, real, cx));
        if self.pending_commit && !ctx.input(|i| i.pointer.any_down()) { self.commit(real); }
        self.sync_posed(real);
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        // the clips themselves ride in Build's scene.json (`BuildScene::anims`); this entry keeps the tab's own state
        vec![("state.json".into(), serde_json::to_vec(&serde_json::json!({"clip": self.cur, "time": self.time, "auto_key": self.auto_key})).unwrap_or_default())]
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        if let Some(v) = e.get("state.json").and_then(|b| crate::project::parse::<serde_json::Value>(b)) { self.cur = v["clip"].as_u64().map(|x| x as u32); self.time = v["time"].as_f64().unwrap_or(0.0) as f32; self.auto_key = v["auto_key"].as_bool().unwrap_or(true); }
        self.posed = None; self.undo.clear(); self.selkeys.clear(); self.sel = Sel::default(); self.picker.invalidate();
    }
    fn test_scenario(&mut self, cx: &mut TabCtx) { self.scenario(cx); }
}

impl AnimateTab {
    /// Headless session: demo scene, a walk clip with eased keys + a shape-key track, copy/paste, keying through the gizmo path, GLB export check.
    fn scenario(&mut self, cx: &mut TabCtx) {
        let handle = self.handle.clone(); let mut g = handle.write().unwrap_or_else(|e| e.into_inner()); let s: &mut BuildScene = &mut g;
        if s.objects.is_empty() { preview::demo_scene(s, cx.shared); }
        let find = |s: &BuildScene, n: &str| s.objects.iter().find(|o| o.name == n).map(|o| o.id).unwrap_or_else(|| panic!("no object {n}"));
        // a shape key on the torso: widen
        let torso = find(s, "Torso"); { let o = s.obj_mut(torso).unwrap(); let base = o.mesh.verts.clone(); let verts: Vec<[f32; 3]> = base.iter().map(|v| [v[0] * 1.5, v[1], v[2] * 1.5]).collect(); o.morphs.push(Morph { name: "puff".into(), weight: 0.0, verts }); }
        s.touch(); self.sync_posed(s);
        let id = self.new_anim(s, "walk"); assert_eq!(self.cur, Some(id)); self.sync_posed(s);
        let (ul, ur, ll, lr, pel, hd) = (find(s, "UpperLeg_L"), find(s, "UpperLeg_R"), find(s, "LowerLeg_L"), find(s, "LowerLeg_R"), find(s, "Pelvis"), find(s, "Head"));
        let (al, ar) = (find(s, "UpperArm_L"), find(s, "UpperArm_R"));
        { let a = s.anims.iter_mut().find(|a| a.id == id).unwrap(); a.length = 1.0; a.fps = 30.0;
          let swing = |a: &mut Anim, obj: ObjId, amp: f32, phase: f32| { let tr = a.tracks.entry(obj).or_default(); for (t, k) in [(0.0f32, 0.0f32), (0.25, 1.0), (0.5, 0.0), (0.75, -1.0), (1.0, 0.0)] { let kk = if phase < 0.0 { -k } else { k }; set_key(&mut tr.rot, t, [kk * amp, 0.0, 0.0], Some(if t == 0.25 || t == 0.75 { Ease::Smooth } else { Ease::Out })); } };
          swing(a, ul, 0.7, 1.0); swing(a, ur, 0.7, -1.0); swing(a, al, 0.6, -1.0); swing(a, ar, 0.6, 1.0);
          for (t, k) in [(0.0f32, 0.0f32), (0.45, 0.8), (1.0, 0.0)] { set_key(&mut a.tracks.entry(ll).or_default().rot, t, [-k * 0.5, 0.0, 0.0], None); set_key(&mut a.tracks.entry(lr).or_default().rot, t, [-(0.8 - k) * 0.5, 0.0, 0.0], None); }
          for (t, y) in [(0.0f32, 0.92f32), (0.25, 0.98), (0.5, 0.92), (0.75, 0.98), (1.0, 0.92)] { set_key(&mut a.tracks.entry(pel).or_default().pos, t, [0.0, y, 0.0], Some(Ease::Smooth)); }
          for (t, w) in [(0.0f32, 0.0f32), (0.5, 1.0), (1.0, 0.0)] { set_key(a.tracks.entry(torso).or_default().morph.entry("puff".into()).or_default(), t, [w, 0.0, 0.0], None); }
          set_key(&mut a.tracks.entry(hd).or_default().rot, 0.5, [0.0, 0.5, 0.0], Some(Ease::Step)); set_key(&mut a.tracks.entry(hd).or_default().rot, 0.0, [0.0; 3], Some(Ease::Step)); }
        // bones: sway the pole's parent bone (first bone) and its child
        let bones: Vec<ObjId> = s.objects.iter().filter(|o| o.kind == ObjKind::Bone).map(|o| o.id).collect();
        { let a = s.anims.iter_mut().find(|a| a.id == id).unwrap(); for (i, b) in bones.iter().enumerate() { let tr = a.tracks.entry(*b).or_default(); for (t, z) in [(0.0f32, 0.0f32), (0.5, 0.5), (1.0, 0.0)] { set_key(&mut tr.rot, t, [0.0, 0.0, z * if i == 0 { 1.0 } else { 1.6 }], Some(Ease::Smooth)); } } }
        self.touch(s); self.commit(s);
        // second (non-looping) clip made through the keying path: move an object with the posed clone and auto-key it
        let id2 = self.new_anim(s, "wave"); s.anims.iter_mut().find(|a| a.id == id2).unwrap().looped = false; self.sync_posed(s); self.time = 0.5; self.pose_key = None; self.apply_pose(s);
        self.posed.as_mut().unwrap().obj_mut(al).unwrap().rot = [-2.2, 0.0, 0.3]; self.commit_live(s, &[al]); self.commit(s);
        let w = s.anims.iter().find(|a| a.id == id2).unwrap(); assert_eq!(w.tracks[&al].rot.len(), 2, "rest key at 0 + key at 0.5"); assert_eq!(w.tracks[&al].rot[0].t, 0.0);
        // copy / paste / undo
        self.selkeys = [KeyId { obj: al, chan: Chan::Rot, ms: 500 }].into(); self.do_copy(s); self.time = 0.9; self.do_paste(s); assert_eq!(s.anims.iter().find(|a| a.id == id2).unwrap().tracks[&al].rot.len(), 3);
        self.do_undo(s, false); assert_eq!(s.anims.iter().find(|a| a.id == id2).unwrap().tracks[&al].rot.len(), 2); self.do_undo(s, true); assert_eq!(s.anims.iter().find(|a| a.id == id2).unwrap().tracks[&al].rot.len(), 3);
        self.cur = Some(id); self.time = 0.4; self.selkeys.clear(); self.rev += 1; self.pose_key = None; self.sync_posed(s);
        self.sel.set_objs(vec![ul], s); self.cam = Cam::default(); preview::frame_all(&mut self.cam, s); self.cam.yaw = 0.5; self.cam.pitch = 0.2; self.cam.target = Vec3::new(0.0, 1.0, 0.0); self.cam.dist = 6.0; self.framed = true;
        // export: clips must be in the GLB, named with -loop for the looping one
        let glb = glb_bytes(s, cx.shared);
        let jl = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize; let j: serde_json::Value = serde_json::from_slice(&glb[20..20 + jl]).unwrap();
        let names: Vec<String> = j["animations"].as_array().unwrap().iter().map(|a| a["name"].as_str().unwrap().to_string()).collect(); assert_eq!(names, vec!["walk-loop", "wave"], "{names:?}");
        let chans = j["animations"][0]["channels"].as_array().unwrap(); assert!(chans.iter().any(|c| c["target"]["path"] == "weights") && chans.iter().any(|c| c["target"]["path"] == "rotation") && chans.iter().any(|c| c["target"]["path"] == "translation"));
        if let Ok(p) = crate::dev_env("KILN_EXPORT") { let _ = std::fs::write(&p, &glb); }
        // project round trip keeps the clips (they are part of the Build scene)
        let e: HashMap<String, Vec<u8>> = s.to_entries().into_iter().collect(); let r = BuildScene::from_entries(&e).unwrap(); assert_eq!(r.anims.len(), 2); assert_eq!(r.anims[0].key_count(), s.anims[0].key_count());
        s.touch_xf(); self.base_key = (s.sgen, s.xgen);
    }
}
fn glb_bytes(s: &BuildScene, sh: &Shared) -> Vec<u8> { build::glb::export_glb(s, sh).expect("glb") }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn blend_applies_weights() {
        let mut s = BuildScene::default(); let id = s.add_mesh_object("m", build::emesh::make_box(1.0, 1.0, 1.0)); let o = s.obj_mut(id).unwrap();
        let tgt: Vec<[f32; 3]> = o.mesh.verts.iter().map(|v| [v[0] * 3.0, v[1], v[2]]).collect(); o.morphs.push(Morph { name: "k".into(), weight: 0.5, verts: tgt });
        let b = blend_mesh(o); let (a, c) = (o.mesh.verts[0], b.verts[0]); assert!((c[0] - a[0] * 2.0).abs() < 1e-5 && c[1] == a[1]);
    }
    #[test] fn pose_never_touches_real_scene_and_resets() {
        let mut real = BuildScene::default(); let id = real.add_object("b", ObjKind::Bone); let mut a = Anim::new(1, "t");
        set_key(&mut a.tracks.entry(id).or_default().pos, 0.0, [0.0; 3], None); set_key(&mut a.tracks.entry(id).or_default().pos, 1.0, [2.0, 0.0, 0.0], None);
        let mut posed = real.clone(); let mut ov = HashSet::new();
        eval_pose(&real, &mut posed, Some(&a), 0.5, &mut ov); assert_eq!(posed.obj(id).unwrap().pos, [1.0, 0.0, 0.0]); assert_eq!(real.obj(id).unwrap().pos, [0.0; 3]); assert!(posed.xgen != real.xgen);
        eval_pose(&real, &mut posed, None, 0.5, &mut ov); assert_eq!(posed.obj(id).unwrap().pos, [0.0; 3]);
    }
}
