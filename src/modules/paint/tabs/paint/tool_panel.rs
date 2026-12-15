//! Paint's Tool properties dock (QA-0027): the active tool's settings in a docked panel on the right, in place of the
//! options row that ran along the top of the canvas. The settings are the same ones the row had, moved here.

use super::{Doc, Dpat, Paint, TOOLS, Tool, actions};
use eframe::egui;

/// `field` with a small icon before the word (Hard UI rule: icons over plain text).
fn field_icon(ui: &mut egui::Ui, icon: &str, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
        crate::theme::glyph(ui.painter(), icon, rect.center(), crate::theme::TEXT_SECONDARY);
        ui.label(egui::RichText::new(label).color(crate::theme::TEXT_SECONDARY));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add);
    });
}
/// A word and then its control, the control at the right edge.
pub(super) fn field(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).color(crate::theme::TEXT_SECONDARY));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add);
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
            let cap = self.size_cap();
            *self.tool_size_mut() = (*self.tool_size_mut()).min(cap);
            field(ui, "Size", |ui| {
                ui.add(crate::theme::drag_value(self.tool_size_mut()).range(1..=cap).suffix(" px")).on_hover_text(&format!(
                    "{} and {} change it. Up to 500 px with Smooth edges on, 128 px without",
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
        if t == Tool::Pick {
            let on = self.opts.pick_layer;
            if crate::theme::icon_text_button(
                ui,
                "layers",
                "Current layer only",
                on,
                "Pick from the current layer alone, not every layer as it shows",
            )
            .clicked()
            {
                self.opts.pick_layer = !on;
            }
            field_icon(ui, "pen", "Sample", |ui| {
                crate::theme::segmented(
                    ui,
                    &mut self.opts.pick_size,
                    &[(1, "1x1", "One pixel"), (3, "3x3", "Average of 3 by 3 pixels"), (5, "5x5", "Average of 5 by 5 pixels")],
                );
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
        if matches!(t, Tool::Clone | Tool::Heal) {
            let cap = self.size_cap();
            self.opts.clone_size = self.opts.clone_size.clamp(1, cap);
            field_icon(ui, "brush", "Size", |ui| {
                ui.add(crate::theme::drag_value(&mut self.opts.clone_size).range(1..=cap).suffix(" px")).on_hover_text(&format!(
                    "{} and {} change it",
                    actions::keys(&actions::SMALLER),
                    actions::keys(&actions::BIGGER)
                ));
            });
            crate::theme::percent_slider(ui, "Hardness", &mut self.opts.clone_hard, 0.0..=1.0);
            crate::theme::percent_slider(ui, "Opacity", &mut self.opts.clone_alpha, 0.05..=1.0);
        }
        if t == Tool::Gradient {
            crate::forge_ui::toggle(ui, &mut self.opts.gdither, "Ordered dither", "");
            crate::theme::segmented(ui, &mut self.opts.gshape, &super::gradient::SHAPES);
            if self.opts.gstops.len() >= 2 {
                super::gradient::editor(ui, &mut self.opts.gstops, egui::Id::unique("paint_gradient_stops"));
                if crate::theme::icon_text_button(ui, "switch", "Two colours", false, "Back to the brush and second colour").clicked() {
                    self.opts.gstops.clear();
                }
            } else {
                super::gradient::panel(ui, &mut self.opts.gmode, ends.0, ends.1);
                if crate::theme::icon_text_button(ui, "plus", "Add stops", false, "Edit the gradient with several colours").clicked() {
                    let (s, e) = super::gradient::ends(self.opts.gmode, ends.0, ends.1);
                    self.opts.gstops = vec![super::gradient::Stop { at: 0.0, col: s }, super::gradient::Stop { at: 1.0, col: e }];
                }
            }
            super::gradient::preset_row(ui, &mut self.opts.gstops);
        }
        if t == Tool::Text {
            self.text_values(ui);
        }
        if matches!(t, Tool::Select | Tool::Lasso | Tool::Wand) && self.xform.is_none() {
            self.mode_buttons(ui);
            self.edge_fields(ui);
        }
        // Only the tools that paint get the mirror, wrap and pen force rows (fix 6 of the Paint gap review).
        let picks = matches!(t, Tool::Pick | Tool::Move | Tool::Select | Tool::Lasso | Tool::Wand);
        let draws = !picks && !matches!(t, Tool::Text | Tool::Fill | Tool::Gradient | Tool::Smudge | Tool::Blur | Tool::Clone | Tool::Heal);
        let pressed = matches!(
            t,
            Tool::Brush
                | Tool::Pencil
                | Tool::Eraser
                | Tool::Dither
                | Tool::Spray
                | Tool::Line
                | Tool::Rect
                | Tool::Ellipse
                | Tool::Clone
                | Tool::Heal
        );
        ui.add_space(6.0);
        if draws {
            self.symmetry_rows(ui);
        }
        if t == Tool::Brush {
            self.paper_rows(ui);
        }
        ui.horizontal_wrapped(|ui| {
            let o = &mut self.opts;
            let mut items: Vec<(&mut bool, &str, &str, &str)> = Vec::new();
            if draws {
                items.push((&mut o.wrap, "loop", "Wrap", "Strokes that leave one edge come back on the other, for tiling patterns"));
            }
            if matches!(t, Tool::Brush | Tool::Pencil | Tool::Eraser | Tool::Dither | Tool::Spray) {
                items.push((&mut o.hold_snap, "ellipse", "Hold to snap", "Rest the pen at the end to make a line, rectangle or ellipse"));
            }
            if pressed {
                items.push((
                    &mut self.pen_pressure,
                    "pen",
                    "Pen force",
                    "Use the pen's pressure. Off, every brush draws as if pressed fully",
                ));
            }
            if t == Tool::Select {
                items.push((&mut o.sel_ellipse, "ellipse", "Ellipse", "Select an ellipse inside the drag instead of a rectangle"));
            }
            if t == Tool::Lasso {
                items.push((&mut o.lasso_poly, "poly", "Polygon", "Click the corners; Enter or the first corner closes it"));
                items.push((
                    &mut o.lasso_fill,
                    "bucket",
                    "Lasso fill",
                    "Paint the closed loop with the main colour instead of selecting it",
                ));
            }
            if matches!(t, Tool::Clone | Tool::Heal) {
                items.push((&mut o.clone_aligned, "linked", "Aligned", "Each stroke goes on from where the last one stopped"));
                items.push((&mut o.clone_all, "layers", "All layers", "Copy the picture as it shows, not the current layer alone"));
            }
            if t == Tool::Wand {
                items.push((&mut o.wand_contig, "linked", "Contiguous", "Only the area the click reaches, not every pixel of that colour"));
                items.push((&mut o.wand_all, "layers", "All layers", "Pick by the picture as it shows, not the current layer alone"));
            }
            for (on, icon, label, tip) in items {
                if crate::theme::icon_text_button(ui, icon, label, *on, tip).clicked() {
                    *on = !*on;
                }
            }
            if pressed {
                let open = self.pen_curve_open;
                if crate::theme::icon_text_button(
                    ui,
                    "curve",
                    "Pressure curve",
                    open,
                    "Shape and calibrate the pen's pressure for every brush",
                )
                .clicked()
                {
                    self.pen_curve_open = !open;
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
    /// The canvas's paper texture (QA-0206): on or off, which grain, its size and depth. Shared by every brush.
    fn paper_rows(&mut self, ui: &mut egui::Ui) {
        let o = &mut self.opts;
        ui.add_space(6.0);
        if crate::theme::icon_text_button(ui, "patterns", "Paper", o.paper, "Paper texture: every brush stroke catches on it").clicked() {
            o.paper = !o.paper;
        }
        if !o.paper {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for g in crate::gfx::brush::tips::GRAINS {
                if crate::theme::icon_text_button(ui, "patterns", g, o.paper_kind == *g, &format!("{g} paper")).clicked() {
                    o.paper_kind = g.to_string();
                }
            }
        });
        let (lo, hi) = super::tools::PAPER_SCALE;
        ui.add(crate::theme::BarSlider::new(&mut o.paper_scale, lo..=hi, "Paper size").icon("scale", crate::theme::GROUP_3).suffix(" %"));
        ui.add(
            crate::theme::BarSlider::new(&mut o.paper_depth, 0.0..=100.0, "Paper depth").icon("sculpt", crate::theme::GROUP_3).suffix(" %"),
        );
    }
}
