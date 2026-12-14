//! Paint's floating card and the Adjust panel.
use super::*;

impl Paint {
    pub(super) fn float_card(&mut self, ctx: &egui::Context, _cx: &mut TabCtx, doc: &mut Option<Doc>) {
        if self.dock == 0 || doc.is_none() {
            return;
        }
        let r = self.canvas_rect;
        let w = 272.0f32.min(r.width() - 16.0);
        if w < 120.0 {
            return;
        }
        let title = "Adjust";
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
                                .color(crate::theme::TEXT_SECONDARY),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if crate::theme::icon_btn(ui, "close", "Hide the Adjust card").clicked() {
                                self.dock = 0;
                            }
                        });
                    });
                    ui.add_space(2.0);
                    egui::ScrollArea::vertical().max_height((r.height() - 80.0).max(120.0)).show(ui, |ui| {
                        self.adjust_panel(ui, doc.as_mut());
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
}
