//! Paint's part of the Edit menu: the clipboard and the selection, where painting apps keep them (QA review F2,
//! F3). It only calls what Paint already has; their keys work too (the ones in
//! `actions.rs`, which the user can change).
use super::{Doc, Paint, actions, lasso};
use eframe::egui;

/// Why the menus that change pixels are off.
pub(super) const ADJUSTING: &str = "Apply or cancel the open adjustment first";

impl Paint {
    /// An open adjustment holds the layer: the rows wait, as the menus that change pixels do.
    pub(super) fn shell_edit_items(&mut self, ui: &mut egui::Ui) {
        self.with_doc(|p, doc| {
            if let Some(d) = doc.as_mut() {
                let free = p.live.is_none();
                crate::theme::enabled_group(ui, free, ADJUSTING, |ui| p.edit_rows(ui, d));
            }
        });
    }

    /// Paint's rows in Edit (`Tab::edit_items`); `d` is the canvas that is open.
    fn edit_rows(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        let selected = self.pick.sel.is_some();
        ui.separator();
        let none = "Select an area first";
        if crate::ui::menu::item(ui, "copy", "Copy").on_hover_text("Copy the selection, or the whole layer (Ctrl+C)").clicked() {
            self.copy_or_layer(d);
            ui.close();
        }
        if crate::theme::enabled_group(ui, selected, none, |ui| {
            crate::ui::menu::item(ui, "cut", "Cut selection").on_hover_text("Copy the selected area, then clear it (Ctrl+X)")
        })
        .inner
        .clicked()
        {
            self.copy_sel(d);
            self.clear_sel(d);
            ui.close();
        }
        if crate::ui::menu::item(ui, "paste", "Paste")
            .on_hover_text("Paste a copied area or a picture from the clipboard as a new layer (Ctrl+V)")
            .clicked()
        {
            self.paste(d);
            ui.close();
        }
        if crate::theme::enabled_group(ui, selected, none, |ui| {
            crate::ui::menu::item(ui, "eraser", "Erase selected area")
                .on_hover_text(actions::with_keys("Make the selected area transparent", &actions::ERASE))
        })
        .inner
        .clicked()
        {
            self.clear_sel(d);
            ui.close();
        }
        if crate::theme::enabled_group(ui, selected, none, |ui| {
            crate::ui::menu::item(ui, "brush", "Use selection as brush tip").on_hover_text("Make the selection the tip of the brush in use")
        })
        .inner
        .clicked()
        {
            self.tip_from_selection(d);
            ui.close();
        }
        if crate::ui::menu::item(ui, "", &actions::menu_label(&actions::COPY_CANVAS))
            .on_hover_text("Copy all visible layers, or the selection, to paste elsewhere")
            .clicked()
        {
            self.copy_canvas(d);
            ui.close();
        }
        if crate::ui::menu::item(ui, "", &actions::menu_label(&actions::TRANSFORM))
            .on_hover_text("Put handles on the selection (or this layer's drawing) to move, resize and turn it")
            .clicked()
        {
            self.start_transform(d);
            ui.close();
        }
    }

    /// The selected area as the tip of the brush in use (shaped by the selection, so a lasso gives a lasso-shaped tip).
    fn tip_from_selection(&mut self, d: &Doc) {
        let Some(area) = self.pick.sel else { return };
        let piece = lasso::crop(&d.buf, area, self.active_shape().as_ref());
        let mask = crate::gfx::brush::tips::Mask::from_rgba(piece.w.max(0) as usize, piece.h.max(0) as usize, &piece.d);
        match mask {
            Some(m) => {
                let tool = self.tool;
                crate::gfx::brush::tipfiles::use_as_tip(self.kit.brush_for_mut(tool), &[m]);
                self.note("The selection is now the brush tip");
            }
            None => self.note("Nothing to use as a tip"),
        }
    }

    /// The menu bar's Select menu: select all, deselect, invert, pick by pixels or colour, grow, shrink, fill, crop.
    pub(super) fn select_menu(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        let selected = self.pick.sel.is_some();
        crate::ui::menu::named(ui, "select", "Select", |ui| {
            let none = "Select an area first";
            if crate::ui::menu::item(ui, "select_all", "Select all").on_hover_text(&actions::tip(&actions::SELECT_ALL)).clicked() {
                self.select_all(d);
                ui.close();
            }
            if crate::theme::enabled_group(ui, selected, "Nothing is selected", |ui| {
                crate::ui::menu::item(ui, "deselect", "Deselect")
                    .on_hover_text(actions::with_keys_or_esc("Clear the selection", &actions::DESELECT))
            })
            .inner
            .clicked()
            {
                self.deselect();
                ui.close();
            }
            ui.separator();
            if crate::theme::enabled_group(ui, selected, none, |ui| {
                crate::ui::menu::item(ui, "invert", "Invert selection").on_hover_text("Select what is not selected now")
            })
            .inner
            .clicked()
            {
                self.sel_invert(d);
                ui.close();
            }
            let drawn = d.stack.list[d.stack.active].has_pixels();
            if crate::theme::enabled_group(ui, drawn, "This layer has no pixels of its own", |ui| {
                crate::ui::menu::item(ui, "select", "Select layer pixels")
                    .on_hover_text("Select the drawn part of the layer, as soft as its opacity")
            })
            .inner
            .clicked()
            {
                let px = d.stack.pixels(d.stack.active, &d.buf);
                let shape = lasso::Shape::from_alpha(&px.px, px.w, px.h);
                self.reshape(shape);
                ui.close();
            }
            ui.separator();
            if crate::theme::enabled_group(ui, selected, none, |ui| {
                crate::ui::menu::item(ui, "grow", "Grow").on_hover_text("Make the selection bigger by the Grow / shrink amount")
            })
            .inner
            .clicked()
            {
                self.sel_resize(d, self.pick.resize_by);
                ui.close();
            }
            if crate::theme::enabled_group(ui, selected, none, |ui| {
                crate::ui::menu::item(ui, "shrink", "Shrink").on_hover_text("Make the selection smaller by the Grow / shrink amount")
            })
            .inner
            .clicked()
            {
                self.sel_resize(d, -self.pick.resize_by);
                ui.close();
            }
            if crate::theme::enabled_group(ui, selected, none, |ui| {
                crate::ui::menu::item(ui, "liquid", "Feather").on_hover_text("Soften the selection's edge by the Feather amount")
            })
            .inner
            .clicked()
            {
                self.sel_feather(d);
                ui.close();
            }
            if crate::theme::enabled_group(ui, selected, none, |ui| {
                crate::ui::menu::item(ui, "outline", "Border").on_hover_text("Select a band inside the selection's edge")
            })
            .inner
            .clicked()
            {
                let band = self.sel_band(d, self.pick.resize_by);
                self.reshape(band);
                ui.close();
            }
            ui.separator();
            if crate::theme::enabled_group(ui, selected, none, |ui| {
                crate::ui::menu::item(ui, "bucket", &actions::menu_label(&actions::FILL))
                    .on_hover_text("Paint the selection with the main colour")
            })
            .inner
            .clicked()
            {
                self.fill_selection(d);
                ui.close();
            }
            if crate::theme::enabled_group(ui, selected, none, |ui| {
                crate::ui::menu::item(ui, "outline", "Stroke selection").on_hover_text("Paint the selection's border with the main colour")
            })
            .inner
            .clicked()
            {
                self.stroke_selection(d);
                ui.close();
            }
            ui.separator();
            if crate::theme::enabled_group(ui, selected, none, |ui| {
                crate::ui::menu::item(ui, "crop", "Crop to selection")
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

    /// Crops every layer, mask and the picture to the selection's bounds, as one undo step.
    fn crop_to_selection(&mut self, d: &mut Doc) {
        if let Some(sel) = self.pick.sel {
            self.crop_to(d, sel, "Crop to selection");
        }
    }
}
