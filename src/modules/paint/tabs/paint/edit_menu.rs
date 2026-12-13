//! The Edit menu of Paint's top bar: the clipboard and the selection, where painting apps keep them (QA review F2,
//! F3). It only calls what Paint already has; their keys work too (the ones in
//! `actions.rs`, which the user can change).
use super::{Doc, Paint, actions};
use eframe::egui;

impl Paint {
    /// The Edit menu; `d` is the canvas that is open.
    pub(super) fn edit_menu(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        let selected = self.sel.is_some();
        let can_paste = true;
        ui.menu_button("Edit", |ui| {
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
            if crate::theme::enabled_group(ui, can_paste, "Nothing to paste", |ui| {
                crate::theme::menu_item(ui, "Paste")
                    .on_hover_text("Paste a copied area or a picture from the clipboard as a new layer (Ctrl+V)")
            })
            .inner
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
            ui.separator();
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
        });
    }
}
