//! Paint's tool bar (docs/design/paint-ui/redesign/README.md, Tools): one row under the top bar on the shared
//! crate::ui::dock::tool_bar, always in the same order: the tool, its main values, its switches, then Cancel and
//! Apply while the transform box is up. The brush's full settings, the gradient's stops and the symmetry's settings
//! drop down under their buttons (`drops.rs`).
use super::drops::Drop;
use super::lasso::SelMode;
use super::{Doc, Dpat, Paint, TOOLS, Tool, actions};
use crate::theme::{BarSlider, GROUP_2, GROUP_5, size};
use eframe::egui;

/// Widths in the bar: a bar slider and a number field.
const SLIDER_W: f32 = 150.0;
const NUMBER_W: f32 = 74.0;

/// A bar slider at a fixed width, so the row never moves under the pointer.
/// The widest the brush name shows in the tool bar; a longer one ends in an ellipsis and the tip has it whole.
const BRUSH_NAME_W: f32 = 110.0;

fn slider(ui: &mut egui::Ui, s: BarSlider, tip: &str) -> bool {
    ui.add_sized([SLIDER_W, size::CONTROL], s).on_hover_text(tip).changed()
}

fn number<N: egui::emath::Numeric>(ui: &mut egui::Ui, v: &mut N, range: std::ops::RangeInclusive<N>, pre: &str, suf: &str, tip: &str) {
    ui.add_sized([NUMBER_W, size::CONTROL], crate::theme::drag_value(v).range(range).prefix(pre).suffix(suf)).on_hover_text(tip);
}

/// A whole-pixel size as the brush's Size bar, so every tool's size is the same control.
fn size_slider(ui: &mut egui::Ui, v: &mut i32, cap: i32, tip: &str) {
    let mut x = *v as f32;
    let s = BarSlider::new(&mut x, 1.0..=cap as f32, "Size").icon("scale", GROUP_2).suffix(" px").logarithmic().decimals(0);
    if slider(ui, s, tip) {
        *v = (x.round() as i32).clamp(1, cap);
    }
}

fn switch(ui: &mut egui::Ui, on: &mut bool, icon: &str, label: &str, tip: &str) {
    if crate::theme::icon_text_button(ui, icon, label, *on, tip).clicked() {
        *on = !*on;
    }
}

/// The tool's name as the tool column lists it.
pub fn tool_name(t: Tool) -> &'static str {
    TOOLS.iter().find(|x| x.0 == t).map_or("", |x| x.1)
}

impl Paint {
    /// The tool the column lights: Smudge and Blur are the Brush tool with their brush.
    pub(super) fn shown_tool(&self) -> Tool {
        [Tool::Smudge, Tool::Blur].into_iter().find(|t| self.tool_lit(*t)).unwrap_or(self.tool)
    }

    /// The pixel the Clone stamp or Healing brush copies from now: the set point, or that point carried by the pen's
    /// offset while an aligned stamp goes on or a stroke is under way.
    pub(super) fn clone_marker(&self) -> Option<(i32, i32)> {
        if !matches!(self.tool, Tool::Clone | Tool::Heal) {
            return None;
        }
        let src = self.clone_src?;
        let live = self.opts.clone_aligned || matches!(self.drag, Some(super::Drag::Draw(_)));
        match (self.clone_off, self.mouse) {
            (Some(off), Some((mx, my))) if live => Some((mx + off.0, my + off.1)),
            _ => Some(src),
        }
    }

    // Module exception to "one entry point per feature" (owner, 2026-12-16): the brush's Size, Opacity, Flow and
    // Steady are in the bar and again in the brush drop-down's sections, like Procreate.
    pub(super) fn tool_bar(&mut self, ui: &mut egui::Ui, doc: &mut Option<Doc>) {
        let shown = self.shown_tool();
        let boxed = self.xform.is_some();
        let pending = boxed && self.dialog.is_none();
        let (name, colour, icon) =
            if boxed { ("Free transform", GROUP_5, Tool::Select) } else { (tool_name(shown), super::chrome::tool_colour(shown), shown) };
        self.bar_rulers = doc.as_ref().is_some_and(|d| self.assist.get(&d.id).is_some_and(|r| !r.is_empty()));
        let me = std::cell::RefCell::new(&mut *self);
        let out = crate::ui::dock::tool_bar_drawn(
            ui,
            name,
            colour,
            |p, c, col| super::tool_icon(p, icon, c, col),
            pending,
            |ui| {
                if boxed {
                    me.borrow_mut().xform_values(ui);
                } else {
                    me.borrow_mut().tool_values(ui);
                }
            },
            |ui| {
                if boxed {
                    me.borrow_mut().xform_switches(ui);
                } else {
                    me.borrow_mut().tool_switches(ui);
                }
            },
        );
        drop(me);
        let ctx = ui.ctx().clone();
        self.drops_ui(&ctx);
        if std::mem::take(&mut self.bar_add_ruler)
            && let Some(d) = doc.as_ref()
        {
            self.assist_add(d, crate::ui::canvas2d::assist::Kind::Line, 1);
        }
        if let (Some(p), Some(d)) = (out, doc.as_mut()) {
            match p {
                crate::ui::dock::Pending::Apply => self.xform_commit(d),
                crate::ui::dock::Pending::Cancel => self.xform_cancel(d),
            }
        }
    }

    fn tool_values(&mut self, ui: &mut egui::Ui) {
        let tool = self.tool;
        if self.is_soft(tool) {
            // The brush's own name, short, beside its icon (mockup brush_dropdown.png); a click drops its settings
            // down under it. The smooth eraser's button opens its own brush's settings.
            // A brush named as the tool (Eraser, Smudge, Blur) would print the name twice: the button says Settings.
            let (icon, name, tip) = if tool == Tool::Eraser {
                ("eraser", format!("{} settings", tool_name(tool)), "Eraser settings: tip, stroke, pressure and tilt".to_string())
            } else if self.opts.brush.name == tool_name(self.shown_tool()) {
                (
                    "brush",
                    format!("{} settings", tool_name(tool)),
                    format!("Brush settings: {}. Click for all of them", self.opts.brush.name),
                )
            } else {
                let font = egui::FontId::proportional(crate::theme::text::PANEL);
                let name = crate::theme::elide(ui.painter(), &self.opts.brush.name, &font, BRUSH_NAME_W, false);
                ("brush", name, format!("Brush settings: {}. Click for all of them", self.opts.brush.name))
            };
            let r = crate::theme::icon_text_button(ui, icon, &name, self.drop_open(Drop::Brush), &tip);
            self.drop_button(&r, Drop::Brush);
            let v = &mut self.tool_brush_mut().vals;
            for (id, label, icon, colour, range, tip) in [
                ("size", "Size", "scale", GROUP_2, 1.0..=500.0, "How wide the brush is (Alt + right drag sideways on the canvas)"),
                ("opacity", "Opacity", "mask", GROUP_5, 1.0..=100.0, "The darkest one stroke can get (Alt + right drag up and down)"),
                ("flow", "Flow", "fog", GROUP_5, 1.0..=100.0, "How fast colour builds up"),
                ("stabilize", "Steady", "curve", GROUP_5, 0.0..=95.0, "Smooths out a shaky hand"),
            ] {
                if tool == Tool::Eraser && matches!(id, "flow" | "stabilize") {
                    continue;
                }
                let mut x = v.num(id);
                let mut s = BarSlider::new(&mut x, range, label).icon(icon, colour).suffix(if id == "size" { " px" } else { " %" });
                if id == "size" {
                    s = s.logarithmic().decimals(1);
                }
                if slider(ui, s, tip) {
                    v.set(id, x);
                }
            }
            return;
        }
        if matches!(tool, Tool::Pencil | Tool::Eraser | Tool::Dither | Tool::Spray | Tool::Line | Tool::Rect | Tool::Ellipse) {
            let cap = self.size_cap();
            let tip = format!(
                "{} and {} change it; Alt + right drag sideways on the canvas",
                actions::keys(&actions::SMALLER),
                actions::keys(&actions::BIGGER)
            );
            let s = self.tool_size_mut();
            *s = (*s).min(cap);
            size_slider(ui, s, cap, &tip);
            let round = if tool == Tool::Eraser { &mut self.opts.eraser_round } else { &mut self.opts.round };
            crate::theme::segmented_icons(ui, round, &[(false, "box", "", "Square tip"), (true, "ellipse", "", "Round tip")]);
        }
        match tool {
            Tool::Rect | Tool::Ellipse => {
                crate::theme::segmented_icons(
                    ui,
                    &mut self.opts.fill_shape,
                    &[(false, "edge", "Outline", "Draw the outline"), (true, "face", "Filled", "Fill the shape")],
                );
            }
            Tool::Fill => {
                number(ui, &mut self.opts.tol, 0.0..=100.0, "Tolerance ", " %", "How different a colour may be and still fill");
                crate::theme::segmented_icons(
                    ui,
                    &mut self.opts.fill_all,
                    &[
                        (false, "face", "This layer", "Fill what this layer shows"),
                        (true, "layers", "All layers", "Lines on other layers stop the fill"),
                    ],
                );
                number(
                    ui,
                    &mut self.opts.fill_gap,
                    0..=super::fill::MAX_REACH,
                    "Gaps ",
                    " px",
                    "The widest opening in the lines the fill does not leak through",
                );
                number(
                    ui,
                    &mut self.opts.fill_grow,
                    0..=super::fill::MAX_REACH,
                    "Grow ",
                    " px",
                    "Spreads the fill this far past its area, so it tucks under the lines",
                );
            }
            Tool::Wand => {
                number(ui, &mut self.opts.tol, 0.0..=100.0, "Tolerance ", " %", "How different a colour may be and still be picked");
                switch(
                    ui,
                    &mut self.opts.wand_contig,
                    "linked",
                    "Contiguous",
                    "Only the area the click reaches, not every pixel of that colour",
                );
                switch(ui, &mut self.opts.wand_all, "layers", "All layers", "Pick by the picture as it shows, not the current layer alone");
            }
            Tool::Dither => {
                crate::theme::segmented_icons(
                    ui,
                    &mut self.opts.dpat,
                    &[
                        (Dpat::Checker, "patterns", "", "Checker: every other pixel"),
                        (Dpat::Bayer, "scatter", "", "Bayer 4x4, by density"),
                        (Dpat::HLines, "rows", "", "Rows: scanlines"),
                        (Dpat::VLines, "library", "", "Columns"),
                    ],
                );
                if self.opts.dpat == Dpat::Bayer {
                    let mut pct = self.opts.density * 100.0;
                    if slider(ui, BarSlider::new(&mut pct, 0.0..=100.0, "Density").suffix(" %"), "How much of the second colour shows") {
                        self.opts.density = pct / 100.0;
                    }
                }
            }
            Tool::Spray => {
                let mut pct = self.opts.spray * 100.0;
                if slider(ui, BarSlider::new(&mut pct, 2.0..=100.0, "Density").suffix(" %"), "How thick the spray falls") {
                    self.opts.spray = pct / 100.0;
                }
            }
            Tool::Clone | Tool::Heal => {
                let cap = self.size_cap();
                self.opts.clone_size = self.opts.clone_size.clamp(1, cap);
                let tip = format!("{} and {} change it", actions::keys(&actions::SMALLER), actions::keys(&actions::BIGGER));
                size_slider(ui, &mut self.opts.clone_size, cap, &tip);
                let mut hard = self.opts.clone_hard * 100.0;
                if slider(
                    ui,
                    BarSlider::new(&mut hard, 0.0..=100.0, "Hardness").suffix(" %"),
                    "How much of the dab is solid before its edge fades",
                ) {
                    self.opts.clone_hard = hard / 100.0;
                }
                let mut alpha = self.opts.clone_alpha * 100.0;
                if slider(ui, BarSlider::new(&mut alpha, 5.0..=100.0, "Opacity").suffix(" %"), "How much of the copy shows") {
                    self.opts.clone_alpha = alpha / 100.0;
                }
            }
            Tool::Gradient => {
                crate::theme::segmented_icons(ui, &mut self.opts.gshape, &super::gradient::SHAPES);
                if crate::theme::segmented_icons(ui, &mut self.opts.gmode, &super::gradient::PRESETS) {
                    self.opts.gstops.clear();
                }
                let tip = "Colour stops: several colours, and preset gradients";
                let stops = !self.opts.gstops.is_empty();
                let r = crate::theme::icon_text_button(ui, "plus", "Stops", stops || self.drop_open(Drop::Gradient), tip);
                self.drop_button(&r, Drop::Gradient);
            }
            Tool::Text => self.text_values(ui),
            Tool::Pick => {
                crate::theme::segmented_icons(
                    ui,
                    &mut self.opts.pick_size,
                    &[
                        (1, "vertex", "1x1", "One pixel"),
                        (3, "grid", "3x3", "Average of 3 by 3 pixels"),
                        (5, "grid", "5x5", "Average of 5 by 5 pixels"),
                    ],
                );
            }
            Tool::Select | Tool::Lasso => {
                self.mode_icons(ui);
                number(ui, &mut self.feather, 1..=200, "Feather ", " px", "How far Feather softens the selection's edge");
                if tool == Tool::Select {
                    switch(
                        ui,
                        &mut self.opts.sel_ellipse,
                        "ellipse",
                        "Ellipse",
                        "Select an ellipse inside the drag instead of a rectangle",
                    );
                } else {
                    switch(ui, &mut self.opts.lasso_poly, "poly", "Polygon", "Click the corners; Enter or the first corner closes it");
                    switch(
                        ui,
                        &mut self.opts.lasso_fill,
                        "bucket",
                        "Lasso fill",
                        "Paint the closed loop with the main colour instead of selecting it",
                    );
                }
            }
            _ => {}
        }
        if tool == Tool::Wand {
            self.mode_icons(ui);
        }
    }

    /// The selection modes as icon buttons (Hard UI rule).
    fn mode_icons(&mut self, ui: &mut egui::Ui) {
        for (mode, icon, tip) in [
            (SelMode::Replace, "select", "Replace: a new selection replaces the old one"),
            (SelMode::Add, "plus", "Add: a new selection joins the old one (hold Shift)"),
            (SelMode::Subtract, "minus", "Take away: a new selection is cut out of the old one (hold Alt)"),
            (SelMode::Intersect, "mask", "Intersect: keep only where both meet (hold Shift and Alt)"),
        ] {
            if crate::theme::icon_text_button(ui, icon, "", self.sel_mode == mode, tip).clicked() {
                self.sel_mode = mode;
            }
        }
    }

    fn tool_switches(&mut self, ui: &mut egui::Ui) {
        let t = self.tool;
        if matches!(t, Tool::Eraser | Tool::Line | Tool::Rect | Tool::Ellipse) {
            switch(ui, &mut self.opts.smooth, "blend", "Smooth", "Anti-aliased edges. Off gives hard pixels");
        }
        match t {
            Tool::Gradient => switch(ui, &mut self.opts.gdither, "grid", "Dither", "Ordered dither, for pixel art"),
            Tool::Clone | Tool::Heal => {
                switch(ui, &mut self.opts.clone_aligned, "linked", "Aligned", "Each stroke goes on from where the last one stopped");
                switch(ui, &mut self.opts.clone_all, "layers", "All layers", "Copy the picture as it shows, not the current layer alone");
            }
            Tool::Move => {
                switch(
                    ui,
                    &mut self.opts.move_auto,
                    "select",
                    "Auto-select",
                    "Auto-select layer: a press takes the topmost layer with paint under the pointer",
                );
                let tip = format!("Move, resize and turn this layer ({})", actions::tip(&actions::TRANSFORM));
                if crate::theme::icon_text_button(ui, "scale", "Transform", false, &tip).clicked() {
                    self.queued.push(actions::TRANSFORM.id);
                }
            }
            Tool::Pick => switch(
                ui,
                &mut self.opts.pick_layer,
                "face",
                "This layer",
                "Pick from the current layer alone, not every layer as it shows",
            ),
            _ => {}
        }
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
        if draws {
            self.symmetry_bar(ui);
            let r = crate::theme::icon_btn(ui, "down", "Symmetry settings: kind, turns, axis angle and centre");
            self.drop_button(&r, Drop::Symmetry);
            switch(ui, &mut self.opts.wrap, "wrap", "", "Wrap: strokes that leave one edge come back on the other");
        }
        if t == Tool::Brush {
            switch(ui, &mut self.opts.paper, "paper", "", "Paper texture: every stroke catches on it");
        }
        if matches!(t, Tool::Brush | Tool::Pencil | Tool::Eraser | Tool::Dither | Tool::Spray) {
            switch(
                ui,
                &mut self.opts.hold_snap,
                "ellipse",
                "",
                "Hold to snap: rest the pen at the end to make a line, rectangle or ellipse",
            );
        }
        if super::assist_ui::follows(t) {
            let lit = self.opts.assist && self.bar_rulers && self.xform.is_none();
            let tip = if !self.bar_rulers {
                "Drawing rulers: none on this canvas yet. Click to put a line ruler on it (more in View > Drawing rulers)"
            } else if lit {
                "Drawing rulers are on: strokes started near one run along it. Click to switch them off"
            } else {
                "Drawing rulers are off. Click to switch them on"
            };
            if crate::theme::icon_text_button(ui, "measure", "", lit, tip).clicked() {
                if !self.bar_rulers {
                    self.bar_add_ruler = true;
                } else {
                    self.opts.assist = !self.opts.assist;
                }
            }
        }
        if pressed {
            switch(
                ui,
                &mut self.pen_pressure,
                "pressure",
                "Pressure",
                "Pen pressure: pressing harder paints bigger or stronger. Off, every stroke is even",
            );
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/tool_bar/tests.rs"]
mod tests;
