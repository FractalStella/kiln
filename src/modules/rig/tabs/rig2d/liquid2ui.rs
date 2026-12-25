use super::liquid2::{self, GlowBlend, Mode, Style};
use super::*;

fn col3(ui: &mut egui::Ui, c: &mut [f32; 3], label: &str) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        if crate::ui::colour::button(ui, c).changed() {
            ch = true;
        }
        ui.label(label);
    });
    for v in c.iter_mut() {
        *v = v.clamp(0.0, 1.0);
    }
    ch
}
fn c32(c: [f32; 3], k: f32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(
        (c[0] * k * 255.0).clamp(0.0, 255.0) as u8,
        (c[1] * k * 255.0).clamp(0.0, 255.0) as u8,
        (c[2] * k * 255.0).clamp(0.0, 255.0) as u8,
        a,
    )
}
pub fn style_swatch(p: &egui::Painter, r: egui::Rect, st: Style, c: [f32; 3]) {
    p.rect_filled(r, 3.0, crate::theme::SELECTED);
    for i in 0..4 {
        let x = r.left() + 8.0 + i as f32 * 20.0;
        p.rect_filled(egui::Rect::from_min_max(pos2(x, r.top()), pos2(x + 8.0, r.bottom())), 0.0, crate::theme::a(crate::theme::TEXT, 10));
    }
    let body = egui::Rect::from_center_size(r.center(), vec2(r.width() - 12.0, r.height() * 0.58));
    let rad = body.height() / 2.0;
    let hl = |p: &egui::Painter, a: u8| {
        p.rect_filled(
            egui::Rect::from_min_size(body.min + vec2(rad * 0.7, 2.0), vec2(body.width() * 0.45, 2.5)),
            1.5,
            crate::theme::a(crate::theme::TEXT, a),
        );
    };
    match st {
        Style::Gel => {
            p.rect_filled(body, rad, c32(c, 0.95, 225));
            p.rect_filled(
                egui::Rect::from_min_max(pos2(body.left() + 2.0, body.center().y), pos2(body.right() - 2.0, body.bottom() - 1.0)),
                rad * 0.8,
                c32(c, 1.35, 70),
            );
            hl(p, 230);
            p.circle_filled(body.left_top() + vec2(rad * 0.9, rad * 0.55), 1.4, crate::theme::TEXT);
            p.rect_stroke(body, rad, Stroke::new(1.2, c32(c, 0.45, 255)), egui::StrokeKind::Inside);
        }
        Style::Water => {
            p.rect_filled(body, rad, c32(c, 1.0, 60));
            p.rect_stroke(body, rad, Stroke::new(1.6, crate::theme::a(crate::theme::TEXT, 170)), egui::StrokeKind::Inside);
            hl(p, 200);
            p.rect_filled(
                egui::Rect::from_min_size(pos2(body.center().x - 3.0, body.bottom() - 6.0), vec2(body.width() * 0.35, 1.8)),
                1.0,
                crate::theme::a(crate::theme::TEXT, 110),
            );
        }
        Style::Milky => {
            p.rect_filled(body, rad, c32(mix_w(c, 0.25), 0.92, 255));
            p.rect_filled(
                egui::Rect::from_min_max(pos2(body.left() + 2.0, body.center().y + 1.0), pos2(body.right() - 2.0, body.bottom())),
                rad * 0.8,
                crate::theme::a(crate::theme::SEPARATOR, 40),
            );
            p.rect_filled(
                egui::Rect::from_min_size(body.min + vec2(rad, 2.5), vec2(body.width() * 0.4, 3.5)),
                2.0,
                crate::theme::a(crate::theme::TEXT, 120),
            );
        }
        Style::Cartoon => {
            p.rect_filled(body, rad, c32(c, 1.0, 255));
            p.rect_filled(
                egui::Rect::from_min_max(pos2(body.left() + 1.0, body.center().y + 1.0), pos2(body.right() - 1.0, body.bottom() - 1.0)),
                rad * 0.8,
                c32(c, 0.62, 255),
            );
            p.circle_filled(body.left_top() + vec2(rad * 1.0, rad * 0.6), 2.6, crate::theme::TEXT);
            p.rect_filled(
                egui::Rect::from_min_size(body.min + vec2(rad * 1.6, rad * 0.45), vec2(body.width() * 0.18, 2.2)),
                1.0,
                crate::theme::TEXT,
            );
            p.rect_stroke(body, rad, Stroke::new(2.2, c32(c, 0.15, 255)), egui::StrokeKind::Outside);
        }
        Style::Anime => {
            p.rect_filled(body, rad, c32(c, 1.0, 250));
            p.rect_filled(
                egui::Rect::from_min_max(pos2(body.left() + 2.0, body.center().y + 2.0), pos2(body.right() - 2.0, body.bottom())),
                rad * 0.8,
                c32(c, 0.8, 120),
            );
            p.rect_filled(
                egui::Rect::from_min_size(body.min + vec2(rad * 0.8, 2.0), vec2(body.width() * 0.4, 3.5)),
                2.0,
                crate::theme::TEXT,
            );
            p.circle_filled(body.right_bottom() - vec2(rad * 1.2, rad * 0.55), 1.6, crate::theme::TEXT);
            p.rect_stroke(body, rad, Stroke::new(1.0, c32(mix_w(c, 0.5), 1.0, 220)), egui::StrokeKind::Inside);
        }
        Style::Ink => {
            p.rect_filled(body, rad * 0.7, c32(c, 0.92, 255));
            for i in 0..9 {
                let q = body.min + vec2(5.0 + i as f32 * (body.width() - 10.0) / 8.0, 3.0 + ((i * 7) % 5) as f32 * 2.0);
                p.circle_filled(q, 1.0, c32(c, 0.7, 120));
            }
            p.rect_stroke(body, rad * 0.7, Stroke::new(1.0, c32(c, 0.5, 255)), egui::StrokeKind::Inside);
        }
        Style::Glow => {
            for (k, a) in [(7.0, 18u8), (5.0, 30), (3.0, 50), (1.5, 80)] {
                p.rect_filled(body.expand(k), rad + k, c32(mix_w(c, 0.1), 1.0, a));
            }
            p.rect_filled(body, rad, c32(mix_w(c, 0.35), 1.0, 240));
            p.rect_filled(body.shrink2(vec2(rad, rad * 0.55)), rad * 0.4, crate::theme::a(crate::theme::TEXT, 200));
        }
    }
}
fn mix_w(c: [f32; 3], t: f32) -> [f32; 3] {
    [c[0] + (1.0 - c[0]) * t, c[1] + (1.0 - c[1]) * t, c[2] + (1.0 - c[2]) * t]
}

impl Rig2d {
    pub(super) fn liquid2_section(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(mut lq) = self.doc.as_ref().and_then(|d| d.ext.liquids.get(&id)).cloned() else { return };
        let before = lq.clone();
        let (mut moved, mut done) = (false, false);
        macro_rules! sl {
            ($ui:expr, $f:expr, $r:expr, $t:expr) => {{
                let r = $ui.add(crate::theme::slider(&mut $f, $r).text($t));
                moved |= r.changed();
                done |= r.drag_stopped() || r.lost_focus();
            }};
        }
        macro_rules! ck {
            ($ui:expr, $f:expr, $t:expr) => {{
                if crate::theme::kit::checkbox($ui, &mut $f, $t).changed() {
                    moved = true;
                    done = true;
                }
            }};
        }
        ui.label(egui::RichText::new("Liquid mode").strong().color(accent()));
        ui.horizontal(|ui| {
            for m in [Mode::Pour, Mode::Jet] {
                if crate::theme::kit::selectable_label(ui, lq.v2.mode == m, m.label())
                    .on_hover_text(if m == Mode::Pour {
                        "A ribbon along the path that sags and drips"
                    } else {
                        "A stream shot from the first path point (source) to the last (target), with impact splash"
                    })
                    .clicked()
                {
                    lq.v2.mode = m;
                    moved = true;
                    done = true;
                }
            }
            crate::theme::kit::ComboBox::from_id_salt("liq_preset").selected_text("preset…").show_ui(ui, |ui| {
                for n in liquid2::PRESETS {
                    if crate::theme::kit::selectable_label(ui, false, n).clicked() {
                        liquid2::apply_preset(&mut lq, n);
                        moved = true;
                        done = true;
                    }
                }
            });
        });
        if lq.v2.mode == Mode::Jet {
            crate::theme::note(
                ui,
                crate::theme::Tone::Gold,
                "Drag the source (green) and target (red) handles on the canvas. Time scrubber: tick Preview below.",
            );
        }
        ui.horizontal(|ui| {
            ui.label("Style");
            let cur = lq.v2.look.style;
            let col = lq.color;
            crate::theme::kit::ComboBox::from_id_salt("liq_style").width(210.0).height(330.0).selected_text(cur.label()).show_ui(
                ui,
                |ui| {
                    for st in Style::ALL {
                        let (rect, resp) = crate::theme::kit::hand_drawn(ui, vec2(230.0, 38.0), egui::Sense::click(), st.label());
                        if ui.is_rect_visible(rect) {
                            let p = ui.painter_at(rect);
                            crate::theme::look::row(&p, rect, crate::theme::look::State::row(st == cur, resp.hovered()));
                            style_swatch(&p, egui::Rect::from_min_size(rect.min + vec2(3.0, 3.0), vec2(76.0, 32.0)), st, col);
                            p.text(
                                rect.min + vec2(88.0, 19.0),
                                egui::Align2::LEFT_CENTER,
                                st.label(),
                                egui::FontId::proportional(crate::theme::text::BODY),
                                crate::theme::TEXT,
                            );
                        }
                        if resp.on_hover_text(st.hint()).clicked() {
                            liquid2::set_style(&mut lq, st);
                            moved = true;
                            done = true;
                            ui.close();
                        }
                    }
                },
            );
        });
        ui.weak(lq.v2.look.style.hint());
        sl!(ui, lq.gravity, 0.05..=6.0, "Gravity strength");
        sl!(ui, lq.v2.gravity_dir, -180.0..=180.0, "Gravity direction deg (-90 = down)");
        sl!(ui, lq.viscosity, 0.0..=1.0, "Viscosity (resists gravity)");
        sl!(ui, lq.start, 0.0..=20.0, "Start time s");
        if lq.v2.mode == Mode::Pour {
            sl!(ui, lq.v2.stretch, 0.3..=3.0, "Drip length stretch");
        }
        if lq.v2.mode == Mode::Jet {
            crate::theme::kit::Fold::new("Jet").default_open(true).show(ui, |ui| {
                let j = &mut lq.v2.jet;
                sl!(ui, j.travel, 0.1..=4.0, "Travel time s (source -> target)");
                sl!(ui, j.duration, 0.1..=12.0, "Duration s");
                ck!(ui, j.pulses, "pulses / bursts");
                if j.pulses {
                    sl!(ui, j.rate, 0.2..=8.0, "Bursts per second");
                    sl!(ui, j.burst, 0.05..=2.0, "Burst length s");
                }
                sl!(ui, j.arc_height, -400.0..=600.0, "Arc height px");
                ck!(ui, j.gravity_arc, "arc from gravity");
                sl!(ui, j.taper, 0.0..=1.0, "Taper toward the head");
                sl!(ui, j.bulb, 0.6..=2.0, "Head bulb");
                sl!(ui, j.turbulence, 0.0..=2.0, "Wobble / turbulence");
                sl!(ui, j.turb_freq, 0.2..=8.0, "Turbulence frequency");
                sl!(ui, j.breakup, 0.0..=1.0, "Break into droplets");
                sl!(ui, lq.thickness, 2.0..=160.0, "Stream thickness px");
            });
            crate::theme::kit::Fold::new("Splatter").default_open(true).show(ui, |ui| {
                let s = &mut lq.v2.splat;
                ck!(ui, s.on, "splash at the target");
                {
                    let mut c = s.count as i32;
                    let r = ui.add(crate::theme::slider(&mut c, 0..=60).text("Droplets per impact"));
                    s.count = c as u32;
                    moved |= r.changed();
                    done |= r.drag_stopped();
                }
                sl!(ui, s.spread, 10.0..=360.0, "Spread angle deg");
                sl!(ui, s.dir_offset, -180.0..=180.0, "Direction offset deg");
                sl!(ui, s.speed, 20.0..=1200.0, "Speed px/s");
                sl!(ui, s.size, 1.0..=60.0, "Droplet size px");
                sl!(ui, s.size_var, 0.0..=0.95, "Size variation");
                sl!(ui, s.life, 0.2..=4.0, "Flight time s");
                sl!(ui, s.puddle, 0.0..=500.0, "Puddle width px");
                sl!(ui, s.puddle_r, 1.0..=60.0, "Puddle thickness px");
                {
                    let mut c = s.puddle_drips as i32;
                    let r = ui.add(crate::theme::slider(&mut c, 0..=8).text("Puddle drips"));
                    s.puddle_drips = c as u32;
                    moved |= r.changed();
                    done |= r.drag_stopped();
                }
                sl!(ui, s.puddle_fade, 0.0..=8.0, "Puddle fade s (0 = stays)");
                {
                    let mut c = s.stains as i32;
                    let r = ui.add(crate::theme::slider(&mut c, 0..=30).text("Stains left behind"));
                    s.stains = c as u32;
                    moved |= r.changed();
                    done |= r.drag_stopped();
                }
                sl!(ui, s.stain_fade, 0.0..=20.0, "Stain fade s (0 = permanent)");
                sl!(ui, s.floor, -100.0..=600.0, "Landing line px past the target");
                {
                    let mut sd = s.seed as i32;
                    let r = ui.add(crate::theme::drag_value(&mut sd).range(0..=9999).prefix("splash seed "));
                    s.seed = sd as u32;
                    moved |= r.changed();
                    done |= r.lost_focus() || r.drag_stopped();
                }
                let j = &mut lq.v2.jet;
                sl!(ui, j.ambient, 0.0..=40.0, "Ambient droplets / s along the stream");
                sl!(ui, j.ambient_speed, 0.0..=400.0, "Ambient sideways speed");
            });
        }
        crate::theme::kit::Fold::new("Look").default_open(true).show(ui, |ui| {
            let st = lq.v2.look.style;
            let mut c = false;
            ui.label(egui::RichText::new("Colours").strong());
            c |= col3(ui, &mut lq.color, "Body colour");
            {
                let k = &mut lq.v2.look;
                if matches!(st, Style::Gel | Style::Water | Style::Milky | Style::Anime | Style::Ink) {
                    c |= col3(ui, &mut k.edge_col, if st == Style::Anime { "shade / rim tint" } else { "edge colour" });
                }
                if matches!(st, Style::Gel | Style::Water | Style::Milky | Style::Glow) {
                    c |= col3(ui, &mut k.sss_col, "Subsurface colour");
                }
                if st != Style::Ink || k.glow > 0.0 {
                    c |= col3(ui, &mut k.hl_col, "Highlight colour");
                }
                if matches!(st, Style::Cartoon | Style::Anime) || k.outline > 0.0 {
                    c |= col3(ui, &mut k.outline_col, "Outline colour");
                }
                c |= col3(ui, &mut k.drip_col, "Drip colour");
            }
            if c {
                moved = true;
                done = true;
            }
            ui.separator();
            ui.label(egui::RichText::new(format!("{} controls", st.label())).strong());
            {
                let k = &mut lq.v2.look;
                sl!(ui, lq.opacity, 0.05..=1.0, "Opacity");
                match st {
                    Style::Gel => {
                        sl!(ui, k.falloff, 0.0..=0.95, "Clarity (centre more transparent than rim)");
                        sl!(ui, k.sss, 0.0..=2.0, "Subsurface tint by thickness");
                        sl!(ui, k.fresnel, 0.0..=2.0, "Fresnel rim");
                        sl!(ui, k.fresnel_pow, 0.5..=8.0, "Fresnel sharpness");
                        sl!(ui, lq.gloss, 0.0..=2.0, "Specular strength");
                        sl!(ui, k.spec_pow, 4.0..=300.0, "Specular tightness");
                        sl!(ui, k.sheen, 0.0..=3.0, "Broad sheen");
                        sl!(ui, k.env, 0.0..=3.0, "Environment reflection");
                        sl!(ui, k.wrap, 0.0..=1.5, "Soft diffuse wrap");
                        sl!(ui, k.meniscus, 0.0..=1.0, "Meniscus rim");
                        sl!(ui, lq.edge_dark, 0.0..=1.0, "Edge darkening");
                        sl!(ui, k.edge_mix, 0.0..=1.0, "Gradient to edge colour");
                        sl!(ui, k.shadow, 0.0..=1.0, "Contact shadow");
                        sl!(ui, k.refract, 0.0..=40.0, "Refraction px (distorts what is below)");
                        sl!(ui, k.bulge, 0.3..=3.0, "Bulge (surface steepness)");
                    }
                    Style::Water => {
                        sl!(ui, k.falloff, 0.0..=0.95, "Clarity (centre more transparent than rim)");
                        sl!(ui, k.sss, 0.0..=2.0, "Depth tint");
                        sl!(ui, k.fresnel, 0.0..=2.0, "Fresnel rim");
                        sl!(ui, k.fresnel_pow, 0.5..=8.0, "Fresnel sharpness");
                        sl!(ui, lq.gloss, 0.0..=2.0, "Specular strength");
                        sl!(ui, k.spec_pow, 4.0..=300.0, "Specular tightness");
                        sl!(ui, k.sheen, 0.0..=3.0, "Caustic / sheen highlights");
                        sl!(ui, k.env, 0.0..=3.0, "Sky reflection");
                        sl!(ui, k.refract, 0.0..=40.0, "Refraction px");
                        sl!(ui, k.shadow, 0.0..=1.0, "Contact shadow");
                        sl!(ui, k.meniscus, 0.0..=1.0, "Meniscus rim");
                        sl!(ui, lq.edge_dark, 0.0..=1.0, "Edge darkening");
                        sl!(ui, k.edge_mix, 0.0..=1.0, "Gradient to edge colour");
                    }
                    Style::Milky => {
                        sl!(ui, k.falloff, 0.0..=0.95, "Translucency of the centre");
                        sl!(ui, k.sss, 0.0..=2.0, "Subsurface scattering");
                        sl!(ui, k.wrap, 0.0..=1.5, "Soft diffuse wrap");
                        sl!(ui, k.sheen, 0.0..=3.0, "Creamy sheen");
                        sl!(ui, lq.gloss, 0.0..=2.0, "Specular strength");
                        sl!(ui, k.spec_pow, 4.0..=300.0, "Specular tightness");
                        sl!(ui, lq.edge_dark, 0.0..=1.0, "Edge darkening");
                        sl!(ui, k.edge_mix, 0.0..=1.0, "Gradient to edge colour");
                        sl!(ui, k.shadow, 0.0..=1.0, "Contact shadow");
                        sl!(ui, k.refract, 0.0..=20.0, "Refraction px");
                    }
                    Style::Cartoon => {
                        {
                            let mut b = k.bands.round() as i32;
                            let r = ui.add(crate::theme::slider(&mut b, 2..=4).text("Shading bands"));
                            k.bands = b as f32;
                            moved |= r.changed();
                            done |= r.drag_stopped();
                        }
                        sl!(ui, k.outline, 0.0..=12.0, "Outline width px");
                        sl!(ui, k.shine, 0.3..=2.5, "Shine size");
                        sl!(ui, lq.gloss, 0.0..=1.0, "Shine strength");
                        sl!(ui, k.shadow, 0.0..=1.0, "Contact shadow");
                        sl!(ui, lq.edge_dark, 0.0..=1.0, "Edge darkening");
                    }
                    Style::Anime => {
                        sl!(ui, k.shine, 0.3..=2.5, "Specular shape size");
                        sl!(ui, lq.gloss, 0.0..=1.0, "Specular strength");
                        sl!(ui, k.edge_mix, 0.0..=1.0, "Soft gradient / shade amount");
                        sl!(ui, k.outline, 0.0..=12.0, "Outline width px");
                        sl!(ui, k.shadow, 0.0..=1.0, "Contact shadow");
                        sl!(ui, lq.edge_dark, 0.0..=1.0, "Edge darkening");
                    }
                    Style::Ink => {
                        sl!(ui, k.grain, 0.0..=1.0, "Painterly grain / dry edge");
                        sl!(ui, lq.edge_dark, 0.0..=1.0, "Edge pooling");
                        sl!(ui, lq.gloss, 0.0..=1.0, "Specular strength");
                        sl!(ui, k.spec_pow, 4.0..=300.0, "Specular tightness");
                        sl!(ui, k.shadow, 0.0..=1.0, "Contact shadow");
                        sl!(ui, k.outline, 0.0..=12.0, "Outline width px");
                    }
                    Style::Glow => {
                        sl!(ui, k.falloff, 0.0..=0.95, "Clarity (centre more transparent than rim)");
                        sl!(ui, k.sss, 0.0..=2.0, "Subsurface tint");
                        sl!(ui, lq.gloss, 0.0..=2.0, "Specular strength");
                        sl!(ui, k.spec_pow, 4.0..=300.0, "Specular tightness");
                        sl!(ui, lq.edge_dark, 0.0..=1.0, "Edge darkening");
                    }
                }
                sl!(ui, k.light_dir, -180.0..=180.0, "Light direction deg");
                sl!(ui, k.light_h, 0.1..=2.0, "Light height");
                sl!(ui, k.edge_soft, 0.3..=12.0, "Edge softness px (anti-aliasing)");
                sl!(ui, k.profile, 0.3..=3.0, "Thickness profile (flat .. pointed)");
            }
            ui.separator();
            ui.label(egui::RichText::new("Glow").strong());
            {
                let k = &mut lq.v2.look;
                let r = crate::theme::kit::switch(ui, &mut k.glow_follow, "Glow follows liquid colour", "");
                if r.changed() {
                    moved = true;
                    done = true;
                }
                crate::theme::enabled_group(ui, !k.glow_follow, "Turn off Glow follows the liquid first", |ui| {
                    if col3(ui, &mut k.glow_col, "Glow colour") {
                        moved = true;
                        done = true;
                    }
                });
                sl!(ui, k.glow, 0.0..=3.0, "Glow strength");
                sl!(ui, k.glow_radius, 2.0..=150.0, "Glow radius px");
                sl!(ui, k.glow_falloff, 0.1..=4.0, "Glow falloff (higher = tighter)");
                ui.horizontal(|ui| {
                    ui.label("Glow blend");
                    for (b, n) in [(GlowBlend::Add, "additive"), (GlowBlend::Screen, "screen")] {
                        if crate::theme::kit::selectable_label(ui, k.glow_blend == b, n).clicked() {
                            k.glow_blend = b;
                            moved = true;
                            done = true;
                        }
                    }
                });
            }
            ui.separator();
            ui.label(egui::RichText::new("Surface details").strong());
            {
                let k = &mut lq.v2.look;
                sl!(ui, k.drip_mix, 0.0..=1.0, "Drip colour mix");
                sl!(ui, k.foam, 0.0..=1.0, "Foam / bubbles");
                sl!(ui, k.streaks, 0.0..=1.0, "Streaks");
                sl!(ui, k.noise, 0.0..=1.0, "Surface variation");
                sl!(ui, k.noise_scale, 4.0..=200.0, "Variation scale px");
                let name = k.tex.and_then(|t| self.ext_ui.shared.iter().find(|x| x.id == t)).map_or("none".to_string(), |t| t.name.clone());
                ui.horizontal(|ui| {
                    ui.label("Texture overlay");
                    crate::theme::kit::ComboBox::from_id_salt("liq_tex").selected_text(name).show_ui(ui, |ui| {
                        if crate::theme::kit::selectable_label(ui, k.tex.is_none(), "none").clicked() {
                            k.tex = None;
                            moved = true;
                            done = true;
                        }
                        for t in &self.ext_ui.shared {
                            if crate::theme::kit::selectable_label(ui, k.tex == Some(t.id), &t.name).clicked() {
                                k.tex = Some(t.id);
                                if k.tex_strength <= 0.0 {
                                    k.tex_strength = 0.6;
                                }
                                moved = true;
                                done = true;
                            }
                        }
                    });
                });
                if k.tex.is_some() {
                    sl!(ui, k.tex_scale, 0.1..=6.0, "Texture scale");
                    sl!(ui, k.tex_strength, 0.0..=1.0, "Texture strength");
                }
            }
            let mut bl = self.doc.as_ref().and_then(|d| d.layer(id)).map_or(Blend::Normal, |l| l.blend);
            let b0 = bl;
            crate::theme::kit::ComboBox::from_label("layer blend").selected_text(bl.label()).show_ui(ui, |ui| {
                for b in Blend::ALL {
                    crate::theme::kit::selectable_value(ui, &mut bl, b, b.label());
                }
            });
            if bl != b0 {
                if let Some(l) = self.doc.as_mut().and_then(|d| d.layer_mut(id)) {
                    l.blend = bl;
                }
                self.dirty = true;
                self.commit();
            }
        });
        {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width().min(300.0), 110.0), egui::Sense::hover());
            let p = ui.painter_at(rect);
            p.rect_filled(rect, 3.0, crate::theme::DOCK);
            let g = liquid2::gdir(&lq);
            let gu = [g[0], -g[1]];
            let gs = 900.0 * liquid2::gfac(&lq);
            let pts: Vec<V2> = if lq.v2.mode == Mode::Jet {
                liquid2::arc_points(&lq, 32)
            } else {
                (0..=24)
                    .map(|i| {
                        let t = i as f32 * 0.05;
                        let d = 0.25 * (gs / 17.0).sqrt() * t + 0.5 * gs * t * t * 0.5;
                        [gu[0] * d, gu[1] * d]
                    })
                    .collect()
            };
            let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
            for q in &pts {
                x0 = x0.min(q[0]);
                x1 = x1.max(q[0]);
                y0 = y0.min(q[1]);
                y1 = y1.max(q[1]);
            }
            let k = ((rect.width() - 24.0) / (x1 - x0).max(1.0)).min((rect.height() - 24.0) / (y1 - y0).max(1.0));
            let m = |q: V2| pos2(rect.center().x + (q[0] - (x0 + x1) / 2.0) * k, rect.center().y - (q[1] - (y0 + y1) / 2.0) * k);
            p.add(egui::Shape::line(pts.iter().map(|q| m(*q)).collect(), Stroke::new(1.5, accent())));
            for (i, q) in pts.iter().enumerate() {
                if i % 5 == 0 {
                    p.circle_filled(m(*q), 2.5, crate::theme::TEXT);
                }
            }
            let c = rect.left_top() + vec2(18.0, 18.0);
            p.arrow(c, vec2(gu[0], -gu[1]) * 14.0, Stroke::new(1.5, crate::theme::GROUP_6));
            p.text(
                rect.left_bottom() + vec2(6.0, -4.0),
                egui::Align2::LEFT_BOTTOM,
                if lq.v2.mode == Mode::Jet {
                    "stream path (dots = source..target) · blue arrow = gravity"
                } else {
                    "drip fall (dots every 0.25 s) · blue arrow = gravity"
                },
                egui::FontId::proportional(crate::theme::text::SMALL),
                crate::theme::TEXT_MUTED,
            );
        }
        if lq != before {
            let jet_on = lq.v2.mode == Mode::Jet && before.v2.mode != Mode::Jet;
            let g = self.gpu.clone();
            if let Some(doc) = self.doc.as_mut() {
                doc.ext.liquids.insert(id, lq.clone());
                doc.relayout_liquid(&g, id, false);
            }
            if jet_on {
                self.ext_ui.liq_preview = true;
                self.ext_ui.liq_play = false;
                self.ext_ui.liq_t = lq.settled_t();
            }
            bump_rev();
            self.dirty = true;
            self.refresh_pose();
        }
        if done {
            let g = self.gpu.clone();
            if let Some(doc) = self.doc.as_mut() {
                doc.relayout_liquid(&g, id, true);
            }
            self.commit();
        }
        let _ = moved;
        ui.separator();
    }
}
