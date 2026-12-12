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

fn setting(v: &crate::gfx::brush::settings::Vals, id: &str) -> f32 {
    v.num(id)
}

/// A brush setting kept in percent (0 to 100), shown as a percentage field.
fn percent_of(
    ui: &mut egui::Ui,
    v: &mut crate::gfx::brush::settings::Vals,
    id: &str,
    label: &str,
    tip: &str,
    range: std::ops::RangeInclusive<f32>,
) {
    let mut p = v.num(id) / 100.0;
    let before = p;
    percent(ui, label, tip, &mut p, range);
    if p != before {
        v.set(id, p * 100.0);
    }
}

impl Paint {
    pub(super) fn tool_panel(&mut self, ui: &mut egui::Ui, doc: &mut Option<Doc>) {
        let t = self.tool;
        crate::theme::section(ui, TOOLS.iter().find(|x| x.0 == t).map_or("", |x| x.1));
        let ends = (self.paint_colour(1), self.paint_colour(2));
        let brush_changed = self.brush_original(&self.opts.brush.uuid).is_some_and(|b| b != self.opts.brush);
        let mut reset = false;
        let o = &mut self.opts;
        if matches!(t, Tool::Eraser | Tool::Line | Tool::Rect | Tool::Ellipse) {
            crate::forge_ui::toggle(ui, &mut o.smooth, "Smooth edges", "Anti-aliased edges. Off gives hard pixels");
        }
        if t == Tool::Brush || (t == Tool::Eraser && o.smooth) {
            let b = &mut o.brush.vals;
            // Picking a brush is in the docked Brushes panel (QA-0008); this holds the current brush's main settings.
            // Its other settings (tip picture, grain, dual tip, spray, colour jitter...) are edited in the Brushes
            // module, which shares the brush library.
            let size = setting(b, "size");
            field(ui, "Size", |ui| {
                let mut v = size;
                if ui
                    .add(crate::theme::drag_value(&mut v).range(1.0..=500.0).speed(0.4).max_decimals(1).suffix(" px"))
                    .on_hover_text(&format!("{} and {} change it", actions::keys(&actions::SMALLER), actions::keys(&actions::BIGGER)))
                    .changed()
                {
                    b.set("size", v);
                }
            });
            if t == Tool::Brush {
                percent_of(ui, b, "roundness", "Round", "100 % is a round tip; lower is a flat, calligraphy tip", 5.0..=100.0);
                if setting(b, "roundness") < 99.9 {
                    let mut angle = setting(b, "angle");
                    field(ui, "Angle", |ui| {
                        if ui
                            .add(crate::theme::drag_value(&mut angle).range(-90.0..=90.0).speed(0.5).max_decimals(0).suffix("°"))
                            .on_hover_text("The flat tip's angle")
                            .changed()
                        {
                            b.set("angle", angle);
                        }
                    });
                }
            }
            percent_of(ui, b, "hardness", "Hard", "How crisp the edge is", 0.0..=100.0);
            percent_of(ui, b, "opacity", "Opacity", "The darkest one stroke can get (number keys)", 1.0..=100.0);
            percent_of(ui, b, "flow", "Flow", "How fast colour builds up", 1.0..=100.0);
            percent_of(ui, b, "stabilize", "Steady", "Smooths out a shaky hand", 0.0..=95.0);
            crate::theme::section(ui, "Pen pressure");
            if t == Tool::Brush {
                super::pressure_panel::rows(ui, b);
            } else {
                super::pressure_panel::rows_for(ui, b, &["size_dyn", "opacity_dyn"]);
            }
            if t == Tool::Brush
                && crate::theme::icon_text_button(
                    ui,
                    "gear",
                    "Brush settings",
                    self.brush_pop.is_some(),
                    "Every setting Paint uses, by category, in a small window (Open in Brushes there for the rest)",
                )
                .clicked()
            {
                self.brush_pop = if self.brush_pop.is_some() { None } else { Some("Brush") };
            }
            if t == Tool::Brush
                && brush_changed
                && crate::theme::icon_text_button(
                    ui,
                    "undo",
                    "Reset brush",
                    false,
                    "Put this brush's settings back to how the brush is saved (each brush keeps its own changes until then)",
                )
                .clicked()
            {
                reset = true;
            }
            let b = &mut o.brush.vals;
            if t == Tool::Brush {
                // The same choice as the Brushes module's "Paint draws it like", shown with the apps' badges.
                let app = b.pick("paint_app").min(3);
                field(ui, "Draws like", |ui| {
                    use crate::gfx::brush::settings::{APPS, paint_app_index};
                    // Right to left, so the badges read in the Brushes module's order.
                    for &(bit, name) in APPS.iter().rev() {
                        let k = paint_app_index(bit);
                        let tip = if k == 0 {
                            "Paint's own rules: flow builds up to the opacity".to_string()
                        } else {
                            format!("Paint this brush the way {name} does")
                        };
                        if crate::gfx::brush::badge::pick(ui, bit, app == k, 22.0).on_hover_text(format!("{name}: {tip}")).clicked() {
                            b.set("paint_app", k as f32);
                        }
                    }
                });
            }
        } else if matches!(t, Tool::Pencil | Tool::Eraser | Tool::Dither | Tool::Spray | Tool::Line | Tool::Rect | Tool::Ellipse) {
            field(ui, "Size", |ui| {
                ui.add(crate::theme::drag_value(&mut o.size).range(1..=MAX_BRUSH).suffix(" px")).on_hover_text(&format!(
                    "{} and {} change it",
                    actions::keys(&actions::SMALLER),
                    actions::keys(&actions::BIGGER)
                ));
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
            super::gradient::panel(ui, &mut o.gmode, ends.0, ends.1);
        }
        if matches!(t, Tool::Smudge | Tool::Blur) {
            field(ui, "Size", |ui| {
                ui.add(crate::theme::drag_value(&mut o.smear_size).range(2.0..=500.0).speed(0.4).max_decimals(0).suffix(" px"));
            });
            percent(ui, "Strength", "How much each stroke drags or softens", &mut o.smear_strength, 1.0..=100.0);
        }
        if t == Tool::Text {
            ui.add(egui::TextEdit::singleline(&mut self.words).hint_text("Words").desired_width(f32::INFINITY));
            ui.add(crate::theme::slider(&mut self.word_size, 6.0..=256.0).logarithmic(true).text("Size"));
        }
        if matches!(t, Tool::Select | Tool::Lasso | Tool::Wand)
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
        crate::forge_ui::toggle(ui, &mut self.opts.sym_x, "Mirror X", "Draw the same on the other half");
        crate::forge_ui::toggle(ui, &mut self.opts.sym_y, "Mirror Y", "Draw the same upside down");
        crate::forge_ui::toggle(ui, &mut self.opts.wrap, "Wrap", "Strokes that leave one edge come back on the other, for tiling patterns");
        crate::forge_ui::toggle(
            ui,
            &mut self.pen_pressure,
            "Pen pressure",
            "Use the pen's force. Off, every brush draws as if pressed fully",
        );
        if reset {
            self.reset_brush();
        }
    }
}
