//! Paint's Tool properties dock (QA-0027): the active tool's settings in a docked panel on the right, in place of the
//! options row that ran along the top of the canvas. The settings are the same ones the row had, moved here.

use super::{Doc, Dpat, MAX_BRUSH, Paint, TOOLS, Tool};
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
    pub(super) fn tool_panel(&mut self, ui: &mut egui::Ui, doc: &mut Option<Doc>) {
        let t = self.tool;
        crate::theme::section(ui, TOOLS.iter().find(|x| x.0 == t).map_or("", |x| x.1));
        let o = &mut self.opts;
        if matches!(t, Tool::Eraser | Tool::Line | Tool::Rect | Tool::Ellipse) {
            crate::forge_ui::toggle(ui, &mut o.smooth, "Smooth edges", "Anti-aliased edges. Off gives hard pixels");
        }
        if t == Tool::Brush || (t == Tool::Eraser && o.smooth) {
            let b = &mut o.brush;
            // Picking a brush is in the docked Brushes panel (QA-0008); this holds the current brush's settings.
            field(ui, "Size", |ui| {
                ui.add(crate::theme::drag_value(&mut b.size).range(1.0..=500.0).speed(0.4).max_decimals(1).suffix(" px"))
                    .on_hover_text("[ and ] change it");
            });
            if t == Tool::Brush {
                percent(ui, "Round", "100 % is a round tip; lower is a flat, calligraphy tip", &mut b.roundness, 5.0..=100.0);
                if b.roundness < 0.999 {
                    field(ui, "Angle", |ui| {
                        ui.add(crate::theme::drag_value(&mut b.angle).range(-90.0..=90.0).speed(0.5).max_decimals(0).suffix("°"))
                            .on_hover_text("The flat tip's angle");
                    });
                }
            }
            percent(ui, "Hard", "How crisp the edge is", &mut b.hardness, 0.0..=100.0);
            percent(ui, "Opacity", "The darkest one stroke can get (number keys)", &mut b.opacity, 1.0..=100.0);
            percent(ui, "Flow", "How fast colour builds up", &mut b.flow, 1.0..=100.0);
            percent(ui, "Steady", "Smooths out a shaky hand", &mut b.steady, 0.0..=95.0);
            crate::forge_ui::toggle(ui, &mut b.pressure_size, "Pressure changes size", "");
            crate::forge_ui::toggle(ui, &mut b.pressure_opacity, "Pressure changes strength", "");
        } else if matches!(t, Tool::Pencil | Tool::Eraser | Tool::Dither | Tool::Spray | Tool::Line | Tool::Rect | Tool::Ellipse) {
            field(ui, "Size", |ui| {
                ui.add(crate::theme::drag_value(&mut o.size).range(1..=MAX_BRUSH).suffix(" px")).on_hover_text("[ and ] change it");
            });
            crate::theme::segmented(ui, &mut o.round, &[(false, "Square", "Square tip"), (true, "Round", "Round tip")]);
        }
        if matches!(t, Tool::Rect | Tool::Ellipse) {
            crate::forge_ui::toggle(ui, &mut o.fill_shape, "Filled", "");
        }
        if matches!(t, Tool::Fill | Tool::Wand) {
            field(ui, "Tolerance", |ui| {
                ui.add(crate::theme::drag_value(&mut o.tol).range(0.0..=100.0).speed(0.5).suffix(" %"));
            });
        }
        if t == Tool::Dither {
            egui::ComboBox::from_id_salt("dpat")
                .selected_text(match o.dpat {
                    Dpat::Checker => "Checker",
                    Dpat::Bayer => "Bayer 4x4",
                    Dpat::HLines => "Scanlines",
                    Dpat::VLines => "Columns",
                })
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut o.dpat, Dpat::Checker, "Checker");
                    ui.selectable_value(&mut o.dpat, Dpat::Bayer, "Bayer 4x4 (density)");
                    ui.selectable_value(&mut o.dpat, Dpat::HLines, "Scanlines");
                    ui.selectable_value(&mut o.dpat, Dpat::VLines, "Columns");
                });
            if o.dpat == Dpat::Bayer {
                ui.add(crate::theme::slider(&mut o.density, 0.0..=1.0).step_by(0.0625).text("Density"));
            }
        }
        if t == Tool::Spray {
            ui.add(crate::theme::slider(&mut o.spray, 0.02..=1.0).text("Density"));
        }
        if t == Tool::Gradient {
            crate::forge_ui::toggle(ui, &mut o.gdither, "Ordered dither", "");
            crate::forge_ui::toggle(
                ui,
                &mut o.gfade,
                "Fade out",
                "Fade the brush colour out to clear instead of to the second colour, so the drawing under it shows through",
            );
        }
        if matches!(t, Tool::Smudge | Tool::Blur) {
            field(ui, "Size", |ui| {
                ui.add(crate::theme::drag_value(&mut o.smear_size).range(2.0..=500.0).speed(0.4).max_decimals(0).suffix(" px"));
            });
            percent(ui, "Strength", "", &mut o.smear_strength, 1.0..=100.0);
        }
        if t == Tool::Text {
            ui.add(egui::TextEdit::singleline(&mut self.words).hint_text("Words").desired_width(f32::INFINITY));
            ui.add(crate::theme::slider(&mut self.word_size, 6.0..=256.0).logarithmic(true).text("Size"));
        }
        if matches!(t, Tool::Select | Tool::Lasso | Tool::Wand)
            && let Some(d) = doc.as_mut()
        {
            ui.horizontal_wrapped(|ui| {
                if crate::theme::btn(ui, "Copy").on_hover_text("Ctrl+C").clicked() {
                    self.copy_sel(d);
                }
                if crate::theme::btn(ui, "Cut").on_hover_text("Ctrl+X").clicked() {
                    self.copy_sel(d);
                    self.clear_sel(d);
                }
                if crate::theme::btn(ui, "Paste").on_hover_text("Ctrl+V").clicked() {
                    self.paste(d);
                }
                if crate::theme::btn_any(ui, crate::theme::danger("Clear")).on_hover_text("Delete").clicked() {
                    self.clear_sel(d);
                }
                if crate::theme::btn(ui, "All").on_hover_text("Select all (Ctrl+A)").clicked() {
                    self.sel = Some(d.buf.full());
                }
                if crate::theme::btn(ui, "None").on_hover_text("Deselect (Ctrl+D or Esc)").clicked() {
                    self.deselect();
                }
            });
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
        crate::forge_ui::toggle(ui, &mut self.opts.sym_x, "Mirror X", "Draw the same on the other half");
        crate::forge_ui::toggle(ui, &mut self.opts.sym_y, "Mirror Y", "Draw the same upside down");
        crate::forge_ui::toggle(ui, &mut self.opts.wrap, "Wrap", "Strokes that leave one edge come back on the other, for tiling patterns");
        crate::forge_ui::toggle(
            ui,
            &mut self.pen_pressure,
            "Pen pressure",
            "Brush size follows touch/pen force when the windowing system reports it",
        );
    }
}
