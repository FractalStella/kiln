//! Inspector section for Liquid 2: mode (Pour / Jet), presets, gravity, jet, splatter and look settings, plus a live motion preview plot.
use super::liquid2::{self, Mode};
use super::*;

fn col3(ui: &mut egui::Ui, c: &mut [f32; 3], label: &str) -> bool {
    let mut e = Color32::from_rgb((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8); let mut ch = false;
    ui.horizontal(|ui| { if ui.color_edit_button_srgba(&mut e).changed() { *c = [e.r() as f32 / 255.0, e.g() as f32 / 255.0, e.b() as f32 / 255.0]; ch = true; } ui.label(label); }); ch
}

impl Rig2d {
    pub(super) fn liquid2_section(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(mut lq) = self.doc.as_ref().and_then(|d| d.ext.liquids.get(&id)).cloned() else { return }; let before = lq.clone();
        let (mut moved, mut done) = (false, false);
        macro_rules! sl { ($ui:expr, $f:expr, $r:expr, $t:expr) => {{ let r = $ui.add(egui::Slider::new(&mut $f, $r).text($t)); moved |= r.changed(); done |= r.drag_stopped() || r.lost_focus(); }}; }
        macro_rules! ck { ($ui:expr, $f:expr, $t:expr) => {{ if $ui.checkbox(&mut $f, $t).changed() { moved = true; done = true; } }}; }
        ui.label(egui::RichText::new("Liquid mode").strong().color(accent()));
        ui.horizontal(|ui| {
            for m in [Mode::Pour, Mode::Jet] { if ui.selectable_label(lq.v2.mode == m, m.label()).on_hover_text(if m == Mode::Pour { "A ribbon along the path that sags and drips" } else { "A stream shot from the first path point (SOURCE) to the last (TARGET), with impact splash" }).clicked() { lq.v2.mode = m; moved = true; done = true; } }
            egui::ComboBox::from_id_salt("liq_preset").selected_text("preset...").show_ui(ui, |ui| { for n in liquid2::PRESETS { if ui.selectable_label(false, n).clicked() { liquid2::apply_preset(&mut lq, n); moved = true; done = true; } } });
        });
        if lq.v2.mode == Mode::Jet { ui.weak("Drag the SOURCE (green) and TARGET (red) handles on the canvas. Time scrubber: tick Preview below."); }
        sl!(ui, lq.gravity, 0.05..=6.0, "gravity strength"); sl!(ui, lq.v2.gravity_dir, -180.0..=180.0, "gravity direction deg (-90 = down)"); sl!(ui, lq.viscosity, 0.0..=1.0, "viscosity (resists gravity)");
        if lq.v2.mode == Mode::Pour { sl!(ui, lq.v2.stretch, 0.3..=3.0, "drip length stretch"); }
        if lq.v2.mode == Mode::Jet {
            egui::CollapsingHeader::new("Jet").default_open(true).show(ui, |ui| {
                let j = &mut lq.v2.jet;
                sl!(ui, j.travel, 0.1..=4.0, "travel time s (source -> target)"); sl!(ui, j.duration, 0.1..=12.0, "duration s"); sl!(ui, lq.start, 0.0..=20.0, "start time s");
                ck!(ui, j.pulses, "pulses / bursts"); if j.pulses { sl!(ui, j.rate, 0.2..=8.0, "bursts per second"); sl!(ui, j.burst, 0.05..=2.0, "burst length s"); }
                sl!(ui, j.arc_height, -400.0..=600.0, "arc height px"); ck!(ui, j.gravity_arc, "arc from gravity"); sl!(ui, j.taper, 0.0..=1.0, "taper toward the head"); sl!(ui, j.bulb, 0.6..=2.0, "head bulb");
                sl!(ui, j.turbulence, 0.0..=2.0, "wobble / turbulence"); sl!(ui, j.turb_freq, 0.2..=8.0, "turbulence frequency"); sl!(ui, j.breakup, 0.0..=1.0, "break into droplets");
                sl!(ui, lq.thickness, 2.0..=160.0, "stream thickness px");
            });
            egui::CollapsingHeader::new("Splatter").default_open(true).show(ui, |ui| {
                let s = &mut lq.v2.splat; ck!(ui, s.on, "splash at the target");
                { let mut c = s.count as i32; let r = ui.add(egui::Slider::new(&mut c, 0..=60).text("droplets per impact")); s.count = c as u32; moved |= r.changed(); done |= r.drag_stopped(); }
                sl!(ui, s.spread, 10.0..=360.0, "spread angle deg"); sl!(ui, s.dir_offset, -180.0..=180.0, "direction offset deg"); sl!(ui, s.speed, 20.0..=1200.0, "speed px/s"); sl!(ui, s.size, 1.0..=60.0, "droplet size px"); sl!(ui, s.size_var, 0.0..=0.95, "size variation"); sl!(ui, s.life, 0.2..=4.0, "flight time s");
                sl!(ui, s.puddle, 0.0..=500.0, "puddle width px"); sl!(ui, s.puddle_r, 1.0..=60.0, "puddle thickness px"); { let mut c = s.puddle_drips as i32; let r = ui.add(egui::Slider::new(&mut c, 0..=8).text("puddle drips")); s.puddle_drips = c as u32; moved |= r.changed(); done |= r.drag_stopped(); } sl!(ui, s.puddle_fade, 0.0..=8.0, "puddle fade s (0 = stays)");
                { let mut c = s.stains as i32; let r = ui.add(egui::Slider::new(&mut c, 0..=30).text("stains left behind")); s.stains = c as u32; moved |= r.changed(); done |= r.drag_stopped(); } sl!(ui, s.stain_fade, 0.0..=20.0, "stain fade s (0 = permanent)"); sl!(ui, s.floor, -100.0..=600.0, "landing line px past the target");
                { let mut sd = s.seed as i32; let r = ui.add(egui::DragValue::new(&mut sd).range(0..=9999).prefix("splash seed ")); s.seed = sd as u32; moved |= r.changed(); done |= r.lost_focus() || r.drag_stopped(); }
                let j = &mut lq.v2.jet; sl!(ui, j.ambient, 0.0..=40.0, "ambient droplets / s along the stream"); sl!(ui, j.ambient_speed, 0.0..=400.0, "ambient sideways speed");
            });
        }
        egui::CollapsingHeader::new("Look").default_open(false).show(ui, |ui| {
            let k = &mut lq.v2.look;
            let mut c = false; c |= col3(ui, &mut lq.color, "base colour"); c |= col3(ui, &mut k.edge_col, "edge colour"); c |= col3(ui, &mut k.hl_col, "highlight colour"); c |= col3(ui, &mut k.drip_col, "drip colour"); c |= col3(ui, &mut k.sss_col, "subsurface colour"); c |= col3(ui, &mut k.glow_col, "glow colour"); c |= col3(ui, &mut k.outline_col, "outline colour"); if c { moved = true; done = true; }
            sl!(ui, k.edge_mix, 0.0..=1.0, "gradient to edge colour"); sl!(ui, k.drip_mix, 0.0..=1.0, "drip colour mix"); sl!(ui, k.falloff, 0.0..=0.95, "opacity falloff (centre vs rim)"); sl!(ui, k.sss, 0.0..=2.0, "subsurface / inner glow");
            sl!(ui, k.fresnel, 0.0..=2.0, "fresnel rim"); sl!(ui, k.fresnel_pow, 0.5..=8.0, "fresnel sharpness"); sl!(ui, k.spec_pow, 4.0..=200.0, "specular sharpness (size)"); sl!(ui, lq.gloss, 0.0..=2.0, "specular strength");
            sl!(ui, k.light_dir, -180.0..=180.0, "light direction deg"); sl!(ui, k.light_h, 0.1..=2.0, "light height"); sl!(ui, k.refract, 0.0..=40.0, "refraction px (distorts what is below)");
            sl!(ui, k.foam, 0.0..=1.0, "foam / bubbles"); sl!(ui, k.streaks, 0.0..=1.0, "streaks"); sl!(ui, k.noise, 0.0..=1.0, "surface variation"); sl!(ui, k.noise_scale, 4.0..=200.0, "variation scale px");
            sl!(ui, k.edge_soft, 0.3..=12.0, "edge softness px"); sl!(ui, k.profile, 0.3..=3.0, "thickness profile (flat .. pointed)"); sl!(ui, k.outline, 0.0..=12.0, "outline px"); sl!(ui, k.glow, 0.0..=2.0, "emission / glow");
            let name = k.tex.and_then(|t| self.ext_ui.shared.iter().find(|x| x.id == t)).map_or("none".to_string(), |t| t.name.clone());
            ui.horizontal(|ui| { ui.label("texture overlay"); egui::ComboBox::from_id_salt("liq_tex").selected_text(name).show_ui(ui, |ui| { if ui.selectable_label(k.tex.is_none(), "none").clicked() { k.tex = None; moved = true; done = true; } for t in &self.ext_ui.shared { if ui.selectable_label(k.tex == Some(t.id), &t.name).clicked() { k.tex = Some(t.id); if k.tex_strength <= 0.0 { k.tex_strength = 0.6; } moved = true; done = true; } } }); });
            if k.tex.is_some() { sl!(ui, k.tex_scale, 0.1..=6.0, "texture scale"); sl!(ui, k.tex_strength, 0.0..=1.0, "texture strength"); }
            let mut bl = self.doc.as_ref().and_then(|d| d.layer(id)).map_or(Blend::Normal, |l| l.blend); let b0 = bl;
            egui::ComboBox::from_label("blend").selected_text(bl.label()).show_ui(ui, |ui| { for b in Blend::ALL { ui.selectable_value(&mut bl, b, b.label()); } });
            if bl != b0 { if let Some(l) = self.doc.as_mut().and_then(|d| d.layer_mut(id)) { l.blend = bl; } self.dirty = true; self.commit(); }
        });
        // live motion preview: where a droplet / the stream head goes, with 0.25 s ticks
        { let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width().min(300.0), 110.0), egui::Sense::hover()); let p = ui.painter_at(rect); p.rect_filled(rect, 3.0, Color32::from_rgb(24, 20, 17));
          let g = liquid2::gdir(&lq); let gu = [g[0], -g[1]]; let gs = 900.0 * liquid2::gfac(&lq);
          let pts: Vec<V2> = if lq.v2.mode == Mode::Jet { liquid2::arc_points(&lq, 32) } else { (0..=24).map(|i| { let t = i as f32 * 0.05; let d = 0.25 * (gs / 17.0).sqrt() * t + 0.5 * gs * t * t * 0.5; [gu[0] * d, gu[1] * d] }).collect() };
          let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN); for q in &pts { x0 = x0.min(q[0]); x1 = x1.max(q[0]); y0 = y0.min(q[1]); y1 = y1.max(q[1]); }
          let k = ((rect.width() - 24.0) / (x1 - x0).max(1.0)).min((rect.height() - 24.0) / (y1 - y0).max(1.0)); let m = |q: V2| pos2(rect.center().x + (q[0] - (x0 + x1) / 2.0) * k, rect.center().y - (q[1] - (y0 + y1) / 2.0) * k);
          p.add(egui::Shape::line(pts.iter().map(|q| m(*q)).collect(), Stroke::new(1.5, accent())));
          for (i, q) in pts.iter().enumerate() { if i % 5 == 0 { p.circle_filled(m(*q), 2.5, Color32::WHITE); } }
          let c = rect.left_top() + vec2(18.0, 18.0); p.arrow(c, vec2(gu[0], -gu[1]) * 14.0, Stroke::new(1.5, Color32::from_rgb(90, 200, 255))); p.text(rect.left_bottom() + vec2(6.0, -4.0), egui::Align2::LEFT_BOTTOM, if lq.v2.mode == Mode::Jet { "stream path (dots = source..target) · blue arrow = gravity" } else { "drip fall (dots every 0.25 s) · blue arrow = gravity" }, egui::FontId::proportional(10.0), Color32::from_gray(150)); }
        if lq != before {
            let jet_on = lq.v2.mode == Mode::Jet && before.v2.mode != Mode::Jet; let g = self.gpu.clone();
            if let Some(doc) = self.doc.as_mut() { doc.ext.liquids.insert(id, lq.clone()); doc.relayout_liquid(&g, id, false); }
            if jet_on { self.ext_ui.liq_preview = true; self.ext_ui.liq_play = false; self.ext_ui.liq_t = lq.settled_t(); }
            bump_rev(); self.dirty = true; self.refresh_pose();
        }
        if done { let g = self.gpu.clone(); if let Some(doc) = self.doc.as_mut() { doc.relayout_liquid(&g, id, true); } self.commit(); }
        let _ = moved; ui.separator();
    }
}
