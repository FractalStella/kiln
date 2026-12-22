//! Paint's tool bar (docs/design/paint-ui/redesign/README.md, Tools): one row under the top bar on the shared
//! crate::ui::dock::tool_bar, always in the same order: the tool, its main values, its switches, then Cancel and
//! Apply while the transform box is up. The brush's full settings, the gradient's stops and the symmetry's settings
//! drop down under their buttons (`drops.rs`).
use super::drops::Drop;
use super::lasso::SelMode;
use super::{Doc, Paint, Sample, Tool, ToolKind, actions, soft};
use crate::gfx::brush::settings::{Key, key};
use crate::theme::{BarSlider, GROUP_2, GROUP_5, size};
use eframe::egui;

/// Widths in the bar: a bar slider and a number field.
const SLIDER_W: f32 = 150.0;

/// A bar slider at a fixed width, so the row never moves under the pointer.
/// The widest the brush name shows in the tool bar; a longer one ends in an ellipsis and the tip has it whole.
const BRUSH_NAME_W: f32 = 110.0;

fn slider(ui: &mut egui::Ui, s: BarSlider, tip: &str) -> bool {
    ui.add_sized([SLIDER_W, size::CONTROL], s).on_hover_text(tip).changed()
}

pub(super) fn number<N: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    v: &mut N,
    range: std::ops::RangeInclusive<N>,
    pre: &str,
    suf: &str,
    tip: &str,
) {
    ui.add_sized([size::NUMBER_W, size::CONTROL], crate::theme::drag_value(v).range(range).prefix(pre).suffix(suf)).on_hover_text(tip);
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
    t.name()
}

/// The brush values the tool bar shows as sliders: id in the brush, label, icon, colour, range and tip. Lasso fill shows
/// Opacity and Steady from the same rows, so the fill is set like a brush stroke.
fn brush_values() -> [(Key, &'static str, &'static str, egui::Color32, std::ops::RangeInclusive<f32>, &'static str); 4] {
    [
        (key::SIZE, "Size", "scale", GROUP_2, 1.0..=500.0, "How wide the brush is (Alt + right drag sideways on the canvas)"),
        (key::OPACITY, "Opacity", "mask", GROUP_5, 1.0..=100.0, "The darkest one stroke can get (Alt + right drag up and down)"),
        (key::FLOW, "Flow", "fog", GROUP_5, 1.0..=100.0, "How fast colour builds up"),
        (key::STABILIZE, "Steady", "curve", GROUP_5, 0.0..=95.0, "Smooths out a shaky hand"),
    ]
}

/// One "Close gaps" setting for Fill and the Wand (they share `fill::region`, so one reach for both).
const CLOSE_GAPS: &str = "Close gaps ";
const CLOSE_GAPS_TIP: &str = "The widest opening in the lines that the area does not leak through (Fill and Magic Wand)";

impl Paint {
    /// The picture and name the tool bar badge and the cursor show: the brush's own while it is pinned (it stands in
    /// the column as a tool, card 225) or paints its own way (dither, copy), pinned or not; else the tool's.
    pub(super) fn shown_tool(&self) -> (super::tool_icons::Icon, String) {
        if self.tool == Tool::Brush && (self.on_pinned_brush() || self.paints() != soft::Paints::Colour) {
            (super::tool_icons::Icon::of_brush(self.kit.brush()), self.kit.brush().name.clone())
        } else {
            (super::tool_icons::Icon::Tool(self.tool), self.tool.name().to_string())
        }
    }

    /// The pixel the Clone stamp or Healing brush copies from now: the set point, or that point carried by the pen's
    /// offset while an aligned stamp goes on or a stroke is under way.
    pub(super) fn clone_marker(&self) -> Option<(i32, i32)> {
        if !self.paints().copies() {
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
        let (pic, shown) = self.shown_tool();
        let boxed = self.pick.xform.is_some();
        let pending = (boxed || self.pick.crop.is_some()) && self.dialog.is_none();
        let (name, colour, icon) = if boxed {
            ("Free transform", GROUP_5, super::tool_icons::Icon::Tool(Tool::Select))
        } else {
            (shown.as_str(), super::chrome::tool_colour(self.tool), pic)
        };
        self.rules.bar_rulers = doc.as_ref().is_some_and(|d| !d.stack.rulers_shown().is_empty());
        let me = std::cell::RefCell::new(&mut *self);
        let out = crate::ui::dock::tool_bar_drawn(
            ui,
            name,
            colour,
            |p, c, col| super::tool_icons::paint_icon(p, icon, c, col),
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
        if std::mem::take(&mut self.rules.bar_add_ruler)
            && let Some(d) = doc.as_mut()
        {
            self.assist_add(d, crate::ui::canvas2d::assist::Kind::Line, 1);
        }
        if let (Some(p), Some(d)) = (out, doc.as_mut()) {
            match p {
                crate::ui::dock::Pending::Apply if boxed => self.xform_commit(d),
                crate::ui::dock::Pending::Cancel if boxed => self.xform_cancel(d),
                crate::ui::dock::Pending::Apply => self.crop_commit(d),
                crate::ui::dock::Pending::Cancel => self.pick.crop = None,
            }
        }
    }

    /// The Dither pattern, and the copy brushes' edge: settings of what the brush paints (`live::Paints`).
    fn paints_values(&mut self, ui: &mut egui::Ui) {
        let paints = self.paints();
        let v = &mut self.tool_brush_mut().vals;
        match paints {
            soft::Paints::Dither => {
                let mut pat = v.pick(key::DITHER_PAT);
                if crate::theme::segmented_icons(
                    ui,
                    &mut pat,
                    &[
                        (0, "patterns", "", "Checker: every other pixel"),
                        (1, "scatter", "", "Bayer 4x4, by density"),
                        (2, "rows", "", "Rows: scanlines"),
                        (3, "library", "", "Columns"),
                    ],
                ) {
                    v.set(key::DITHER_PAT, pat as f32);
                }
                if pat == 1 {
                    let mut pct = v.num(key::DITHER_DENSITY);
                    if slider(
                        ui,
                        BarSlider::new(&mut pct, 0.0..=100.0, "Density").icon("scatter", GROUP_5).suffix(" %"),
                        "How much of the brush colour shows",
                    ) {
                        v.set(key::DITHER_DENSITY, pct);
                    }
                }
            }
            soft::Paints::Clone | soft::Paints::Heal => {
                let mut hard = v.num(key::HARDNESS);
                if slider(
                    ui,
                    BarSlider::new(&mut hard, 0.0..=100.0, "Hardness").icon("brush", GROUP_2).suffix(" %"),
                    "How much of the dab is solid before its edge fades",
                ) {
                    v.set(key::HARDNESS, hard);
                }
            }
            _ => {}
        }
    }

    fn tool_values(&mut self, ui: &mut egui::Ui) {
        let tool = self.tool;
        if self.is_soft(tool) {
            // The brush's own name, short, beside its icon (mockup brush_dropdown.png); a click drops its settings
            // down under it. The smooth eraser's button opens its own brush's settings.
            // A brush named as the badge (Eraser, a pinned brush) would print the name twice: the button says Settings.
            let (icon, name, tip) = if tool == Tool::Eraser {
                ("eraser", format!("{} settings", tool_name(tool)), "Eraser settings: tip, stroke, pressure and tilt".to_string())
            } else if self.on_pinned_brush() {
                let name = &self.kit.brush().name;
                ("brush", format!("{name} settings"), format!("Brush settings: {name}. Click for all of them"))
            } else {
                let font = egui::FontId::proportional(crate::theme::text::PANEL);
                let name = &self.kit.brush().name;
                (
                    "brush",
                    crate::theme::elide(ui.painter(), name, &font, BRUSH_NAME_W, false),
                    format!("Brush settings: {name}. Click for all of them"),
                )
            };
            let r = crate::theme::icon_text_button(ui, icon, &name, self.drop_open(Drop::Brush), &tip);
            self.drop_button(&r, Drop::Brush);
            let v = &mut self.tool_brush_mut().vals;
            for (id, label, icon, colour, range, tip) in brush_values() {
                if tool == Tool::Eraser && matches!(id, key::FLOW | key::STABILIZE) {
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
            self.paints_values(ui);
            return;
        }
        if matches!(tool.kind(), ToolKind::Pixel | ToolKind::Shape) {
            let cap = self.size_cap();
            let tip = format!(
                "{} and {} change it; Alt + right drag sideways on the canvas",
                actions::keys(&actions::SMALLER),
                actions::keys(&actions::BIGGER)
            );
            let t = self.tool_tip_mut();
            t.size = t.size.min(cap);
            size_slider(ui, &mut t.size, cap, &tip);
            crate::theme::segmented_icons(ui, &mut t.round, &[(false, "box", "", "Square tip"), (true, "ellipse", "", "Round tip")]);
        }
        match tool {
            Tool::Rect | Tool::Ellipse => {
                crate::theme::segmented_icons(
                    ui,
                    &mut self.opts.fill_shape,
                    &[(false, "edge", "Outline", "Draw the outline"), (true, "face", "Filled", "Fill the shape")],
                );
            }
            Tool::Line => {
                crate::theme::segmented_icons(
                    ui,
                    &mut self.opts.arrow,
                    &[(false, "minus", "Line", "A plain line"), (true, "up", "Arrow", "A line with an arrow head where you let go")],
                );
            }
            Tool::Crop => self.crop_values(ui),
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
                number(ui, &mut self.opts.fill_gap, 0..=super::fill::MAX_REACH, CLOSE_GAPS, " px", CLOSE_GAPS_TIP);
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
                switch(ui, &mut self.opts.wand_all, "layers", "All layers", "Pick by the picture as it shows, not the current layer alone");
                number(ui, &mut self.opts.fill_gap, 0..=super::fill::MAX_REACH, CLOSE_GAPS, " px", CLOSE_GAPS_TIP);
            }
            Tool::ColourRange => {
                number(ui, &mut self.opts.tol, 0.0..=100.0, "Tolerance ", " %", "How different a colour may be and still be picked");
                crate::theme::segmented_icons(
                    ui,
                    &mut self.opts.range_from,
                    &[
                        (Sample::Layer, "paper", "Layer", "Read the current layer alone"),
                        (Sample::Picture, "layers", "All layers", "Read every layer as it shows"),
                        (Sample::Folder, "folder", "Folder", "Read the layers of the current layer's folder"),
                        (Sample::Picked, "check", "Picked", "Read the layers picked in the layer panel (Ctrl or Shift+click)"),
                    ],
                );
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
                number(ui, &mut self.pick.feather, 1..=200, "Feather ", " px", "How far Feather softens the selection's edge");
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
                    if self.opts.lasso_fill {
                        let v = &mut self.kit.brush_for_mut(Tool::Brush).vals;
                        for (id, label, icon, colour, range, tip) in
                            brush_values().into_iter().filter(|r| matches!(r.0, key::OPACITY | key::STABILIZE))
                        {
                            let mut x = v.num(id);
                            if slider(
                                ui,
                                BarSlider::new(&mut x, range, label).icon(icon, colour).suffix(" %"),
                                &format!("Lasso fill: {tip}"),
                            ) {
                                v.set(id, x);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        // The click selections (wand, Colour range) have no drag to hold Shift or Alt over: their modes show here.
        if tool.selects() && tool.spec().click {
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
            if crate::theme::icon_text_button(ui, icon, "", self.pick.sel_mode == mode, tip).clicked() {
                self.pick.sel_mode = mode;
            }
        }
    }

    fn tool_switches(&mut self, ui: &mut egui::Ui) {
        let t = self.tool;
        if t.spec().smooth {
            switch(ui, &mut self.opts.smooth, "blend", "Smooth", "Anti-aliased edges. Off gives hard pixels");
        }
        if self.paints().copies() {
            switch(ui, &mut self.opts.clone_aligned, "linked", "Aligned", "Each stroke goes on from where the last one stopped");
            switch(ui, &mut self.opts.clone_all, "layers", "All layers", "Copy the picture as it shows, not the current layer alone");
        }
        match t {
            Tool::Gradient => switch(ui, &mut self.opts.gdither, "grid", "Dither", "Ordered dither, for pixel art"),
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
        if self.takes_symmetry() {
            self.symmetry_bar(ui);
            let r = crate::theme::icon_btn(ui, "down", "Symmetry settings: kind, turns, axis angle and centre");
            self.drop_button(&r, Drop::Symmetry);
            switch(ui, &mut self.opts.wrap, "wrap", "", "Wrap: strokes that leave one edge come back on the other");
        }
        if t == Tool::Brush {
            switch(ui, &mut self.opts.paper, "paper", "", "Paper texture: every stroke catches on it");
        }
        if t.freehand() {
            let lit = self.opts.assist && self.rules.bar_rulers && self.pick.xform.is_none();
            let tip = if !self.rules.bar_rulers {
                "Drawing rulers: none on this canvas yet. Click to put a line ruler on it (more in View > Drawing rulers)"
            } else if lit {
                "Drawing rulers are on: strokes started near one run along it. Click to switch them off"
            } else {
                "Drawing rulers are off. Click to switch them on"
            };
            if crate::theme::icon_text_button(ui, "measure", "", lit, tip).clicked() {
                if !self.rules.bar_rulers {
                    self.rules.bar_add_ruler = true;
                } else {
                    self.opts.assist = !self.opts.assist;
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/tool_bar/tests.rs"]
mod tests;
