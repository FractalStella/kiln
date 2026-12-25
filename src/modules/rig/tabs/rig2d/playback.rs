// The clip and the playhead: the pose and the picture at that moment, and values that become keys there.
use super::*;

impl Rig2d {
    pub(super) fn cur_anim(&self) -> Option<&Anim> {
        let id = self.anim?;
        self.doc.as_ref()?.anims.iter().find(|a| a.id == id)
    }
    /// Whether this value has a key at the playhead.
    pub(super) fn chan_key_here(&self, t: Target, c: Chan) -> bool {
        self.cur_anim().and_then(|a| keyops::track_of(a, t)).is_some_and(|tr| keyops::key_at(tr.chan(c), self.t))
    }
    /// The same for a value that is no part of a layer or bone: a bend, a drive, the wind.
    pub(super) fn param_key_here(&self, name: &str) -> bool {
        self.cur_anim().and_then(|a| a.params.get(name)).is_some_and(|keys| keyops::key_at(keys, self.t))
    }
    pub(super) fn show_anim(&self) -> bool {
        self.mode == Mode::Animate || self.playing
    }
    pub(super) fn pose_t(&self) -> f32 {
        if !self.show_anim() && self.tool == Tool::Weights && self.x.wp_bend != 0.0 && self.wp_bone.is_some() {
            -1.0
        } else if !self.show_anim() && self.t <= 0.0 {
            1e-5
        } else {
            self.t
        }
    }
    pub(super) fn recompose(&mut self) {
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
        self.comp.compose(&list, backdrop(), false);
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
    pub(super) fn refresh_pose(&mut self) {
        let Some(doc) = &self.doc else { return };
        let anim = if self.show_anim() { self.cur_anim() } else { None };
        self.pose = Some(doc.eval_pose(anim, self.pose_t()));
    }
    pub(super) fn cur_val(&self, t: Target, c: Chan) -> f32 {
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
    pub(super) fn ensure_anim(&mut self) -> Option<u32> {
        if let Some(a) = self.anim {
            return Some(a);
        }
        let doc = self.doc.as_mut()?;
        let id = doc.new_id();
        let name = doc.free_clip_name();
        doc.anims.push(Anim::new(id, &name));
        self.anim = Some(id);
        Some(id)
    }
    pub(super) fn set_chan(&mut self, t: Target, c: Chan, v: f32) -> bool {
        let ok = self.set_chan_nr(t, c, v);
        if ok {
            bump_rev();
            self.dirty = true;
            self.refresh_pose();
        }
        ok
    }
    pub(super) fn set_chan_nr(&mut self, t: Target, c: Chan, v: f32) -> bool {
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
    pub(super) fn set_chan_one(&mut self, t: Target, c: Chan, v: f32) -> bool {
        if self.mode == Mode::Animate {
            if let Target::Node(i) = t {
                if c != Chan::Alpha && self.doc.as_ref().is_some_and(|d| d.is_bound(i)) {
                    self.nudge("This layer is skinned to bones: in Animate, pose the bones instead (move the layer itself in Setup)");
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
    pub(super) fn key_selected(&mut self) {
        let (nodes, mut bones) = self.sel_items();
        for b in bones.clone() {
            if let Some((other, _)) = self.mirror_of(b).filter(|(other, _)| !bones.contains(other)) {
                bones.push(other);
            }
        }
        let targets: Vec<Target> = bones.into_iter().map(Target::Bone).chain(nodes.into_iter().map(Target::Node)).collect();
        if targets.is_empty() {
            return;
        }
        if self.mode != Mode::Animate {
            self.set_mode(Mode::Animate);
        }
        self.key_targets(&targets);
        self.changed();
    }
    /// Keys each target where it is now. Mirrored bones keep their own values: a key here never changes the pose.
    pub(super) fn key_targets(&mut self, targets: &[Target]) {
        for &t in targets {
            for c in [Chan::X, Chan::Y, Chan::Rot, Chan::Sx, Chan::Sy] {
                let v = self.cur_val(t, c);
                self.set_chan_one(t, c, v);
            }
        }
    }
    pub(super) fn playhead_locked(&mut self) -> bool {
        if self.mode == Mode::Setup {
            self.nudge("Setup edits the rest pose, so the playhead is locked. Switch to Animate (Tab) to scrub and key");
            true
        } else {
            false
        }
    }
    pub(super) fn toggle_play(&mut self) {
        if !self.playing && self.mode == Mode::Setup {
            self.set_mode(Mode::Animate);
            self.nudge("Playing switched to Animate (Tab goes back to Setup)");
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
    pub(super) fn advance(&mut self, dt: f32) {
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
    pub(super) fn set_mode(&mut self, m: Mode) {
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
        self.unpick_all();
        self.dirty = true;
        self.refresh_pose();
    }
}
