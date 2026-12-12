use super::{Doc, LayerRows, Paint, layers, ops};
use eframe::egui::{self, RichText};

/// The space between a layer preview and its row's edges.
const ROW_PAD: f32 = 4.0;

impl Paint {
    pub(super) fn layer_panel(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        let side = self.layer_rows.side();
        let row_h = side + ROW_PAD;
        let mut changed = false;
        let mut act: Option<u8> = None;
        let mut switch = None;
        if d.stack.list.len() > 1 && crate::theme::delete_here(ui) {
            act = Some(3);
        }
        {
            let l = &mut d.stack.list[d.stack.active];
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("paint_layer_mode")
                    .width(120.0)
                    .selected_text(layers::MODES[l.mode as usize % layers::MODES.len()])
                    .show_ui(ui, |ui| {
                        for (k, name) in layers::MODES.iter().enumerate() {
                            changed |= ui.selectable_value(&mut l.mode, k as u8, *name).changed();
                        }
                    })
                    .response
                    .on_hover_text("Blend mode: how this layer mixes with the ones below");
                changed |= crate::theme::icon_toggle(
                    ui,
                    &mut l.clipped,
                    "clip",
                    "Clip to the layer below: only shows where the one below has paint",
                )
                .changed();
                crate::theme::icon_toggle(
                    ui,
                    &mut l.keep_alpha,
                    "lock",
                    "Lock see-through parts: the smooth brush only repaints what is already there",
                );
            });
            changed |= ui.add(crate::theme::slider(&mut l.opacity, 0.0..=1.0).text("Opacity")).changed();
        }
        // The buttons under the list, as icons with their names in the tooltips.
        let bar_h = 30.0;
        let list_h = (ui.available_height() - bar_h).max(row_h);
        egui::ScrollArea::vertical().id_salt("paint_layer_list").max_height(list_h).auto_shrink([false, false]).show(ui, |ui| {
            let active = d.stack.active;
            let ctx = ui.ctx().clone();
            for k in (0..d.stack.list.len()).rev() {
                let (uid, version) = {
                    let l = &d.stack.list[k];
                    let pixels = if k == active { Some(&d.buf) } else { l.buf.as_ref() };
                    (l.uid, pixels.map_or(0, |b| b.version))
                };
                let preview = self.layer_preview(&ctx, d, k, uid, version);
                let l = &mut d.stack.list[k];
                ui.push_id(l.uid, |ui| {
                    ui.horizontal(|ui| {
                        ui.set_min_height(row_h);
                        let mut shown = l.shown;
                        let tip = if shown { "Shown: click to hide this layer" } else { "Hidden: click to show this layer" };
                        if crate::theme::icon_toggle(ui, &mut shown, "eye", tip).changed() {
                            l.shown = shown;
                            changed = true;
                        }
                        if l.clipped {
                            ui.label(RichText::new("↳").color(crate::theme::TEXT_MUTED)).on_hover_text("Clipped to the layer below");
                        }
                        let (rect, r) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::click());
                        crate::ui::canvas2d::checker_with(
                            ui.painter(),
                            rect,
                            side / 6.0,
                            crate::theme::SURFACE_RAISED,
                            crate::theme::SURFACE,
                        );
                        if let Some(t) = &preview {
                            let fit = t.size_vec2() * (side / t.size_vec2().max_elem().max(1.0));
                            let at = egui::Rect::from_center_size(rect.center(), fit);
                            ui.painter().image(
                                t.id(),
                                at,
                                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                crate::theme::NO_TINT,
                            );
                        }
                        let ring = if k == active { crate::theme::ACCENT } else { crate::theme::BORDER };
                        ui.painter().rect_stroke(rect, 2.0, egui::Stroke::new(1.0, ring), egui::StrokeKind::Inside);
                        if r.clicked() && k != active {
                            switch = Some(k);
                        }
                        if k == active {
                            ui.add(
                                egui::TextEdit::singleline(&mut l.name)
                                    .id(egui::Id::unique("paint_layer_name"))
                                    .desired_width(f32::INFINITY),
                            );
                        } else if ui
                            .add(
                                egui::Button::selectable(false, l.name.as_str())
                                    .truncate()
                                    .min_size(egui::vec2((ui.available_width() - 4.0).max(40.0), 22.0)),
                            )
                            .clicked()
                        {
                            switch = Some(k);
                        }
                    })
                });
            }
        });
        ui.horizontal(|ui| {
            let (n, at) = (d.stack.list.len(), d.stack.active);
            if crate::theme::icon_btn(ui, "plus", "New layer").clicked() {
                act = Some(0);
            }
            if crate::theme::icon_btn(ui, "duplicate", "Duplicate this layer").clicked() {
                act = Some(1);
            }
            if crate::theme::icon_btn_if(
                ui,
                at > 0,
                "merge",
                if at > 0 { "Merge down into the layer below" } else { "Merge down: there is no layer below" },
            )
            .clicked()
            {
                act = Some(2);
            }
            if crate::theme::icon_btn_if(
                ui,
                at + 1 < n,
                "up",
                if at + 1 < n { "Move this layer up" } else { "Move up: already at the top" },
            )
            .clicked()
            {
                act = Some(4);
            }
            if crate::theme::icon_btn_if(
                ui,
                at > 0,
                "down",
                if at > 0 { "Move this layer down" } else { "Move down: already at the bottom" },
            )
            .clicked()
            {
                act = Some(5);
            }
            if d.stack.removed.is_some() && crate::theme::icon_btn(ui, "undo", "Bring back the last removed layer").clicked() {
                act = Some(6);
            }
            ui.separator();
            if crate::theme::icon_btn_if(
                ui,
                n > 1,
                "delete",
                if n > 1 { "Delete this layer (Delete)" } else { "Delete: the last layer has to stay" },
            )
            .clicked()
            {
                act = Some(3);
            }
        });
        let before = d.stack.list.len();
        if let Some(k) = switch {
            self.sel = None;
            d.stack.switch(&mut d.buf, k);
            changed = true;
        }
        match act {
            Some(0) => d.stack.add(&mut d.buf, None, None),
            Some(1) => d.stack.duplicate(&mut d.buf),
            Some(2) => d.stack.merge_down(&mut d.buf),
            Some(3) => d.stack.remove(&mut d.buf),
            Some(4) => d.stack.shift(&mut d.buf, true),
            Some(5) => d.stack.shift(&mut d.buf, false),
            Some(6) => d.stack.restore(&mut d.buf),
            _ => {}
        }
        if changed || act.is_some() || d.stack.list.len() != before {
            d.buf.dirty = Some(d.buf.full());
            d.buf.version += 1;
            Self::mark_changed(d);
        }
    }

    /// The layer's preview, remade when its pixels change (the version counts every stroke).
    fn layer_preview(&mut self, ctx: &egui::Context, d: &Doc, k: usize, uid: u32, version: u64) -> Option<egui::TextureHandle> {
        if let Some((v, t)) = self.layer_thumbs.get(&uid)
            && *v == version
        {
            return Some(t.clone());
        }
        let pixels = if k == d.stack.active { Some(&d.buf) } else { d.stack.list[k].buf.as_ref() }?;
        let (tw, th, px) = ops::thumb(pixels.w as usize, pixels.h as usize, &pixels.px, LayerRows::Large.side() as usize * 2);
        let img = egui::ColorImage::from_rgba_unmultiplied([tw, th], &px);
        let t = ctx.load_texture(format!("paint_layer_{uid}"), img, egui::TextureOptions::LINEAR);
        self.layer_thumbs.insert(uid, (version, t.clone()));
        Some(t)
    }
}

impl Paint {
    /// The Layers dock's settings (QA-0125): the size of the layer previews, as in the usual paint programs.
    pub(super) fn layer_settings(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Preview size").color(crate::theme::TEXT_SECONDARY));
        ui.horizontal(|ui| {
            for (size, icon, name) in [
                (LayerRows::Small, "rows_compact", "Small"),
                (LayerRows::Medium, "rows", "Medium"),
                (LayerRows::Large, "rows_large", "Large"),
            ] {
                let tip = format!("{name} layer previews");
                if crate::theme::icon_text_button(ui, icon, name, self.layer_rows == size, &tip).clicked() {
                    self.layer_rows = size;
                }
            }
        });
    }
}
