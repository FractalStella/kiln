// Rigs for the screenshots and for "Load the example".
use super::masks::{MaskMode, Shape};
use super::*;

impl Rig2d {
    pub(super) fn scenario(&mut self) {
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
            match export::glb(&self.gpu, d, "rig", 100.0, false) {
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
    pub(super) fn scenario_weights(&mut self, all: &[u32]) {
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
        match export::glb(&self.gpu, self.doc.as_ref().unwrap(), "rig", 100.0, false) {
            Ok((_, b, note)) => println!("glb with tight + painted layer: {} bytes - {note}", b.len()),
            Err(e) => println!("glb failed: {e}"),
        }
        let g = self.gpu.clone();
        let r = self.doc.as_mut().unwrap().set_contour(&g, big, 3.0, 0.0, 2.0);
        println!("contour mesh: {:?}", r.as_ref().map(|c| *c).map_err(|e| e.to_string()));
        self.apply_phys_preset(all[0], "Hair / tail");
        self.recompose();
        match export::glb(&self.gpu, self.doc.as_ref().unwrap(), "rig", 100.0, false) {
            Ok((_, b, note)) => println!("glb with contour mesh + physics: {} bytes - {note}", b.len()),
            Err(e) => println!("glb failed: {e}"),
        }
    }
    pub(super) fn scenario_assets(&self) {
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
    pub(super) fn shot_steps(&mut self, f: &std::path::Path) {
        let Ok(imp) = import::open(f, &self.opts) else { return };
        let doc = Doc::from_import(&self.gpu, imp);
        self.undo.clear();
        self.undo.push(doc.snapshot());
        self.anim = doc.anims.first().map(|a| a.id);
        self.doc = Some(doc);
        self.sel = Sel::None;
        self.dirty = true;
        self.view.request_fit();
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
        if step == "export"
            && let Some(ctx) = &self.ectx
        {
            crate::ui::export_card::open(ctx, "rig2d");
        }
    }
    pub(super) fn scenario_ext(&mut self) {
        let Some(doc) = self.doc.as_ref() else { return };
        let ids: Vec<Id> = (0..doc.nodes.len()).filter(|i| doc.layer(*i).is_some()).collect();
        let big = *ids.iter().max_by_key(|i| doc.layer(**i).map_or(0, |l| l.w * l.h)).unwrap();
        self.refresh_pose();
        self.recompose();
        let v = self.layer_world.iter().find(|(i, _)| *i == big).map(|(_, v)| v.clone()).unwrap_or_default();
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in &v {
            x0 = x0.min(p[0]);
            x1 = x1.max(p[0]);
            y0 = y0.min(p[1]);
            y1 = y1.max(p[1]);
        }
        let (g, sc) = (self.gpu.clone(), self.liquid_scale());
        let lid = self.doc.as_mut().unwrap().add_liquid(
            &g,
            None,
            &[[x0 + (x1 - x0) * 0.3, y0 + (y1 - y0) * 0.7], [x0 + (x1 - x0) * 0.75, y0 + (y1 - y0) * 0.72]],
            sc,
        );
        let other = ids.iter().copied().find(|i| *i != big).unwrap_or(big);
        self.sel = Sel::Node(other);
        self.ext_ui.mask_op = MaskMode::Subtract;
        self.ext_ui.mask_feather = 12.0;
        self.add_mask_shape(Shape::Ellipse {
            c: [(x0 + x1) / 2.0, y0 + (y1 - y0) * 0.15],
            rx: (x1 - x0) * 0.3,
            ry: (y1 - y0) * 0.2,
            rot: 0.0,
        });
        if let Some(t) = self.ext_ui.shared.first().cloned() {
            self.asset_fill(&t, big);
        }
        self.sel = Sel::Node(ids[0]);
        self.make_wipe(ids[0]);
        self.sel = Sel::Node(lid);
        self.ext_ui.liq_preview = false;
        self.dirty = true;
        self.recompose();
        let t0 = std::time::Instant::now();
        for k in 0..30 {
            self.t = k as f32 * 0.1;
            self.dirty = true;
            self.mode = Mode::Animate;
            self.recompose();
        }
        println!("ext scenario: 30 composed frames (liquid + masks + fill) in {:.1} ms each", t0.elapsed().as_secs_f32() * 1000.0 / 30.0);
        self.t = 0.0;
    }
}
