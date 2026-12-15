use super::lasso::{self, SelMode};
use super::ops::Img;
use super::*;

/// Half the selection bar's width, to keep it inside the canvas area.
const SEL_BAR_HALF_W: f32 = 260.0;

/// What a button of the bar under the selection asks for.
enum Act {
    Fill,
    Transform,
    Invert,
    Grow,
    Shrink,
    Feather,
    Deselect,
}

impl Paint {
    /// The buttons of the selection tools that say how a new selection joins the old one (QA-0152). Shift and Alt
    /// do the same for one drag.
    pub(super) fn mode_buttons(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            let modes = [
                (SelMode::Replace, "select", "Replace", "A new selection replaces the old one"),
                (SelMode::Add, "plus", "Add", "A new selection joins the old one (hold Shift)"),
                (SelMode::Subtract, "minus", "Take away", "A new selection is cut out of the old one (hold Alt)"),
                (SelMode::Intersect, "mask", "Intersect", "Keep only where the old and the new selection meet (hold Shift and Alt)"),
            ];
            for (mode, icon, label, tip) in modes {
                if crate::theme::icon_text_button(ui, icon, label, self.sel_mode == mode, tip).clicked() {
                    self.sel_mode = mode;
                }
            }
        });
    }

    /// The pixel counts that Feather, Grow and Shrink use.
    pub(super) fn edge_fields(&mut self, ui: &mut egui::Ui) {
        super::tool_panel::field(ui, "Feather", |ui| {
            ui.add(crate::theme::drag_value(&mut self.feather).range(1..=200).suffix(" px"));
        });
        super::tool_panel::field(ui, "Grow / shrink", |ui| {
            ui.add(crate::theme::drag_value(&mut self.resize_by).range(1..=200).suffix(" px"));
        });
    }

    /// The pill bar under the selection (QA-0181): Fill, Transform, Deselect, Invert, Grow and Shrink, with Feather and
    /// the pixel amounts in its More menu, so none of it needs a menu bar.
    pub(super) fn sel_bar(&mut self, ctx: &egui::Context, doc: &mut Option<Doc>) {
        use crate::theme::size;
        let (Some(d), Some(s)) = (doc.as_mut(), self.sel) else { return };
        if self.xform.is_some() || self.drag.is_some() || !matches!(self.tool, Tool::Select | Tool::Lasso | Tool::Wand) {
            return;
        }
        let (a, b) = (self.to_screen(s.x as f32, s.y as f32), self.to_screen((s.x + s.w) as f32, (s.y + s.h) as f32));
        let view = self.canvas_rect;
        let tall = size::TOOL_BUTTON + size::GAP_M;
        let below = b.y + size::GAP_M;
        // Under the selection, or above it when the picture's edge is in the way; always inside the canvas.
        let y = if below + tall < view.bottom() { below } else { (a.y - tall - size::GAP_M).max(view.top() + size::GAP_M) };
        let half = SEL_BAR_HALF_W;
        let x = ((a.x + b.x) / 2.0).clamp(view.left() + half, (view.right() - half).max(view.left() + half));
        let mut act = None;
        egui::Area::new(egui::Id::unique("paint_sel_bar"))
            .order(egui::Order::Middle)
            .pivot(egui::Align2::CENTER_TOP)
            .fixed_pos(pos2(x, y))
            .show(ctx, |ui| {
                crate::theme::bar_card()
                    .outer_margin(egui::Margin::ZERO)
                    .inner_margin(egui::Margin::same(size::GAP_S as i8))
                    .corner_radius(egui::CornerRadius::same((size::TOOL_BUTTON / 2.0) as u8))
                    .show(ui, |ui| {
                        // Flat buttons on the pill: only hover and press fill them.
                        let rest = &mut ui.visuals_mut().widgets.inactive;
                        rest.weak_bg_fill = egui::Color32::TRANSPARENT;
                        rest.bg_stroke = egui::Stroke::NONE;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = size::GAP_S;
                            use crate::theme::{GROUP_2, GROUP_4, GROUP_5, GROUP_6};
                            let tip_transform = format!("Move, resize and turn what is selected ({})", actions::tip(&actions::TRANSFORM));
                            let tip_deselect = format!("Clear the selection ({} or Esc)", actions::tip(&actions::DESELECT));
                            let items = [
                                (Act::Fill, "bucket", GROUP_4, "Fill", "Paint the selection with the main colour"),
                                (Act::Transform, "scale", GROUP_5, "Transform", &tip_transform),
                                (Act::Deselect, "close", GROUP_2, "Deselect", &tip_deselect),
                                (Act::Invert, "hole", GROUP_6, "Invert", "Select everything that is not selected now"),
                                (Act::Grow, "grow", GROUP_6, "Grow", "Make the selection bigger by the Grow / shrink amount"),
                                (Act::Shrink, "fit", GROUP_6, "Shrink", "Make the selection smaller by the Grow / shrink amount"),
                            ];
                            for (what, icon, tint, label, tip) in items {
                                if crate::theme::btn_icon(ui, icon, tint, label).on_hover_text(tip).clicked() {
                                    act = Some(what);
                                }
                            }
                            crate::theme::icon_menu(ui, "menu", "More: Feather, and how many pixels Grow, Shrink and Feather use", |ui| {
                                if crate::theme::btn_icon(ui, "liquid", GROUP_6, "Feather")
                                    .on_hover_text("Soften the edge by the Feather amount")
                                    .clicked()
                                {
                                    act = Some(Act::Feather);
                                    ui.close();
                                }
                                ui.separator();
                                self.edge_fields(ui);
                            });
                        });
                    });
            });
        match act {
            Some(Act::Fill) => self.fill_selection(d),
            Some(Act::Transform) => self.start_transform(d),
            Some(Act::Invert) => self.sel_invert(d),
            Some(Act::Grow) => self.sel_resize(d, self.resize_by),
            Some(Act::Shrink) => self.sel_resize(d, -self.resize_by),
            Some(Act::Feather) => self.sel_feather(d),
            Some(Act::Deselect) => self.deselect(),
            None => {}
        }
    }

    /// Invert: what the selection leaves out (shared by the selection bar and the Edit menu).
    pub(super) fn sel_invert(&mut self, doc: &Doc) {
        let shape = self.base_shape().and_then(|s| s.inverted(doc.buf.w, doc.buf.h));
        self.reshape(shape);
    }

    /// Grow (`by` > 0) or Shrink (`by` < 0) the selection by `by` pixels.
    pub(super) fn sel_resize(&mut self, doc: &Doc, by: i32) {
        let shape = self.base_shape().and_then(|s| s.resized(by, doc.buf.w, doc.buf.h));
        self.reshape(shape);
    }

    /// Feather: soften the selection's edge by the Feather amount.
    pub(super) fn sel_feather(&mut self, doc: &Doc) {
        let shape = self.base_shape().and_then(|s| s.feathered(self.feather, doc.buf.w, doc.buf.h));
        self.reshape(shape);
    }

    /// The band `width` pixels wide inside the selection's edge: what Border selects and Stroke paints. None with
    /// no selection.
    pub(super) fn sel_band(&self, doc: &Doc, width: i32) -> Option<lasso::Shape> {
        let base = self.base_shape()?;
        let outer = base.resized(width, doc.buf.w, doc.buf.h)?;
        match base.resized(-width, doc.buf.w, doc.buf.h) {
            Some(inner) => lasso::Shape::combine(&outer, &inner, lasso::SelMode::Subtract),
            None => Some(outer),
        }
    }

    /// Makes `shape` the selection; nothing left means nothing selected.
    pub(super) fn reshape(&mut self, shape: Option<lasso::Shape>) {
        self.float = None;
        if shape.is_none() {
            self.status = "Nothing is left selected".into();
        }
        self.sel = shape.as_ref().map(|s| s.area);
        self.shape = shape;
    }

    /// Paints the selection with the main colour; a soft edge paints less towards its outside.
    pub(super) fn fill_selection(&mut self, doc: &mut Doc) {
        let Some(area) = self.sel else { return };
        let shape = self.active_shape();
        self.fill_shape(doc, area, shape);
    }

    /// Lasso fill (QA-0190): paints the loop with the main colour, inside the selection when there is one, and leaves the selection as it was.
    pub(super) fn lasso_fill(&mut self, doc: &mut Doc, loop_shape: Option<lasso::Shape>) {
        let held = self.active_shape().or_else(|| self.sel.and_then(lasso::Shape::from_rect));
        let Some(shape) = loop_shape.and_then(|s| s.kept_inside(held.as_ref())) else { return };
        let area = shape.area;
        self.fill_shape(doc, area, Some(shape));
    }

    /// Edit > Stroke selection: paints the band `resize_by` pixels wide inside the selection's edge with the main colour.
    pub(super) fn stroke_selection(&mut self, doc: &mut Doc) {
        let Some(band) = self.sel_band(doc, self.resize_by) else { return };
        self.fill_shape(doc, band.area, Some(band));
    }

    /// Paints `shape` (within `area`) with the main colour, one undo step.
    pub(super) fn fill_shape(&mut self, doc: &mut Doc, area: super::buf::Rect, shape: Option<lasso::Shape>) {
        if self.refuse_folder(doc) || self.refuse_locked(doc) {
            return;
        }
        let area = area.clip(doc.buf.w, doc.buf.h);
        if area.is_empty() {
            return;
        }
        let c = self.paint_colour(1);
        let d = lasso::Shape::fill_pixels(shape.as_ref(), area, c);
        doc.buf.guard = None;
        doc.buf.begin();
        lasso::stamp(&mut doc.buf, &Img { w: area.w, h: area.h, d }, area.x, area.y);
        if doc.buf.end() {
            doc.stack.wrote();
            Self::mark_changed(doc);
        }
    }
}
