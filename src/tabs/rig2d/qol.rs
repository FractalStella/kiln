//! Animator conveniences found in Moho / Spine: IK dragging of bone chains, copy / paste pose, reset to the Setup pose,
//! frame and key stepping, playback speed, bone name labels and removing redundant keys.
use super::*;

/// Bone values copied with Ctrl+Shift+C: (bone, x, y, rot, sx, sy)
pub type PoseClip = Vec<(u32, [f32; 5])>;
const BONE_CH: [Chan; 5] = [Chan::X, Chan::Y, Chan::Rot, Chan::Sx, Chan::Sy];

impl Rig2d {
    fn bone_parent(&self, b: u32) -> Option<u32> { self.doc.as_ref()?.bones.iter().find(|x| x.id == b)?.parent }
    /// Bones the IK drag of `id` rotates: the bone and its parent (a limb), or every ancestor with "whole chain"; a locked bone ends the chain.
    fn ik_chain(&self, id: u32) -> Vec<u32> {
        let max = if self.qa.ik_full { 32 } else { 2 }; let mut v = vec![id]; let mut p = self.bone_parent(id);
        while v.len() < max { let Some(b) = p else { break }; if self.bone_locked(b) { break; } v.push(b); p = self.bone_parent(b); }
        v
    }
    /// IK drag: rotate the chain (CCD) so the tip of bone `id` reaches `target` (world units).
    pub(super) fn ik_drag(&mut self, id: u32, target: V2) {
        let chain = self.ik_chain(id);
        for _ in 0..8 {
            for &j in &chain {
                let (Some((h, _, _)), Some((_, tip, _))) = (self.bone_ends(j), self.bone_ends(id)) else { return };
                let (a1, a2) = ((tip[1] - h[1]).atan2(tip[0] - h[0]), (target[1] - h[1]).atan2(target[0] - h[0]));
                let mut d = wrap_deg((a2 - a1).to_degrees()); if d.abs() < 0.01 { continue; }
                // a mirrored parent turns the rotation the other way
                let pw = self.bone_parent(j).and_then(|p| self.pose.as_ref()?.bones.get(&p)).map_or(IDENT, |b| b.world); if pw[0] * pw[3] - pw[1] * pw[2] < 0.0 { d = -d; }
                let r = self.cur_val(Target::Bone(j), Chan::Rot); self.set_chan_nr(Target::Bone(j), Chan::Rot, r + d); self.refresh_pose();
            }
            if self.bone_ends(id).is_some_and(|(_, tip, _)| (tip[0] - target[0]).hypot(tip[1] - target[1]) < 0.5) { break; }
        }
        bump_rev(); self.dirty = true;
    }
    fn chosen_bones(&self) -> Vec<u32> { let b = self.sel_items().1; if b.is_empty() { self.doc.as_ref().map_or(vec![], |d| d.bones.iter().map(|b| b.id).collect()) } else { b } }
    /// Ctrl+Shift+C: the pose of the selected bones (every bone when none is selected) at the playhead.
    pub(super) fn copy_pose(&mut self) {
        let bones = self.chosen_bones(); if bones.is_empty() { return; }
        self.qa.pose_clip = bones.iter().map(|b| (*b, BONE_CH.map(|c| self.cur_val(Target::Bone(*b), c)))).collect();
        self.status = crate::pl(format!("Copied the pose of {} bone(s): Ctrl+Shift+V pastes it at the playhead", bones.len()));
    }
    /// Ctrl+Shift+V: the copied pose at the playhead (keys in Animate, the Setup pose in Setup); only the selected bones when some are selected.
    pub(super) fn paste_pose(&mut self) {
        if self.qa.pose_clip.is_empty() { self.nudge("Copy a pose first (Ctrl+Shift+C)", None); return; }
        let only = self.sel_items().1; let clip = self.qa.pose_clip.clone(); let mut n = 0;
        for (b, v) in clip { if (!only.is_empty() && !only.contains(&b)) || self.bone_locked(b) || !self.doc.as_ref().is_some_and(|d| d.bones.iter().any(|x| x.id == b)) { continue; }
            for (c, x) in BONE_CH.iter().zip(v) { if (self.cur_val(Target::Bone(b), *c) - x).abs() > 1e-5 { self.set_chan_one(Target::Bone(b), *c, x); } } n += 1; }
        bump_rev(); self.dirty = true; self.refresh_pose(); self.commit();
        self.status = crate::pl(format!("Pasted the pose on {n} bone(s) at {:.2} s", self.t));
    }
    /// Shift+R: the selected bones (every bone when none is selected) back to their Setup pose at the playhead.
    pub(super) fn reset_to_setup(&mut self) {
        if self.mode != Mode::Animate { self.nudge("Reset to Setup pose keys the rest pose at the playhead: use it in Animate", Some(Mode::Animate)); return; }
        let bones = self.chosen_bones(); let mut n = 0;
        for b in bones { if self.bone_locked(b) { continue; } let mut ch = false;
            for c in BONE_CH { if let Some(r) = self.rest_val(Target::Bone(b), c) { ch |= self.set_chan_one(Target::Bone(b), c, r); } } n += ch as usize; }   // always keyed, even when already at rest
        bump_rev(); self.dirty = true; self.refresh_pose(); self.commit();
        self.status = crate::pl(format!("{n} bone(s) back to the Setup pose at {:.2} s", self.t));
    }
    /// The selected layers' mesh deform (every layer with deform keys when none is selected) back to the Setup shape, keyed at the playhead.
    pub(super) fn reset_deform(&mut self) {
        if self.mode != Mode::Animate { self.nudge("Reset deform keys the Setup shape at the playhead: use it in Animate", Some(Mode::Animate)); return; }
        let mut nodes = self.sel_items().0; if nodes.is_empty() { nodes = self.cur_anim().map(|a| a.nodes.iter().filter(|(_, t)| !t.ffd.is_empty()).map(|(i, _)| *i).collect()).unwrap_or_default(); }
        let lens: Vec<(Id, usize)> = nodes.iter().filter_map(|i| self.layer_world.iter().find(|(j, _)| j == i).map(|(_, v)| (*i, v.len() * 2))).collect();
        if lens.is_empty() { self.status = "No mesh layer to reset: select a layer with a mesh".into(); return; }
        let Some(aid) = self.ensure_anim() else { return }; let t = self.t; let mut n = 0;
        if let Some(a) = self.doc.as_mut().and_then(|d| d.anims.iter_mut().find(|a| a.id == aid)) { for (i, len) in lens { set_vkey(&mut a.nodes.entry(i).or_default().ffd, t, vec![0.0; len]); n += 1; } }
        bump_rev(); self.dirty = true; self.refresh_pose(); self.commit();
        self.status = crate::pl(format!("{n} layer(s) back to the Setup shape at {t:.2} s"));
    }
    fn fps(&self) -> f32 { self.cur_anim().map_or(30.0, |a| a.fps.max(1.0)) }
    fn goto(&mut self, t: f32) { if self.playhead_locked() { return; } let len = self.cur_anim().map_or(0.0, |a| a.length); self.t = t.clamp(0.0, len.max(0.0)); self.playing = false; self.dirty = true; }
    /// ← / →: one frame back / forward (snapped to the frame grid).
    pub(super) fn step_frame(&mut self, dir: f32) { let f = self.fps(); let fr = (self.t * f + 1e-3 * dir.signum()).round() + dir; let len = self.cur_anim().map_or(0.0, |a| a.length);
        let t = fr / f; self.goto(if t > len + 1e-4 { 0.0 } else if t < -1e-4 { len } else { t }); }
    /// Shift+← / Shift+→: the previous / next key of the selection (of every animated item when nothing is selected).
    pub(super) fn jump_key(&mut self, dir: f32) {
        let Some(a) = self.cur_anim() else { return }; let (nodes, bones) = self.sel_items(); let all = nodes.is_empty() && bones.is_empty();
        let mut times: Vec<f32> = vec![];
        let mut add = |tr: &Track| { for c in Chan::ALL { times.extend(tr.chan(c).iter().map(|k| k.t)); } times.extend(tr.ffd.iter().map(|k| k.t)); };
        for (i, tr) in &a.nodes { if all || nodes.contains(i) { add(tr); } } for (b, tr) in &a.bones { if all || bones.contains(b) { add(tr); } }
        let t = self.t; let pick = if dir > 0.0 { times.iter().copied().filter(|x| *x > t + 1e-4).min_by(|a, b| a.total_cmp(b)) } else { times.iter().copied().filter(|x| *x < t - 1e-4).max_by(|a, b| a.total_cmp(b)) };
        match pick { Some(x) => self.goto(x), None => self.status = if dir > 0.0 { "No later key".into() } else { "No earlier key".into() } }
    }
    /// Remove keys that change nothing (the curve is the same without them) from the current clip, like Spine's Clean Up.
    pub(super) fn clean_keys(&mut self) {
        let Some(aid) = self.anim else { return }; let Some(a) = self.doc.as_mut().and_then(|d| d.anims.iter_mut().find(|a| a.id == aid)) else { return };
        let mut n = 0;
        for tr in a.nodes.values_mut().chain(a.bones.values_mut()) { for c in Chan::ALL { n += clean_channel(tr.chan_mut(c)); } }
        if n > 0 { bump_rev(); self.dirty = true; self.refresh_pose(); self.commit(); }
        self.status = if n > 0 { crate::pl(format!("Removed {n} redundant key(s)")) } else { "No redundant keys".into() };
    }
    /// Shortcuts of this module (called with the other canvas shortcuts: no text field focused, no dialog open).
    pub(super) fn qol_keys(&mut self, ctx: &egui::Context) {
        let (cmd, shift, alt) = ctx.input(|i| (i.modifiers.command, i.modifiers.shift, i.modifiers.alt)); let k = |key| ctx.input(|i| i.key_pressed(key));
        if cmd && shift && k(egui::Key::C) { self.copy_pose(); }
        if cmd && shift && k(egui::Key::V) { self.paste_pose(); }
        if !cmd && shift && !alt && k(egui::Key::R) { self.reset_to_setup(); }
        if !cmd && !alt && self.doc.is_some() {
            if k(egui::Key::ArrowLeft) { if shift { self.jump_key(-1.0) } else { self.step_frame(-1.0) } }
            if k(egui::Key::ArrowRight) { if shift { self.jump_key(1.0) } else { self.step_frame(1.0) } }
            if k(egui::Key::Home) { self.goto(0.0); }
            if k(egui::Key::End) { let l = self.cur_anim().map_or(0.0, |a| a.length); self.goto(l); }
        }
    }
    /// Bone names next to the bones (View > Overlays > Bone names).
    pub(super) fn bone_labels(&self, painter: &egui::Painter, origin: Pos2) {
        if !self.qa.show_names || !self.show_bones || self.clean { return; } let Some(doc) = &self.doc else { return };
        for b in &doc.bones { let Some((h, t, _)) = self.bone_ends(b.id) else { continue }; let m = self.w2s(origin, [(h[0] + t[0]) / 2.0, (h[1] + t[1]) / 2.0]);
            let g = painter.layout_no_wrap(crate::rig::display_name(&b.name).to_string(), egui::FontId::proportional(11.0), Color32::WHITE);
            let r = Rect::from_min_size(m + vec2(8.0, -g.size().y / 2.0), g.size()).expand(2.0); painter.rect_filled(r, 3.0, Color32::from_black_alpha(160)); painter.galley(r.min + vec2(2.0, 2.0), g, Color32::WHITE); }
    }
}

/// Drop the keys of one channel whose removal leaves the curve unchanged (checked at the key and at points out to both neighbours).
pub fn clean_channel(keys: &mut Vec<Key>) -> usize {
    let mut n = 0; let mut i = 0;
    while i < keys.len() && keys.len() > 1 {
        let k = keys[i].clone(); let mut rest = keys.clone(); rest.remove(i);
        let (lo, hi) = (if i > 0 { keys[i - 1].t } else { k.t }, if i + 1 < keys.len() { keys[i + 1].t } else { k.t });
        let same = (0..=32).all(|s| { let t = lo + (hi - lo) * s as f32 / 32.0; (sample_keys(&rest, t, k.v) - sample_keys(keys, t, k.v)).abs() < 1e-4 });
        if same { keys.remove(i); n += 1; } else { i += 1; }
    }
    n
}
#[cfg(test)] mod tests {
    use super::*;
    fn ks(v: &[(f32, f32)]) -> Vec<Key> { v.iter().map(|(t, x)| Key::new(*t, *x, Ease::Linear)).collect() }
    #[test] fn clean_removes_only_redundant_keys() {
        let mut a = ks(&[(0.0, 0.0), (0.5, 5.0), (1.0, 10.0)]); assert_eq!(clean_channel(&mut a), 1, "a key on a straight line"); assert_eq!(a.len(), 2);
        let mut b = ks(&[(0.0, 0.0), (0.5, 7.0), (1.0, 10.0)]); assert_eq!(clean_channel(&mut b), 0, "a real bend stays");
        let mut c = ks(&[(0.0, 3.0), (0.4, 3.0), (0.8, 3.0), (1.0, 9.0)]); clean_channel(&mut c); assert!(c.len() == 2 && c[0].v == 3.0 && c[1].v == 9.0, "a hold keeps its last key: {:?}", c.iter().map(|k| (k.t, k.v)).collect::<Vec<_>>());
        let mut d = ks(&[(0.0, 1.0)]); assert_eq!(clean_channel(&mut d), 0, "a lone key stays");
        let mut e = ks(&[(0.0, 0.0), (1.0, 4.0), (2.0, 0.0)]); assert_eq!(clean_channel(&mut e), 0);
    }
}
