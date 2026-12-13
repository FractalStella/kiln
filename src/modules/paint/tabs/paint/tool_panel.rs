//! Paint's Tool properties dock (QA-0027): the active tool's settings in a docked panel on the right, in place of the
//! options row that ran along the top of the canvas. The settings are the same ones the row had, moved here.

use super::{Doc, Dpat, MAX_BRUSH, Paint, TOOLS, Tool, actions};
use crate::theme::BarSlider;
use eframe::egui;

/// A word and then its control, the control at the right edge.
/// `field` with a small icon before the word (Hard UI rule: icons over plain text).
fn field_icon(ui: &mut egui::Ui, icon: &str, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
        crate::theme::glyph(ui.painter(), icon, rect.center(), crate::theme::TEXT_SECONDARY);
        ui.label(egui::RichText::new(label).color(crate::theme::TEXT_SECONDARY));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add);
    });
}
fn field(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).color(crate::theme::TEXT_SECONDARY));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add);
    });
}

impl Paint {
    pub(super) fn tool_panel(&mut self, ui: &mut egui::Ui, doc: &mut Option<Doc>) {
        let t = self.tool;
        crate::theme::section(ui, TOOLS.iter().find(|x| x.0 == t).map_or("", |x| x.1));
        let ends = (self.paint_colour(1), self.paint_colour(2));
        let mut reset = false;
        if matches!(t, Tool::Eraser | Tool::Line | Tool::Rect | Tool::Ellipse) {
            crate::forge_ui::toggle(ui, &mut self.opts.smooth, "Smooth edges", "Anti-aliased edges. Off gives hard pixels");
        }
        if t == Tool::Brush || (t == Tool::Eraser && self.opts.smooth) {
            reset = self.brush_properties(ui, t == Tool::Eraser);
        } else if matches!(t, Tool::Pencil | Tool::Eraser | Tool::Dither | Tool::Spray | Tool::Line | Tool::Rect | Tool::Ellipse) {
            field(ui, "Size", |ui| {
                ui.add(crate::theme::drag_value(&mut self.opts.size).range(1..=MAX_BRUSH).suffix(" px")).on_hover_text(&format!(
                    "{} and {} change it",
                    actions::keys(&actions::SMALLER),
                    actions::keys(&actions::BIGGER)
                ));
            });
            crate::theme::segmented(ui, &mut self.opts.round, &[(false, "Square", "Square tip"), (true, "Round", "Round tip")]);
        }
        if matches!(t, Tool::Rect | Tool::Ellipse) {
            crate::forge_ui::toggle(ui, &mut self.opts.fill_shape, "Filled", "");
        }
        if matches!(t, Tool::Fill | Tool::Wand) {
            field(ui, "Tolerance", |ui| {
                ui.add(crate::theme::drag_value(&mut self.opts.tol).range(0.0..=100.0).speed(0.5).suffix(" %"));
            });
        }
        if t == Tool::Fill {
            let on = self.opts.fill_all;
            if crate::theme::icon_text_button(ui, "layers", "Fill across all layers", on, "Lines on other layers stop the fill").clicked() {
                self.opts.fill_all = !on;
            }
            field_icon(ui, "merge", "Close line gaps", |ui| {
                ui.add(crate::theme::drag_value(&mut self.opts.fill_gap).range(0..=super::fill::MAX_REACH).suffix(" px"))
                    .on_hover_text("The widest opening in the lines the fill does not leak through");
            });
            field_icon(ui, "plus", "Expand fill", |ui| {
                ui.add(crate::theme::drag_value(&mut self.opts.fill_grow).range(0..=super::fill::MAX_REACH).suffix(" px"))
                    .on_hover_text("Spreads the fill this far past its area, so it tucks under the lines");
            });
        }
        if t == Tool::Dither {
            egui::ComboBox::from_id_salt("dpat")
                .selected_text(match self.opts.dpat {
                    Dpat::Checker => "Checker",
                    Dpat::Bayer => "Bayer 4x4",
                    Dpat::HLines => "Scanlines",
                    Dpat::VLines => "Columns",
                })
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.opts.dpat, Dpat::Checker, "Checker");
                    ui.selectable_value(&mut self.opts.dpat, Dpat::Bayer, "Bayer 4x4 (density)");
                    ui.selectable_value(&mut self.opts.dpat, Dpat::HLines, "Scanlines");
                    ui.selectable_value(&mut self.opts.dpat, Dpat::VLines, "Columns");
                });
            if self.opts.dpat == Dpat::Bayer {
                crate::theme::percent_slider(ui, "Density", &mut self.opts.density, 0.0..=1.0);
            }
        }
        if t == Tool::Spray {
            crate::theme::percent_slider(ui, "Density", &mut self.opts.spray, 0.02..=1.0);
        }
        if t == Tool::Gradient {
            crate::forge_ui::toggle(ui, &mut self.opts.gdither, "Ordered dither", "");
            super::gradient::panel(ui, &mut self.opts.gmode, ends.0, ends.1);
        }
        if t == Tool::Text {
            ui.add(egui::TextEdit::singleline(&mut self.words).hint_text("Words").desired_width(f32::INFINITY));
            ui.add(BarSlider::new(&mut self.word_size, 6.0..=256.0, "Size").suffix(" px").logarithmic());
        }
        if matches!(t, Tool::Select | Tool::Lasso | Tool::Wand)
            && self.xform.is_none()
            && let Some(d) = doc.as_mut()
        {
            field(ui, "Turn", |ui| {
                ui.add(crate::theme::drag_value(&mut self.turn).range(-180.0..=180.0).suffix("°"));
            });
            field(ui, "Wide", |ui| {
                ui.add(crate::theme::drag_value(&mut self.grow[0]).range(-800.0..=800.0).suffix("%"));
            });
            field(ui, "Tall", |ui| {
                ui.add(crate::theme::drag_value(&mut self.grow[1]).range(-800.0..=800.0).suffix("%"));
            });
            let changed = self.turn != 0.0 || self.grow != [100.0, 100.0];
            let apply = ui.add_enabled(changed && self.sel.is_some(), egui::Button::new("Transform"));
            if apply.on_disabled_hover_text("Select something, then change a number").clicked() {
                self.transform_selection(d);
            }
        }
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            let o = &mut self.opts;
            let items: [(&mut bool, &str, &str, &str); 4] = [
                (&mut o.sym_x, "mirror", "Mirror X", "Draw the same on the other half"),
                (&mut o.sym_y, "mirror", "Mirror Y", "Draw the same upside down"),
                (&mut o.wrap, "loop", "Wrap", "Strokes that leave one edge come back on the other, for tiling patterns"),
                (&mut self.pen_pressure, "pen", "Pen force", "Use the pen's pressure. Off, every brush draws as if pressed fully"),
            ];
            for (on, icon, label, tip) in items {
                if crate::theme::icon_text_button(ui, icon, label, *on, tip).clicked() {
                    *on = !*on;
                }
            }
            // The current layer's colour (QA-0081 in the Layers dock); this switches it on or off (QA-0150).
            if let Some(d) = doc.as_mut() {
                let on = d.stack.list[d.stack.active].tint_on;
                if crate::theme::icon_text_button(
                    ui,
                    "layers",
                    "Layer colour",
                    on,
                    "Show the current layer in its colour (set the colour in the Layers dock)",
                )
                .clicked()
                {
                    d.stack.list[d.stack.active].tint_on = !on;
                    d.buf.dirty = Some(d.buf.full());
                    d.buf.version += 1;
                    Self::mark_changed(d);
                }
            }
        });
        if reset {
            self.reset_brush();
        }
    }
}
