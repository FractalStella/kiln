//! Paint's tool bar (docs/design/paint-ui/redesign/README.md, Tools): one row under the top bar on the shared
//! crate::ui::dock::tool_bar, always in the same order: the tool, its preset (a button with an arrow), its amounts
//! (sliders), its choices (side by side), its switches (icons alone, named in their tips), then Cancel and Apply while
//! the transform box or a crop frame is up, and the zoom and turn of the view at the end. Places on the canvas (X, Y, W, H) are number fields, not sliders. The
//! brush's full settings, the gradient's stops and the symmetry's settings drop down under their buttons (`drops.rs`).
use super::drops::{BRUSH, GRADIENT, SYMMETRY};
use super::lasso::SelMode;
use super::letters::TEXT;
use super::{Doc, Paint, Sample, Tool, actions, docks, soft};
use crate::gfx::brush::settings::{Key, key};
use crate::theme::{BarSlider, size};
use eframe::egui;

/// A bar slider's width, always the same so the row never moves under the pointer.
const SLIDER_W: f32 = 150.0;
/// The widest the brush name shows in the tool bar; a longer one ends in an ellipsis and the tip has it whole.
const BRUSH_NAME_W: f32 = 110.0;

/// The narrowest window where the workspace button names the workspace; under it the icon and arrow stand alone, so
/// the bar does not take a second row for them.
const WORKSPACE_NAMED_FROM: f32 = 1280.0;

/// The zoom field, wide enough for its longest value.
const ZOOM_W: f32 = 56.0;

/// An amount in the bar: its name, value and unit in one slider.
pub(super) fn amount(ui: &mut egui::Ui, v: &mut f32, range: std::ops::RangeInclusive<f32>, name: &str, unit: &str, tip: &str) -> bool {
    // A size can be a part of a pixel; a percentage is whole.
    let decimals = if unit == PX { 1 } else { 0 };
    slider(ui, v, range, (name, unit, decimals), tip)
}

/// A pixel range from 1 up spreads its small values over more of the slider.
fn slider(
    ui: &mut egui::Ui,
    v: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    (name, unit, decimals): (&str, &str, usize),
    tip: &str,
) -> bool {
    let sizes = unit == PX && *range.start() >= 1.0;
    let mut s = BarSlider::new(v, range, name).suffix(unit).decimals(decimals);
    if sizes {
        s = s.logarithmic();
    }
    ui.add_sized([SLIDER_W, size::CONTROL], s).on_hover_text(tip).changed()
}

/// The units of the bar's amounts.
pub(super) const PX: &str = " px";
pub(super) const PERCENT: &str = " %";

/// An amount in whole pixels.
fn pixels(ui: &mut egui::Ui, v: &mut i32, range: std::ops::RangeInclusive<i32>, name: &str, tip: &str) {
    let mut x = *v as f32;
    if slider(ui, &mut x, *range.start() as f32..=*range.end() as f32, (name, PX, 0), tip) {
        *v = x.round() as i32;
    }
}

/// Which layers a tool reads: the current one or all of them.
fn layers(ui: &mut egui::Ui, all: &mut bool, tip: (&str, &str)) {
    crate::theme::segmented_icons(ui, all, &[(false, "face", "This layer", tip.0), (true, "layers", "All layers", tip.1)]);
}

/// A shape's form, for Shape and Select.
fn form(ui: &mut egui::Ui, ellipse: &mut bool) {
    let ways =
        [(false, "box", "Rectangle", "The drag's corners are the shape's"), (true, "ellipse", "Ellipse", "An ellipse inside the drag")];
    crate::theme::segmented_icons(ui, ellipse, &ways);
}

/// A place on the canvas, in canvas pixels.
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

fn switch(ui: &mut egui::Ui, on: &mut bool, icon: &str, tip: &str) {
    if crate::theme::icon_text_button(ui, icon, "", *on, tip).clicked() {
        *on = !*on;
    }
}

/// Options only Lasso fill has: greyed while it is off, so its switch stays under the pointer when it is clicked.
fn for_fill<R>(ui: &mut egui::Ui, on: bool, add: impl FnOnce(&mut egui::Ui) -> R) {
    crate::theme::enabled_group(ui, on, "Only for Lasso fill (the bucket). Feather softens a selection", add);
}

/// The brush values the tool bar shows as sliders: id in the brush, name, unit, range and tip. Lasso fill shows Opacity
/// and Stabilizer from the same rows, so the fill is set like a brush stroke.
fn brush_values() -> [(Key, &'static str, &'static str, std::ops::RangeInclusive<f32>, &'static str); 4] {
    [
        (key::SIZE, "Size", PX, 1.0..=500.0, "How wide the brush is (Alt + right drag sideways on the canvas)"),
        (key::OPACITY, "Opacity", PERCENT, 1.0..=100.0, "The darkest one stroke can get (Alt + right drag up and down)"),
        (key::FLOW, "Flow", PERCENT, 1.0..=100.0, "How fast colour builds up"),
        (key::STABILIZE, "Stabiliser", PERCENT, 0.0..=95.0, "Smooths out a shaky hand"),
    ]
}

/// One "Close gaps" setting for Fill and the Wand (they share `fill::region`, so one reach for both).
const CLOSE_GAPS: &str = "Close gaps";
const PICK_TOLERANCE_TIP: &str = "How different a colour may be and still be picked";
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
    // Stabilizer are in the bar and again in the brush drop-down's sections, like Procreate.
    pub(super) fn tool_bar(&mut self, ui: &mut egui::Ui, doc: &mut Option<Doc>) {
        let (pic, shown) = self.shown_tool();
        let boxed = self.pick.xform.is_some();
        let pending = (boxed || self.pick.crop.is_some()) && self.dialog.is_none();
        let (name, colour, icon) = if boxed {
            ("Free transform", crate::theme::ACCENT, super::tool_icons::Icon::Tool(Tool::Select))
        } else {
            (shown.as_str(), crate::theme::ACCENT, pic)
        };
        self.scribbles.there = doc.as_ref().is_some_and(|d| d.stack.flats_target().is_some());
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
            |ui| me.borrow_mut().view_buttons(ui),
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

    /// The bar's end, laid out from the end: the workspace, then the view (zoom out, the zoom typed or picked, zoom in,
    /// fit, then turn the view, its angle, upright and flip).
    fn view_buttons(&mut self, ui: &mut egui::Ui) {
        use crate::ui::{canvas2d, menu};
        let now = self.layout_now(ui.ctx());
        let named = ui.ctx().content_rect().width() >= WORKSPACE_NAMED_FROM;
        if let Some(l) = crate::ui::dock::workspace::switcher(ui, docks::MODULE, &docks::presets(), &now, named) {
            self.apply_layout(ui.ctx(), &l);
        }
        ui.separator();
        if self.board.board_on {
            self.preview_button(ui);
        }
        let flip =
            crate::theme::tool_button(ui, "mirror", self.view.flip_view, "Flip view", &actions::keys(&actions::FLIP), super::FLIP_TIP);
        if flip.clicked() {
            self.mirror_view();
        }
        // Always drawn, greyed while upright, so the buttons beside it stay put.
        if crate::theme::icon_btn_if(ui, self.view.rot != 0.0, "undo", &actions::tip(&actions::ROTATE_RESET)).clicked() {
            self.turn_view_to(0.0);
        }
        // The turned view's angle (QA-0175).
        let degrees = self.view.rot.to_degrees().round().rem_euclid(360.0);
        let label = egui::RichText::new(format!("{degrees}°")).size(crate::theme::text::SMALL).color(crate::theme::TEXT_SECONDARY);
        ui.add_sized([size::TOOL_BUTTON, size::CONTROL], egui::Label::new(label));
        let turn = crate::theme::icon_btn(ui, "rotate", "Rotate view; right-click to turn it upright");
        if turn.clicked() {
            self.rotate_view(super::ROTATE_STEP);
        }
        if turn.secondary_clicked() {
            self.turn_view_to(0.0);
        }
        ui.separator();
        let tips = [&actions::ZOOM_IN, &actions::ZOOM_OUT, &actions::FIT].map(actions::tip);
        let want = canvas2d::zoom_row(ui, true, tips.each_ref().map(String::as_str), |ui| {
            // The zoom is typed here or picked from the presets (QA-0174).
            let mut percent = (self.view.zoom * 100.0).round();
            let field = crate::theme::drag_value(&mut percent).range(2.0..=12800.0).suffix(" %").speed(1.0).fixed_decimals(0);
            let field = ui.add_sized([ZOOM_W, size::CONTROL], field).on_hover_text("Zoom: drag or type; right-click for presets");
            if field.changed() {
                self.set_zoom_at_centre(percent / 100.0);
            }
            let mut want = None;
            menu::right_click(&field, |ui| {
                for (glyph, name, zoom) in [("fit", "Fit in view", canvas2d::Zoom::Fit), ("", "100%", canvas2d::Zoom::Actual)] {
                    if menu::item(ui, glyph, name).clicked() {
                        want = Some(zoom);
                        ui.close();
                    }
                }
                if menu::item(ui, "", "200%").clicked() {
                    self.set_zoom_at_centre(2.0);
                    ui.close();
                }
            });
            want
        });
        // The same actions the keys run, so the buttons zoom by the same steps.
        self.queued.extend(want.map(|zoom| match zoom {
            canvas2d::Zoom::In => actions::ZOOM_IN.id,
            canvas2d::Zoom::Out => actions::ZOOM_OUT.id,
            canvas2d::Zoom::Actual => actions::ACTUAL_SIZE.id,
            canvas2d::Zoom::Fit => actions::FIT.id,
        }));
    }

    /// The Dither pattern, and the copy brushes' edge: settings of what the brush paints (`live::Paints`).
    fn paints_values(&mut self, ui: &mut egui::Ui) {
        let paints = self.paints();
        let v = &mut self.tool_brush_mut().vals;
        match paints {
            soft::Paints::Dither => {
                let mut pat = v.pick(key::DITHER_PAT);
                if pat == 1 {
                    let mut pct = v.num(key::DITHER_DENSITY);
                    if amount(ui, &mut pct, 0.0..=100.0, "Density", PERCENT, "How much of the brush colour shows") {
                        v.set(key::DITHER_DENSITY, pct);
                    }
                }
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
            }
            soft::Paints::Clone | soft::Paints::Heal => {
                let mut hard = v.num(key::HARDNESS);
                if amount(ui, &mut hard, 0.0..=100.0, "Hardness", PERCENT, "How much of the dab is solid before its edge fades") {
                    v.set(key::HARDNESS, hard);
                }
            }
            _ => {}
        }
    }

    /// The tool's preset, its amounts, then its choices.
    fn tool_values(&mut self, ui: &mut egui::Ui) {
        self.preset(ui);
        let tool = self.tool;
        if self.is_soft(tool) {
            self.brush_amounts(ui, &[key::SIZE, key::OPACITY, key::FLOW, key::STABILIZE]);
            self.paints_values(ui);
            if self.paints().copies() {
                layers(ui, &mut self.opts.clone_all, ("Copy the current layer alone", "Copy the picture as it shows"));
            }
            return;
        }
        if tool.sized() {
            let cap = self.size_cap();
            let tip = format!(
                "{} and {} change it; Alt + right drag sideways on the canvas{}",
                actions::keys(&actions::SMALLER),
                actions::keys(&actions::BIGGER),
                actions::hold_hint()
            );
            let t = self.tool_tip_mut();
            t.size = t.size.min(cap);
            pixels(ui, &mut t.size, 1..=cap, "Size", &tip);
            if tool != Tool::Flats {
                crate::theme::segmented_icons(ui, &mut t.round, &[(false, "box", "", "Square tip"), (true, "ellipse", "", "Round tip")]);
            }
        }
        match tool {
            Tool::Shape => {
                form(ui, &mut self.opts.ellipse);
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
                self.tolerance(ui, "How different a colour may be and still fill");
                pixels(ui, &mut self.opts.fill_gap, 0..=super::fill::MAX_REACH, CLOSE_GAPS, CLOSE_GAPS_TIP);
                let tip = "Spreads the fill this far past its area, so it tucks under the lines";
                pixels(ui, &mut self.opts.fill_grow, 0..=super::fill::MAX_REACH, "Grow", tip);
                layers(ui, &mut self.opts.fill_all, ("Fill what this layer shows", "Lines on other layers stop the fill"));
            }
            Tool::Flats => self.scribble_values(ui),
            Tool::Wand => {
                self.tolerance(ui, PICK_TOLERANCE_TIP);
                pixels(ui, &mut self.opts.fill_gap, 0..=super::fill::MAX_REACH, CLOSE_GAPS, CLOSE_GAPS_TIP);
                layers(ui, &mut self.opts.wand_all, ("Read the current layer alone", "Read every layer as it shows"));
            }
            Tool::ColourRange => {
                self.tolerance(ui, PICK_TOLERANCE_TIP);
                crate::theme::segmented_icons(
                    ui,
                    &mut self.opts.range_from,
                    &[
                        (Sample::Layer, "face", "This layer", "Read the current layer alone"),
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
            }
            Tool::Text => self.text_values(ui),
            Tool::Panel => self.panel_values(ui),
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
                let mut all = !self.opts.pick_layer;
                layers(ui, &mut all, ("Pick from the current layer alone", "Pick from every layer as it shows"));
                self.opts.pick_layer = !all;
            }
            Tool::Select | Tool::Lasso => {
                pixels(ui, &mut self.pick.feather, 1..=200, "Feather", "How far Feather softens the selection's edge");
                if tool == Tool::Select {
                    form(ui, &mut self.opts.sel_ellipse);
                } else {
                    let fills = self.opts.lasso_fill;
                    for_fill(ui, fills, |ui| self.brush_amounts(ui, &[key::OPACITY, key::STABILIZE]));
                }
            }
            _ => {}
        }
        if tool.selects() {
            self.mode_choice(ui);
        }
    }

    /// What the tool starts from, under a button that ends in an arrow: the brush's settings or the gradient's stops.
    fn preset(&mut self, ui: &mut egui::Ui) {
        let (panel, text, tip) = if self.tool == Tool::Gradient {
            let text = match self.opts.gstops.len() {
                0 | 1 => "Stops ▾".to_string(),
                n => format!("{n} stops ▾"),
            };
            (GRADIENT, text, "Colour stops: several colours, and preset gradients".to_string())
        } else if self.tool == Tool::Text {
            (TEXT, "Text settings ▾".to_string(), "Styles, outlines, effects, shape and speech bubble".to_string())
        } else if self.tool == Tool::Panel {
            (super::letters::PANELS, "Panel settings ▾".to_string(), "Layouts, gaps, paper and frames".to_string())
        } else if !self.is_soft(self.tool) {
            return;
        } else if self.tool == Tool::Eraser {
            (BRUSH, "Settings ▾".to_string(), "Eraser settings: tip, stroke, pressure and tilt".to_string())
        } else {
            let name = &self.kit.brush().name;
            let tip = format!("Brush settings: {name}. Click for all of them");
            // The tool in front of it already carries the name of a brush that stands in the column or paints its own way.
            if self.shown_tool().1 == *name {
                (BRUSH, "Settings ▾".to_string(), tip)
            } else {
                let font = egui::TextStyle::Button.resolve(ui.style());
                (BRUSH, format!("{} ▾", crate::theme::elide(ui.painter(), name, &font, BRUSH_NAME_W, false)), tip)
            }
        };
        let r = crate::theme::icon_text_button(ui, "", &text, self.drop_open(ui.ctx(), panel), &tip);
        self.drop_button(&r, panel);
    }

    /// Sliders for these values of the brush the tool lays its paint with (Lasso fill borrows the Brush tool's). The
    /// eraser has no use for Flow and Stabilizer here: they are in its settings.
    fn brush_amounts(&mut self, ui: &mut egui::Ui, ids: &[Key]) {
        let eraser = self.tool == Tool::Eraser;
        let v = if self.tool == Tool::Lasso { &mut self.kit.brush_for_mut(Tool::Brush).vals } else { &mut self.tool_brush_mut().vals };
        for (id, name, unit, range, tip) in brush_values() {
            if !ids.contains(&id) || eraser && matches!(id, key::FLOW | key::STABILIZE) {
                continue;
            }
            let mut x = v.num(id);
            let tip = if id == key::SIZE { format!("{tip}{}", actions::hold_hint()) } else { tip.to_string() };
            if amount(ui, &mut x, range, name, unit, &tip) {
                v.set(id, x);
            }
        }
    }

    fn tolerance(&mut self, ui: &mut egui::Ui, tip: &str) {
        amount(ui, &mut self.opts.tol, 0.0..=100.0, "Tolerance", PERCENT, tip);
    }

    /// How a new selection meets the old one.
    fn mode_choice(&mut self, ui: &mut egui::Ui) {
        crate::theme::segmented_icons(
            ui,
            &mut self.pick.sel_mode,
            &[
                (SelMode::Replace, "select", "", "Replace: a new selection replaces the old one"),
                (SelMode::Add, "plus", "", "Add: a new selection joins the old one (hold Shift)"),
                (SelMode::Subtract, "minus", "", "Take away: a new selection is cut out of the old one (hold Alt)"),
                (SelMode::Intersect, "mask", "", "Intersect: keep only where both meet (hold Shift and Alt)"),
            ],
        );
    }

    fn tool_switches(&mut self, ui: &mut egui::Ui) {
        let t = self.tool;
        if t.spec().smooth || t == Tool::Lasso {
            let applies = t != Tool::Lasso || self.opts.lasso_fill;
            for_fill(ui, applies, |ui| switch(ui, &mut self.opts.smooth, "blend", "Smooth: anti-aliased edges. Off gives hard pixels"));
        }
        if self.paints().copies() {
            switch(ui, &mut self.opts.clone_aligned, "linked", "Aligned: each stroke goes on from where the last one stopped");
        }
        match t {
            Tool::Gradient => switch(ui, &mut self.opts.gdither, "grid", "Dither: ordered, for pixel art"),
            Tool::Flats => {
                let rubbing = self.opts.scribble == super::scribbles::Does::Rub;
                crate::theme::enabled_group(ui, !rubbing, "The scribbles always show while you rub them out", |ui| {
                    switch(ui, &mut self.opts.show_scribbles, "eye", "Show the scribbles while this tool is in hand");
                });
                let tip = "Follow the lines again, after you changed them (a new scribble does it too)";
                let update = |ui: &mut egui::Ui| crate::theme::icon_text_button(ui, "sync", "Update flats", false, tip).clicked();
                self.scribbles.again |=
                    crate::theme::enabled_group(ui, self.scribbles.there, "Scribble a colour over some lines first", update).inner;
            }
            Tool::Move => {
                let tip = "Auto-select layer: a press takes the topmost layer with paint under the pointer";
                switch(ui, &mut self.opts.move_auto, "select", tip);
                let tip = format!("Move, resize and turn this layer ({})", actions::tip(&actions::TRANSFORM));
                if crate::theme::icon_text_button(ui, "scale", "Transform", false, &tip).clicked() {
                    self.queued.push(actions::TRANSFORM.id);
                }
            }
            Tool::Lasso => {
                switch(ui, &mut self.opts.lasso_poly, "poly", "Polygon: click the corners; Enter or the first corner closes it");
                let tip = "Lasso fill: paint the closed loop with the main colour instead of selecting it";
                switch(ui, &mut self.opts.lasso_fill, "bucket", tip);
            }
            _ => {}
        }
        if self.takes_symmetry() {
            self.symmetry_bar(ui);
            let mut open = self.drop_open(ui.ctx(), SYMMETRY);
            let r = crate::theme::icon_toggle(ui, &mut open, "down", "Symmetry settings: kind, turns, axis angle and centre");
            self.drop_button(&r, SYMMETRY);
            switch(ui, &mut self.opts.wrap, "wrap", "Wrap: strokes that leave one edge come back on the other");
        }
        if t == Tool::Brush {
            switch(ui, &mut self.opts.paper, "paper", "Paper texture: every stroke catches on it");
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
