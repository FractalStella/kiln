//! Paint's floating card and the Adjust and Animate panels.
use super::*;

impl Paint {
    pub(super) fn float_card(&mut self, ctx: &egui::Context, cx: &mut TabCtx, doc: &mut Option<Doc>) {
        if self.dock == 0 || doc.is_none() {
            return;
        }
        let r = self.canvas_rect;
        let w = 272.0f32.min(r.width() - 16.0);
        if w < 120.0 {
            return;
        }
        let title = if self.dock == 1 { "Adjust" } else { "Animate" };
        egui::Area::new(egui::Id::unique("paint_float_card"))
            .order(egui::Order::Middle)
            .fixed_pos(pos2(r.right() - w - 8.0, r.top() + 8.0))
            .show(ctx, |ui| {
                crate::theme::card().outer_margin(egui::Margin::ZERO).show(ui, |ui| {
                    ui.set_width(w - 20.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(title)
                                .font(egui::FontId::new(crate::theme::text::BODY, crate::theme::semibold()))
                                .color(crate::theme::TEXT),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if crate::theme::quiet_button(ui, "Close", "Hide this card").clicked() {
                                self.dock = 0;
                            }
                        });
                    });
                    ui.add_space(2.0);
                    egui::ScrollArea::vertical().max_height((r.height() - 80.0).max(120.0)).show(ui, |ui| {
                        if self.dock == 1 {
                            self.adjust_panel(ui, doc.as_mut());
                        } else {
                            self.anim_panel(ui, cx, doc.as_ref());
                        }
                    });
                });
            });
    }

    pub(super) fn adjust_panel(&mut self, ui: &mut egui::Ui, doc: Option<&mut Doc>) {
        use crate::theme::{GROUP_2, GROUP_4, GROUP_5, GROUP_6, GROUP_7, GROUP_8};
        let band = |ui: &mut egui::Ui, key: &str, title: &str, icon: &str, col: egui::Color32| {
            crate::forge_ui::fold_band(ui, ui.make_persistent_id(("paint_adjust", key)), title, icon, col, "group")
        };
        let Some(d) = doc else { return };
        if band(ui, "colour", "Colour", "blend", GROUP_2) {
            for (i, (l, icon, tip, lo, hi, suffix)) in [
                ("Hue", "sparkle", "Turn every colour round the wheel", -180.0, 180.0, "°"),
                ("Saturation", "fog", "How vivid the colours are", -100.0, 100.0, ""),
                ("Brightness", "light", "Lighter or darker", -100.0, 100.0, ""),
                ("Contrast", "mask", "Pull light and dark apart", -100.0, 100.0, ""),
            ]
            .into_iter()
            .enumerate()
            {
                ui.add(crate::theme::BarSlider::new(&mut self.adj[i], lo..=hi, l).icon(icon, GROUP_2).suffix(suffix)).on_hover_text(tip);
            }
            let w = ((ui.available_width() - ui.spacing().item_spacing.x) / 2.0).floor();
            ui.horizontal(|ui| {
                if crate::theme::btn_icon_wide(ui, "check", GROUP_4, "Apply", w)
                    .on_hover_text("Bake the preview into the picture")
                    .clicked()
                {
                    self.apply_adj(d);
                }
                if crate::theme::btn_icon_wide(ui, "undo", GROUP_2, "Reset", w).on_hover_text("Put the sliders back to zero").clicked() {
                    self.adj = [0.0; 4];
                }
            });
        }
        let pal = self.palette.clone();
        let (qc, lv, na, off, sb) = (self.quant_cols, self.levels, self.noise_amt, self.off_xy, self.seam_blend);
        let (bpx, sam) = (self.blur_px, self.sharp_amt / 100.0);
        let seed = (self.start.elapsed().as_micros() & 0xffff_ffff) as u32;
        macro_rules! b {
            ($ui:expr, $icon:expr, $col:expr, $l:expr, $tip:expr, $w:expr, $whole:expr, $f:expr) => {
                if $crate::theme::btn_icon_wide($ui, $icon, $col, $l, $w).on_hover_text($tip).clicked() {
                    self.filter(d, $whole, $f);
                }
            };
        }
        let half = |ui: &egui::Ui| ((ui.available_width() - ui.spacing().item_spacing.x) / 2.0).floor();
        if band(ui, "filters", "Filters", "filter", GROUP_6) {
            let w = half(ui);
            ui.horizontal(|ui| {
                b!(ui, "invert", GROUP_6, "Invert", "Swap every colour for its opposite", w, false, |mut i| {
                    ops::invert(&mut i);
                    i
                });
                b!(ui, "fog", GROUP_6, "Blur", "Soften the picture by the radius below", w, false, move |mut i| {
                    ops::blur(&mut i, bpx);
                    i
                });
                b!(ui, "nib", GROUP_6, "Sharpen", "Make edges crisper (unsharp mask: radius and amount below)", w, false, move |mut i| {
                    ops::sharpen(&mut i, bpx, sam);
                    i
                });
            });
            ui.add(crate::theme::BarSlider::new(&mut self.blur_px, 0.5..=50.0, "Radius").icon("fog", GROUP_6).suffix(" px"))
                .on_hover_text("How far Blur and Sharpen reach");
            ui.add(crate::theme::BarSlider::new(&mut self.sharp_amt, 0.0..=500.0, "Amount").icon("nib", GROUP_6).suffix(" %"))
                .on_hover_text("How hard Sharpen pulls edges apart");
            ui.horizontal(|ui| {
                b!(ui, "grid", GROUP_6, "PSX 15-bit", "Cut colours to 5 bits per channel, like a PlayStation", w, false, |mut i| {
                    ops::psx15(&mut i);
                    i
                });
            });
            ui.horizontal(|ui| {
                b!(ui, "sparkle", GROUP_6, "Add noise", "Sprinkle grain over the picture (amount at right)", w, false, move |mut i| {
                    ops::add_noise(&mut i, na, seed);
                    i
                });
                ui.add_sized([w, 24.0], crate::theme::drag_value(&mut self.noise_amt).range(0.0..=100.0).suffix(" % noise"));
            });
        }
        if band(ui, "palette", "Colours", "paint", GROUP_7) {
            let w = half(ui);
            let full = ui.available_width();
            ui.horizontal(|ui| {
                ui.add_sized([w, 24.0], crate::theme::drag_value(&mut self.quant_cols).range(2..=256).suffix(" colours"));
                b!(ui, "paint", GROUP_7, "Quantize", "Reduce the picture to this many colours", w, false, move |mut i| {
                    ops::quantize_median(&mut i, qc as usize);
                    i
                });
            });
            b!(ui, "assets", GROUP_7, "Snap to palette", "Move every colour to the nearest palette colour", full, false, move |mut i| {
                ops::quantize_palette(&mut i, &pal);
                i
            });
            ui.add_sized([full, 24.0], crate::theme::drag_value(&mut self.levels).range(2..=16).suffix(" levels"));
            ui.horizontal(|ui| {
                b!(ui, "grid", GROUP_7, "Dither", "Ordered dither with this many levels", w, false, move |mut i| {
                    ops::ordered_dither(&mut i, lv);
                    i
                });
                b!(ui, "layers", GROUP_7, "Poster", "Posterize to this many levels", w, false, move |mut i| {
                    ops::posterize(&mut i, lv);
                    i
                });
            });
        }
        if band(ui, "turn", "Flip and turn", "rotate", GROUP_5) {
            let w = half(ui);
            ui.horizontal(|ui| {
                b!(ui, "mirror", GROUP_5, "Flip H", "Mirror left to right", w, false, |mut i| {
                    ops::flip_h(&mut i);
                    i
                });
                b!(ui, "mirror", GROUP_5, "Flip V", "Mirror top to bottom", w, false, |i| ops::flip_v(&i));
            });
            let full = ui.available_width();
            b!(ui, "rotate", GROUP_5, "Rotate 90", "Turn the whole picture a quarter", full, true, |i| ops::rot90(&i));
        }
        if band(ui, "tiling", "Tiling", "patterns", GROUP_8) {
            let w = half(ui);
            let full = ui.available_width();
            let (ox, oy) = (off[0], off[1]);
            ui.horizontal(|ui| {
                ui.add_sized([w, 24.0], crate::theme::drag_value(&mut self.off_xy[0]).prefix("X "));
                ui.add_sized([w, 24.0], crate::theme::drag_value(&mut self.off_xy[1]).prefix("Y "));
            });
            ui.horizontal(|ui| {
                b!(ui, "move", GROUP_8, "Offset", "Slide and wrap round", w, true, move |i| ops::offset_wrap(&i, ox, oy));
                b!(ui, "move", GROUP_8, "Half", "Slide by half, to see seams", w, true, |i| ops::offset_wrap(&i, i.w >> 1, i.h >> 1));
            });
            ui.add_sized([full, 24.0], crate::theme::drag_value(&mut self.seam_blend).range(0.02..=0.5).speed(0.01).prefix("Blend "));
            b!(ui, "patterns", GROUP_8, "Make seamless", "Blend edges so it tiles", full, true, move |i| ops::make_seamless(&i, sb));
        }
        crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Adjust ops act on the selection if one exists.");
    }

    pub(super) fn anim_panel(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx, doc: Option<&Doc>) {
        let Some(d) = doc else {
            ui.weak("No canvas selected.");
            return;
        };
        ui.spacing_mut().slider_width = (ui.available_width() - 130.0).max(60.0);
        let mut qa = self.anims.get(&d.id).cloned().unwrap_or_default();
        let before = qa.clone();
        crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Pick an effect. It plays here and is saved with the project.");
        let side = ui.available_width().min(220.0);
        let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
        let ppp = ui.ctx().pixels_per_point();
        let v = qa.eval(self.start.elapsed().as_secs_f64());
        let (cols, rows) = qa.grid();
        let (a, sc) = (v.rotate as f64 * std::f64::consts::TAU, v.scale.max(1e-4));
        let (cs, sn) = ((a.cos() as f32) / sc, (a.sin() as f32) / sc);
        let u = U {
            canvas_origin: [0.0; 2],
            zoom: 1.0,
            ppp,
            tex_size: [d.buf.w as f32, d.buf.h as f32],
            flags: if self.srgb_target { canvas::F_SRGB } else { 0 },
            mode: 1,
            adj: [0.0; 4],
            sel: [0.0; 4],
            m: [cs, -sn, sn, cs],
            p0: [v.off_x, v.off_y, v.bright, v.alpha],
            p1: [v.glow, v.frame, cols as f32, rows as f32],
            glow_col: [1.0, 0.812, 0.416, 1.0],
            area: [rect.min.x * ppp, rect.min.y * ppp, rect.width() * ppp, rect.height() * ppp],
            reps: [2.0, 0.0, 0.0, 0.0],
            turn: [1.0, 0.0, 0.0, 0.0],
        };
        ui.painter().add(egui_wgpu::Callback::new_paint_callback(rect, DrawCb { slot: 1, u, view: d.gpu.view.clone() }));
        ui.painter().rect_stroke(rect, 0.0, EStroke::new(1.0, crate::theme::BORDER), egui::StrokeKind::Outside);
        if qa.kind != Kind::None {
            ui.ctx().request_repaint();
        }
        ui.horizontal_wrapped(|ui| {
            for (k, name, desc) in anim::KINDS {
                if ui.selectable_label(qa.kind == k, name).on_hover_text(desc).clicked() {
                    qa.kind = k;
                }
            }
        });
        ui.weak(anim::KINDS.iter().find(|k| k.0 == qa.kind).map_or("", |k| k.2));
        let k = qa.kind;
        if k != Kind::None && k != Kind::Flipbook {
            ui.add(crate::theme::slider(&mut qa.speed, 0.1..=4.0).text("speed"));
        }
        if matches!(k, Kind::Water | Kind::Pulse | Kind::Flicker | Kind::Blink | Kind::Breathe) {
            ui.add(crate::theme::slider(&mut qa.strength, 0.05..=1.0).text("strength"));
        }
        if k == Kind::Scroll {
            ui.horizontal_wrapped(|ui| {
                ui.label("direction");
                egui::Grid::new("dirpad").spacing([2.0, 2.0]).show(ui, |ui| {
                    for (n, (dx, dy, ch)) in [
                        (-1, -1, "NW"),
                        (0, -1, "N"),
                        (1, -1, "NE"),
                        (-1, 0, "W"),
                        (0, 0, "."),
                        (1, 0, "E"),
                        (-1, 1, "SW"),
                        (0, 1, "S"),
                        (1, 1, "SE"),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        if ui.add_sized([28.0, 20.0], egui::Button::new(ch).selected(qa.dir_x == dx && qa.dir_y == dy)).clicked()
                            && (dx != 0 || dy != 0)
                        {
                            qa.dir_x = dx;
                            qa.dir_y = dy;
                        }
                        if n % 3 == 2 {
                            ui.end_row();
                        }
                    }
                });
            });
        }
        if k == Kind::Spin {
            ui.horizontal_wrapped(|ui| {
                ui.label("turn");
                if ui.selectable_label(qa.spin >= 0, "clockwise").clicked() {
                    qa.spin = 1;
                }
                if ui.selectable_label(qa.spin < 0, "counter").clicked() {
                    qa.spin = -1;
                }
            });
        }
        if k == Kind::Flipbook {
            ui.horizontal_wrapped(|ui| {
                ui.add(crate::theme::drag_value(&mut qa.cols).range(1..=16).prefix("cols "));
                ui.add(crate::theme::drag_value(&mut qa.rows).range(1..=16).prefix("rows "));
                ui.add(crate::theme::drag_value(&mut qa.fps).range(0.5..=60.0).prefix("fps "));
            });
            crate::forge_ui::callout(
                ui,
                crate::forge_ui::Tone::Teal,
                "Draw frames left to right, top to bottom on one sheet, then match columns x rows.",
            );
        }
        if qa != before {
            if qa.kind == Kind::None {
                self.anims.remove(&d.id);
            } else {
                self.anims.insert(d.id, qa.clone());
            }
        }
        let name = cx.shared.texture(d.id).map_or(String::new(), |t| t.name.clone());
        if qa.kind != Kind::None {
            ui.label(format!("Applied to \"{name}\"."));
        }
        if qa.kind != Kind::None
            && crate::theme::btn(ui, "Open in Anim nodes").on_hover_text("Keep building this animation as a node graph").clicked()
        {
            if let Some(g) = qa.graph_json() {
                mailbox::post("nodes", "graph", serde_json::json!({"texture": d.id, "graph": g}).to_string());
                request_tab("nodes");
            }
        }
        if qa.kind != Kind::None
            && crate::theme::btn(ui, "Copy node-graph JSON").on_hover_text("Same graph format as the Anim nodes tab").clicked()
        {
            if let Some(g) = qa.graph_json() {
                ui.ctx().copy_text(g.to_string());
            }
        }
    }
}
