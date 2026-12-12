use super::{Doc, Paint, layers, ops};
use eframe::egui::{self, RichText};

/// Layer previews' side, as in the usual paint programs' layer lists (QA-0006).
const PREVIEW: f32 = 36.0;
const ROW_H: f32 = 40.0;
/// The layer colour's strip along a preview's left edge (QA-0081).
const TINT_STRIP: f32 = 4.0;
/// The layer colour toggle's side and its swatch inside, the size of `theme::icon_toggle`.
const TINT_BUTTON: f32 = 24.0;
const TINT_SWATCH: f32 = 12.0;

/// Layer colour on or off (QA-0081): a swatch of the layer's colour, lit like `theme::icon_toggle` while on.
fn tint_toggle(ui: &mut egui::Ui, on: &mut bool, tint: [u8; 3]) -> egui::Response {
    let tip = "Show this layer in one colour";
    let (rect, mut resp) = ui.allocate_exact_size(egui::vec2(TINT_BUTTON, TINT_BUTTON), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), *on, tip));
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let p = ui.painter();
    if *on {
        p.rect_filled(rect, 5.0, crate::theme::a(crate::theme::ACCENT, 40));
    } else if resp.hovered() {
        p.rect_filled(rect, 5.0, crate::theme::SURFACE_RAISED);
    }
    let swatch = egui::Rect::from_center_size(rect.center(), egui::vec2(TINT_SWATCH, TINT_SWATCH));
    let fill = if *on { egui::Color32::from_rgb(tint[0], tint[1], tint[2]) } else { crate::theme::TEXT_MUTED };
    p.rect_filled(swatch, 2.0, fill);
    p.rect_stroke(swatch, 2.0, egui::Stroke::new(1.0, crate::theme::BORDER), egui::StrokeKind::Inside);
    resp.on_hover_text(tip)
}

const MENU_MERGE_DOWN: u8 = 0;
const MENU_MERGE_VISIBLE: u8 = 1;
const MENU_MERGE_SELECTED: u8 = 2;

/// The right-click menu of a layer row (QA-0151). Layer folders do not exist yet (QA-0149), so "Convert to layer"
/// waits for them.
fn row_menu(resp: &egui::Response, uid: u32, k: usize, layers: usize, marked: usize, out: &mut Option<(u8, u32, usize)>) {
    resp.context_menu(|ui| {
        if ui.add_enabled_ui(k > 0, |ui| crate::theme::btn(ui, "Merge down")).inner.clicked() {
            *out = Some((MENU_MERGE_DOWN, uid, k));
            ui.close();
        }
        if ui
            .add_enabled_ui(marked > 0, |ui| crate::theme::btn(ui, "Merge selected"))
            .inner
            .on_disabled_hover_text("Ctrl+click layers to select them")
            .clicked()
        {
            *out = Some((MENU_MERGE_SELECTED, uid, k));
            ui.close();
        }
        if ui.add_enabled_ui(layers > 1, |ui| crate::theme::btn(ui, "Merge visible")).inner.clicked() {
            *out = Some((MENU_MERGE_VISIBLE, uid, k));
            ui.close();
        }
    });
}

/// The layer whose row is under height `y` while a layer is dragged; above the list is the top layer, below it the
/// bottom one.
pub(super) fn drop_slot(rows: &[(usize, egui::Rect)], y: f32) -> Option<usize> {
    let first = rows.first()?;
    let last = rows.last()?;
    if y < first.1.top() {
        return Some(first.0);
    }
    if y >= last.1.bottom() {
        return Some(last.0);
    }
    rows.iter().find(|(_, r)| y < r.bottom()).map(|(k, _)| *k)
}

impl Paint {
    pub(super) fn layer_panel(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        crate::theme::section(ui, "Layers");
        let mut changed = false;
        let mut act: Option<u8> = None;
        let mut switch = None;
        let mut menu: Option<(u8, u32, usize)> = None;
        let d_len = d.stack.list.len();
        let mut moved: Option<(usize, usize)> = None;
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
                changed |=
                    crate::theme::icon_toggle(ui, &mut l.keep_alpha, "lock", "Alpha lock: paint only where this layer already has paint")
                        .changed();
                changed |= tint_toggle(ui, &mut l.tint_on, l.tint).changed();
                if l.tint_on {
                    changed |= ui.color_edit_button_srgb(&mut l.tint).on_hover_text("This layer's colour").changed();
                }
            });
            changed |= ui.add(crate::theme::slider(&mut l.opacity, 0.0..=1.0).text("Opacity")).changed();
        }
        // The buttons under the list, as icons with their names in the tooltips.
        let bar_h = 30.0;
        let list_h = (ui.available_height() - bar_h).max(ROW_H);
        egui::ScrollArea::vertical().id_salt("paint_layer_list").max_height(list_h).auto_shrink([false, false]).show(ui, |ui| {
            let active = d.stack.active;
            let ctx = ui.ctx().clone();
            let mut rows: Vec<(usize, egui::Rect)> = vec![];
            for k in (0..d.stack.list.len()).rev() {
                let (uid, version) = {
                    let l = &d.stack.list[k];
                    let pixels = if k == active { Some(&d.buf) } else { l.buf.as_ref() };
                    (l.uid, pixels.map_or(0, |b| b.version))
                };
                let preview = self.layer_preview(&ctx, d, k, uid, version);
                let l = &mut d.stack.list[k];
                ui.push_id(l.uid, |ui| {
                    // Registered before the row's own widgets, so buttons keep their clicks and the name field its
                    // text selection; a drag anywhere else on the row picks the layer up (QA-0137).
                    let row = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), ROW_H));
                    let grab = ui.interact(row, egui::Id::unique(("paint_layer_grab", l.uid)), egui::Sense::drag());
                    if grab.drag_started() {
                        self.layer_drag = Some(l.uid);
                    }
                    if grab.hovered() || grab.dragged() {
                        ui.ctx().set_cursor_icon(if grab.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
                    }
                    rows.push((k, row));
                    ui.horizontal(|ui| {
                        ui.set_min_height(ROW_H);
                        let mut shown = l.shown;
                        let tip = if shown { "Shown: click to hide this layer" } else { "Hidden: click to show this layer" };
                        if crate::theme::icon_toggle(ui, &mut shown, "eye", tip).changed() {
                            l.shown = shown;
                            changed = true;
                        }
                        if l.clipped {
                            ui.label(RichText::new("↳").color(crate::theme::TEXT_MUTED)).on_hover_text("Clipped to the layer below");
                        }
                        let (rect, r) = ui.allocate_exact_size(egui::vec2(PREVIEW, PREVIEW), egui::Sense::click());
                        crate::ui::canvas2d::checker_with(
                            ui.painter(),
                            rect,
                            PREVIEW / 6.0,
                            crate::theme::SURFACE_RAISED,
                            crate::theme::SURFACE,
                        );
                        if let Some(t) = &preview {
                            let fit = t.size_vec2() * (PREVIEW / t.size_vec2().max_elem().max(1.0));
                            let at = egui::Rect::from_center_size(rect.center(), fit);
                            ui.painter().image(
                                t.id(),
                                at,
                                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                crate::theme::NO_TINT,
                            );
                        }
                        if l.tint_on {
                            let strip = egui::Rect::from_min_size(rect.left_top(), egui::vec2(TINT_STRIP, rect.height()));
                            ui.painter().rect_filled(strip, 0.0, egui::Color32::from_rgb(l.tint[0], l.tint[1], l.tint[2]));
                        }
                        let marked = self.layer_marks.contains(&l.uid);
                        let ring = if k == active {
                            crate::theme::ACCENT
                        } else if marked {
                            crate::theme::INFO
                        } else {
                            crate::theme::BORDER
                        };
                        ui.painter().rect_stroke(rect, 2.0, egui::Stroke::new(1.0, ring), egui::StrokeKind::Inside);
                        if r.clicked() && ui.input(|i| i.modifiers.command) {
                            if !self.layer_marks.remove(&l.uid) {
                                self.layer_marks.insert(l.uid);
                            }
                        } else if r.clicked() && k != active {
                            switch = Some(k);
                        }
                        row_menu(&r, l.uid, k, d_len, self.layer_marks.len(), &mut menu);
                        if k == active {
                            // Finite width: an infinite one made the highlighted row wider than the dock (QA-0141).
                            let name_w = (ui.available_width() - 4.0).max(40.0);
                            let name = ui.add(
                                egui::TextEdit::singleline(&mut l.name)
                                    .id(egui::Id::unique("paint_layer_name"))
                                    .desired_width(name_w),
                            );
                            row_menu(&name, l.uid, k, d_len, self.layer_marks.len(), &mut menu);
                        } else {
                            let name = ui.add(
                                egui::Button::selectable(false, l.name.as_str())
                                    .truncate()
                                    .min_size(egui::vec2((ui.available_width() - 4.0).max(40.0), 22.0)),
                            );
                            if name.clicked() {
                                switch = Some(k);
                            }
                            row_menu(&name, l.uid, k, d_len, self.layer_marks.len(), &mut menu);
                        }
                    })
                });
            }
            if let Some(uid) = self.layer_drag {
                let from = d.stack.list.iter().position(|l| l.uid == uid);
                let pointer = ctx.input(|i| i.pointer.interact_pos());
                let to = pointer.and_then(|p| drop_slot(&rows, p.y));
                if let (Some(from), Some(to)) = (from, to)
                    && from != to
                    && let Some(&(_, r)) = rows.iter().find(|(k, _)| *k == to)
                {
                    let y = if to > from { r.top() } else { r.bottom() };
                    ui.painter().hline(r.x_range(), y, egui::Stroke::new(2.0, crate::theme::ACCENT));
                }
                if let Some(p) = pointer {
                    let list = ui.clip_rect();
                    let edge = ROW_H * 0.5;
                    let push = if p.y < list.top() + edge {
                        8.0
                    } else if p.y > list.bottom() - edge {
                        -8.0
                    } else {
                        0.0
                    };
                    if push != 0.0 {
                        ui.scroll_with_delta(egui::vec2(0.0, push));
                    }
                }
                if !ctx.input(|i| i.pointer.any_down()) {
                    self.layer_drag = None;
                    if let (Some(from), Some(to)) = (from, to)
                        && from != to
                    {
                        moved = Some((from, to));
                    }
                } else {
                    ctx.request_repaint();
                }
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
        self.layer_marks.retain(|uid| d.stack.list.iter().any(|l| l.uid == *uid));
        if let Some((what, uid, k)) = menu {
            match what {
                MENU_MERGE_DOWN => {
                    switch = Some(k);
                    act = Some(2);
                }
                MENU_MERGE_VISIBLE => d.stack.merge_visible(&mut d.buf),
                _ => {
                    self.layer_marks.insert(uid);
                    let at: Vec<usize> = (0..d.stack.list.len()).filter(|k| self.layer_marks.contains(&d.stack.list[*k].uid)).collect();
                    d.stack.merge_many(&mut d.buf, &at);
                    self.layer_marks.clear();
                }
            }
            changed = true;
        }
        if let Some(k) = switch {
            self.sel = None;
            d.stack.switch(&mut d.buf, k);
            changed = true;
        }
        if let Some((from, to)) = moved {
            d.stack.move_to(&mut d.buf, from, to);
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
        let (tw, th, px) = ops::thumb(pixels.w as usize, pixels.h as usize, &pixels.px, PREVIEW as usize * 2);
        let img = egui::ColorImage::from_rgba_unmultiplied([tw, th], &px);
        let t = ctx.load_texture(format!("paint_layer_{uid}"), img, egui::TextureOptions::LINEAR);
        self.layer_thumbs.insert(uid, (version, t.clone()));
        Some(t)
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/layer_panel/tests.rs"]
mod tests;
