//! The Edit menu of Paint's top bar: the clipboard and the selection, where painting apps keep them (QA review F2,
//! F3). It only calls what Paint already has; the keys (Ctrl+C, Ctrl+X, Ctrl+V, Delete, Ctrl+A, Ctrl+D, Esc, Ctrl+T,
//! Ctrl+Shift+C) work too.
use super::{Doc, Paint};
use eframe::egui;

impl Paint {
    /// The Edit menu; `d` is the canvas that is open.
    pub(super) fn edit_menu(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        let selected = self.sel.is_some();
        let can_paste = self.clip.is_some();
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
            if crate::theme::enabled_group(ui, can_paste, "Copy an area first (Ctrl+C)", |ui| {
                crate::theme::menu_item(ui, "Paste").on_hover_text("Put the copied area into this canvas (Ctrl+V)")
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
            if crate::theme::menu_item(ui, "Copy canvas to clipboard  Ctrl+Shift+C")
                .on_hover_text(
                    "Copy the picture as all visible layers show it (only the selected area if there is one), to paste in another program",
                )
                .clicked()
            {
                self.copy_canvas(d);
                ui.close();
            }
            if crate::theme::menu_item(ui, "Transform  Ctrl+T")
                .on_hover_text("Select what is on this layer (or keep the selection) and show Turn, Wide and Tall in Tool properties")
                .clicked()
            {
                self.start_transform(d);
                ui.close();
            }
            ui.separator();
            if crate::theme::menu_item(ui, "Select all").on_hover_text("Select the whole canvas (Ctrl+A)").clicked() {
                self.sel = Some(d.buf.full());
                ui.close();
            }
            if crate::theme::enabled_group(ui, selected, "Nothing is selected", |ui| {
                crate::theme::menu_item(ui, "Deselect").on_hover_text("Drop the selection (Ctrl+D or Esc)")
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
