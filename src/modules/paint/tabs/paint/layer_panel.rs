use super::{Doc, Paint, layers};
use eframe::egui::{self, RichText};

impl Paint {
    pub(super) fn layer_panel(&mut self, ui: &mut egui::Ui, d: &mut Doc) {
        crate::theme::section(ui, "Layers");
        let mut changed = false;
        let mut act: Option<u8> = None;
        let mut switch = None;
        ui.horizontal_wrapped(|ui| {
            if crate::theme::btn(ui, "+ New").clicked() {
                act = Some(0);
            }
            if crate::theme::btn(ui, "Copy").on_hover_text("Duplicate this layer").clicked() {
                act = Some(1);
            }
            if ui
                .add_enabled(d.stack.active > 0, egui::Button::new("Merge down"))
                .on_disabled_hover_text("There is no layer below")
                .clicked()
            {
                act = Some(2);
            }
            if ui
                .add_enabled(d.stack.list.len() > 1, egui::Button::new(crate::theme::danger("Delete")))
                .on_disabled_hover_text("The last one has to stay")
                .clicked()
            {
                act = Some(3);
            }
            if ui
                .add_enabled(d.stack.active + 1 < d.stack.list.len(), egui::Button::new("Up"))
                .on_disabled_hover_text("Already at the top")
                .clicked()
            {
                act = Some(4);
            }
            if ui.add_enabled(d.stack.active > 0, egui::Button::new("Down")).on_disabled_hover_text("Already at the bottom").clicked() {
                act = Some(5);
            }
        });
        if d.stack.removed.is_some() && crate::theme::btn(ui, "Bring back the last removed layer").clicked() {
            act = Some(6);
        }
        if d.stack.list.len() > 1 && crate::theme::delete_here(ui) {
            act = Some(3);
        }
        {
            let l = &mut d.stack.list[d.stack.active];
            egui::ComboBox::from_id_salt("paint_layer_mode")
                .width(150.0)
                .selected_text(layers::MODES[l.mode as usize % layers::MODES.len()])
                .show_ui(ui, |ui| {
                    for (k, name) in layers::MODES.iter().enumerate() {
                        changed |= ui.selectable_value(&mut l.mode, k as u8, *name).changed();
                    }
                });
            changed |= ui.add(crate::theme::slider(&mut l.opacity, 0.0..=1.0).text("Opacity")).changed();
            changed |= ui
                .checkbox(&mut l.clipped, "Clip to the layer below")
                .on_hover_text("This layer only shows where the one below has paint")
                .changed();
            ui.checkbox(&mut l.keep_alpha, "Lock see-through parts").on_hover_text("The smooth brush only repaints what is already there");
        }
        ui.separator();
        egui::ScrollArea::vertical().id_salt("paint_layer_list").auto_shrink([false, false]).show(ui, |ui| {
            let active = d.stack.active;
            for (k, l) in d.stack.list.iter_mut().enumerate().rev() {
                ui.push_id(l.uid, |ui| {
                    ui.horizontal(|ui| {
                        changed |= ui.checkbox(&mut l.shown, "").on_hover_text("Shown").changed();
                        if l.clipped {
                            ui.label(RichText::new("↳").color(crate::theme::TEXT_MUTED));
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
}
