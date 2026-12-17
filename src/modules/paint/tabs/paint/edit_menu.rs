//! The Edit menu of Paint's top bar: the clipboard and the selection, where painting apps keep them (QA review F2,
//! F3). It only calls what Paint already has; their keys work too (the ones in
//! `actions.rs`, which the user can change).
use super::{Doc, Paint, actions, lasso};
use crate::theme::{GROUP_4, GROUP_5, GROUP_6};
use eframe::egui;

/// How close (per channel, 0 to 255) a pixel's colour must be to the main colour for Colour range.
const COLOUR_RANGE_FUZZ: u8 = 40;

impl Paint {
    /// The Edit menu; `d` is the canvas that is open.
    pub(super) fn edit_menu(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        let selected = self.sel.is_some();
        crate::theme::menu_text(ui, "Edit", |ui| {
            let none = "Select an area first";
            if crate::theme::enabled_group(ui, selected, none, |ui| {
                crate::theme::menu_item(ui, "Copy selection").on_hover_text("Copy the selected area (Ctrl+C)")
            })
            .inner
            .clicked()
            {
                self.copy_sel(d);
                ui.close();
            }
            if crate::theme::enabled_group(ui, selected, none, |ui| {
                crate::theme::menu_item(ui, "Cut selection").on_hover_text("Copy the selected area, then clear it (Ctrl+X)")
            })
            .inner
            .clicked()
            {
                self.copy_sel(d);
                self.clear_sel(d);
                ui.close();
            }
            if crate::theme::menu_item(ui, "Paste")
                .on_hover_text("Paste a copied area or a picture from the clipboard as a new layer (Ctrl+V)")
                .clicked()
            {
                self.paste(d);
                ui.close();
            }
            if crate::theme::enabled_group(ui, selected, none, |ui| {
                crate::theme::menu_item(ui, "Erase selected area").on_hover_text("Make the selected area transparent (Delete)")
            })
            .inner
            .clicked()
            {
                self.clear_sel(d);
                ui.close();
            }
            if crate::theme::menu_item(ui, &actions::menu_label(&actions::COPY_CANVAS))
                .on_hover_text("Copy all visible layers, or the selection, to paste elsewhere")
                .clicked()
            {
                self.copy_canvas(d);
                ui.close();
            }
            if crate::theme::menu_item(ui, &actions::menu_label(&actions::TRANSFORM))
                .on_hover_text("Put handles on the selection (or this layer's drawing) to move, resize and turn it")
                .clicked()
            {
                self.start_transform(d);
                ui.close();
            }
        });
    }

    /// The menu bar's Select menu: select all, deselect, invert, pick by pixels or colour, grow, shrink, fill, crop.
    pub(super) fn select_menu(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        let selected = self.sel.is_some();
        crate::theme::menu_text(ui, "Select", |ui| {
            let none = "Select an area first";
            if crate::theme::menu_item(ui, "Select all").on_hover_text(&actions::tip(&actions::SELECT_ALL)).clicked() {
                self.sel = Some(d.buf.full());
                ui.close();
            }
            if crate::theme::enabled_group(ui, selected, "Nothing is selected", |ui| {
                crate::theme::menu_item(ui, "Deselect").on_hover_text(&format!("{} or Esc", actions::tip(&actions::DESELECT)))
            })
            .inner
            .clicked()
            {
                self.deselect();
                ui.close();
            }
            ui.separator();
            if crate::theme::enabled_group(ui, selected, none, |ui| {
                crate::theme::menu_item_icon(ui, "hole", GROUP_6, "Invert selection").on_hover_text("Select what is not selected now")
            })
            .inner
            .clicked()
            {
                self.sel_invert(d);
                ui.close();
            }
            if crate::theme::menu_item_icon(ui, "select", GROUP_6, "Select layer pixels")
                .on_hover_text("Select the drawn part of the layer, as soft as its opacity")
                .clicked()
            {
                let px = d.stack.pixels(d.stack.active, &d.buf);
                let shape = lasso::Shape::from_alpha(&px.px, px.w, px.h);
                self.reshape(shape);
                ui.close();
            }
            if crate::theme::menu_item_icon(ui, "mask", GROUP_6, "Colour range")
                .on_hover_text("Select pixels close to the main colour")
                .clicked()
            {
                let px = d.stack.pixels(d.stack.active, &d.buf);
                let near = lasso::Shape::from_colour(&px.px, px.w, px.h, self.paint_colour(1), COLOUR_RANGE_FUZZ);
                let shape = match self.base_shape() {
                    Some(old) if self.sel_mode != lasso::SelMode::Replace => {
                        near.and_then(|n| lasso::Shape::combine(&old, &n, self.sel_mode))
                    }
                    _ => near,
                };
                self.reshape(shape);
                ui.close();
            }
            ui.separator();
            if crate::theme::enabled_group(ui, selected, none, |ui| {
                crate::theme::menu_item_icon(ui, "grow", GROUP_6, "Grow")
                    .on_hover_text("Make the selection bigger by the Grow / shrink amount")
            })
            .inner
            .clicked()
            {
                self.sel_resize(d, self.resize_by);
                ui.close();
            }
            if crate::theme::enabled_group(ui, selected, none, |ui| {
                crate::theme::menu_item_icon(ui, "fit", GROUP_6, "Shrink")
                    .on_hover_text("Make the selection smaller by the Grow / shrink amount")
            })
            .inner
            .clicked()
            {
                self.sel_resize(d, -self.resize_by);
                ui.close();
            }
            if crate::theme::enabled_group(ui, selected, none, |ui| {
                crate::theme::menu_item_icon(ui, "liquid", GROUP_6, "Feather")
                    .on_hover_text("Soften the selection's edge by the Feather amount")
            })
            .inner
            .clicked()
            {
                self.sel_feather(d);
                ui.close();
            }
            if crate::theme::enabled_group(ui, selected, none, |ui| {
                crate::theme::menu_item_icon(ui, "outline", GROUP_6, "Border").on_hover_text("Select a band inside the selection's edge")
            })
            .inner
            .clicked()
            {
                let band = self.sel_band(d, self.resize_by);
                self.reshape(band);
                ui.close();
            }
            ui.separator();
            if crate::theme::enabled_group(ui, selected, none, |ui| {
                crate::theme::menu_item_icon(ui, "bucket", GROUP_4, "Fill selection")
                    .on_hover_text("Paint the selection with the main colour")
            })
            .inner
            .clicked()
            {
                self.fill_selection(d);
                ui.close();
            }
            if crate::theme::enabled_group(ui, selected, none, |ui| {
                crate::theme::menu_item_icon(ui, "outline", GROUP_4, "Stroke selection")
                    .on_hover_text("Paint the selection's border with the main colour")
            })
            .inner
            .clicked()
            {
                self.stroke_selection(d);
                ui.close();
            }
            ui.separator();
            if crate::theme::enabled_group(ui, selected, none, |ui| {
                crate::theme::menu_item_icon(ui, "fit", GROUP_5, "Crop to selection")
                    .on_hover_text("Cut the canvas down to the selection's bounds, on every layer")
            })
            .inner
            .clicked()
            {
                self.crop_to_selection(d);
                ui.close();
            }
        });
    }

    /// Crops every layer and the picture to the selection's bounds, as Resize's crop does (not one undo step).
    fn crop_to_selection(&mut self, d: &mut Doc) {
        let Some(sel) = self.sel.map(|s| s.clip(d.buf.w, d.buf.h)).filter(|s| !s.is_empty()) else { return };
        for b in d.stack.stored_bufs() {
            let out = b.crop(sel);
            b.replace_all(out.w, out.h, out.d);
        }
        let out = d.buf.crop(sel);
        d.buf.replace_all(out.w, out.h, out.d);
        d.stack.reframe((1.0, 1.0), (-sel.x, -sel.y));
        d.stack.wrote();
        self.deselect();
        self.fit_pending = true;
        Self::mark_changed(d);
    }
}
