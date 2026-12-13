//! Paint's Tool properties dock (QA-0027): the active tool's settings in a docked panel on the right, in place of the
//! options row that ran along the top of the canvas. The settings are the same ones the row had, moved here.

use super::{Doc, Dpat, MAX_BRUSH, Paint, TOOLS, Tool, actions};
use eframe::egui;

/// A word and then its control, the control at the right edge.
fn field(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).color(crate::theme::TEXT_SECONDARY));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add);
    });
}

/// A percentage field over a 0..1 value.
fn percent(ui: &mut egui::Ui, label: &str, tip: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>) {
    field(ui, label, |ui| {
        let mut p = *value * 100.0;
        if ui.add(crate::theme::drag_value(&mut p).range(range).speed(0.5).max_decimals(0).suffix(" %")).on_hover_text(tip).changed() {
            *value = p / 100.0;
        }
    });
}

impl Paint {
    /// The smooth eraser's panel edits its own brush: that brush is swapped in for the panel's run, then put back.
    fn eraser_brush_panel(&mut self, ui: &mut egui::Ui) -> bool {
        std::mem::swap(&mut self.opts.brush, &mut self.opts.eraser_brush);
        let reset = self.brush_properties(ui, true);
        std::mem::swap(&mut self.opts.brush, &mut self.opts.eraser_brush);
        reset
    }

    pub(super) fn tool_panel(&mut self, ui: &mut egui::Ui, doc: &mut Option<Doc>) {
        let t = self.tool;
        crate::theme::section(ui, TOOLS.iter().find(|x| x.0 == t).map_or("", |x| x.1));
        let ends = (self.paint_colour(1), self.paint_colour(2));
        let mut reset = false;
        if matches!(t, Tool::Eraser | Tool::Line | Tool::Rect | Tool::Ellipse) {
            crate::forge_ui::toggle(ui, &mut self.opts.smooth, "Smooth edges", "Anti-aliased edges. Off gives hard pixels");
        }
        if t == Tool::Brush || (t == Tool::Eraser && self.opts.smooth) {
            reset = if t == Tool::Eraser { self.eraser_brush_panel(ui) } else { self.brush_properties(ui, false) };
        } else if matches!(t, Tool::Pencil | Tool::Eraser | Tool::Dither | Tool::Spray | Tool::Line | Tool::Rect | Tool::Ellipse) {
            field(ui, "Size", |ui| {
                ui.add(crate::theme::drag_value(self.tool_size_mut()).range(1..=MAX_BRUSH).suffix(" px")).on_hover_text(&format!(
                    "{} and {} change it",
                    actions::keys(&actions::SMALLER),
                    actions::keys(&actions::BIGGER)
                ));
            });
            let round = if t == Tool::Eraser { &mut self.opts.eraser_round } else { &mut self.opts.round };
            crate::theme::segmented(ui, round, &[(false, "Square", "Square tip"), (true, "Round", "Round tip")]);
        }
        if matches!(t, Tool::Rect | Tool::Ellipse) {
            crate::forge_ui::toggle(ui, &mut self.opts.fill_shape, "Filled", "");
        }
        if matches!(t, Tool::Fill | Tool::Wand) {
            field(ui, "Tolerance", |ui| {
                ui.add(crate::theme::drag_value(&mut self.opts.tol).range(0.0..=100.0).speed(0.5).suffix(" %"));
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
                ui.add(crate::theme::slider(&mut self.opts.density, 0.0..=1.0).step_by(0.0625).text("Density"));
            }
        }
        if t == Tool::Spray {
            ui.add(crate::theme::slider(&mut self.opts.spray, 0.02..=1.0).text("Density"));
        }
        if t == Tool::Gradient {
            crate::forge_ui::toggle(ui, &mut self.opts.gdither, "Ordered dither", "");
            super::gradient::panel(ui, &mut self.opts.gmode, ends.0, ends.1);
        }
        if matches!(t, Tool::Smudge | Tool::Blur) {
            field(ui, "Size", |ui| {
                ui.add(crate::theme::drag_value(&mut self.opts.smear_size).range(2.0..=500.0).speed(0.4).max_decimals(0).suffix(" px"));
            });
            percent(ui, "Strength", "How much each stroke drags or softens", &mut self.opts.smear_strength, 1.0..=100.0);
        }
        if t == Tool::Text {
            ui.add(egui::TextEdit::singleline(&mut self.words).hint_text("Words").desired_width(f32::INFINITY));
            ui.add(crate::theme::slider(&mut self.word_size, 6.0..=256.0).logarithmic(true).text("Size"));
        }
        if matches!(t, Tool::Select | Tool::Lasso | Tool::Wand)
            && let Some(d) = doc.as_mut()
        {
            self.xform_buttons(ui, d);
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
        // Only the tools that paint get the mirror, wrap and pen force rows (fix 6 of the Paint gap review).
        let picks = matches!(t, Tool::Pick | Tool::Move | Tool::Select | Tool::Lasso | Tool::Wand);
        let draws = !picks && !matches!(t, Tool::Text | Tool::Fill | Tool::Gradient | Tool::Smudge | Tool::Blur);
        let pressed =
            matches!(t, Tool::Brush | Tool::Pencil | Tool::Eraser | Tool::Dither | Tool::Spray | Tool::Line | Tool::Rect | Tool::Ellipse);
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            let o = &mut self.opts;
            let mut items: Vec<(&mut bool, &str, &str, &str)> = Vec::new();
            if draws {
                items.push((&mut o.sym_x, "mirror", "Mirror X", "Draw the same on the other half"));
                items.push((&mut o.sym_y, "mirror", "Mirror Y", "Draw the same upside down"));
                items.push((&mut o.wrap, "loop", "Wrap", "Strokes that leave one edge come back on the other, for tiling patterns"));
            }
            if pressed {
                items.push((
                    &mut self.pen_pressure,
                    "pen",
                    "Pen force",
                    "Use the pen's pressure. Off, every brush draws as if pressed fully",
                ));
            }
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
