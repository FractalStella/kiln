use super::lasso;
use super::ops::Img;
use super::*;
use crate::gfx::brush::settings::key;

/// Half the selection bar's width, to keep it inside the canvas area.
const SEL_BAR_HALF_W: f32 = 260.0;

/// A word and then its control, the control at the right edge.
fn field(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).color(crate::theme::TEXT_SECONDARY));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add);
    });
}

/// The widest the More menu gets: its amounts stand at the right end, so without this it takes the menu's whole room.
const MENU_W: f32 = 200.0;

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
    /// The pixel counts that Feather, Grow and Shrink use.
    pub(super) fn edge_fields(&mut self, ui: &mut egui::Ui) {
        field(ui, "Feather", |ui| {
            ui.add(crate::theme::drag_value(&mut self.pick.feather).range(1..=200).suffix(" px"));
        });
        field(ui, "Grow / shrink", |ui| {
            ui.add(crate::theme::drag_value(&mut self.pick.resize_by).range(1..=200).suffix(" px"));
        });
    }

    /// The pill bar under the selection (QA-0181): Fill, Transform, Deselect, Invert, Grow and Shrink, with Feather and
    /// the pixel amounts in its More menu, so none of it needs a menu bar.
    pub(super) fn sel_bar(&mut self, ctx: &egui::Context, doc: &mut Option<Doc>) {
        use crate::theme::size;
        let (Some(d), Some(s)) = (doc.as_mut(), self.pick.sel) else { return };
        // The Filter panel sits over the same corner and holds the canvas, so the bar waits for it (QA F19).
        if self.pick.xform.is_some() || self.live.is_some() || self.drag.is_some() || !self.tool.selects() {
            return;
        }
        let (a, b) = (self.to_screen(s.x as f32, s.y as f32), self.to_screen((s.x + s.w) as f32, (s.y + s.h) as f32));
        let view = self.view.canvas_rect;
        let tall = size::TOOL_BUTTON + size::GAP_M;
        let floor = view.bottom() - size::GAP_M;
        let (top, bottom) = (a.y.max(view.top()), b.y.min(floor));
        let below = bottom + size::GAP_M;
        let above = top - tall - size::GAP_M;
        // Just under the selection; above it when the floor is in the way; inside its lower edge when it fills the view.
        let y = if below + tall <= floor {
            below
        } else if above >= view.top() + size::GAP_M {
            above
        } else {
            (bottom - tall - size::GAP_M).max(view.top() + size::GAP_M).min(floor - tall)
        };
        let half = SEL_BAR_HALF_W;
        let x = ((a.x + b.x) / 2.0).clamp(view.left() + half, (view.right() - half).max(view.left() + half));
        let mut act = None;
        egui::Area::new(egui::Id::unique("paint_sel_bar"))
            .order(egui::Order::Middle)
            .pivot(egui::Align2::CENTER_TOP)
            .fixed_pos(pos2(x, y))
            .constrain_to(view)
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
                            let tip_transform = actions::with_keys("Move, resize and turn what is selected", &actions::TRANSFORM);
                            let tip_fill = actions::with_keys("Paint the selection with the main colour", &actions::FILL);
                            let tip_deselect = actions::with_keys_or_esc("Clear the selection", &actions::DESELECT);
                            let items = [
                                (Act::Fill, "bucket", "Fill", tip_fill.as_str()),
                                (Act::Transform, "scale", "Transform", tip_transform.as_str()),
                                (Act::Deselect, "deselect", "Deselect", tip_deselect.as_str()),
                                (Act::Invert, "invert", "Invert selection", "Select everything that is not selected now"),
                                (Act::Grow, "grow", "Grow", "Make the selection bigger by the Grow / shrink amount"),
                                (Act::Shrink, "shrink", "Shrink", "Make the selection smaller by the Grow / shrink amount"),
                            ];
                            for (what, icon, label, tip) in items {
                                if crate::theme::btn_icon(ui, icon, label).on_hover_text(tip).clicked() {
                                    act = Some(what);
                                }
                            }
                            crate::ui::menu::icon(ui, "dots", "More: Feather, and how many pixels Grow, Shrink and Feather use", |ui| {
                                ui.set_max_width(MENU_W);
                                if crate::ui::menu::item(ui, "liquid", "Feather")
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
            Some(Act::Grow) => self.sel_resize(d, self.pick.resize_by),
            Some(Act::Shrink) => self.sel_resize(d, -self.pick.resize_by),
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
        let shape = self.base_shape().and_then(|s| s.feathered(self.pick.feather, doc.buf.w, doc.buf.h));
        self.reshape(shape);
    }

    /// The band `width` pixels wide inside the selection's edge: what Border selects and Stroke paints. None with
    /// no selection.
    pub(super) fn sel_band(&self, doc: &Doc, width: i32) -> Option<lasso::Shape> {
        self.base_shape()?.band(width, doc.buf.w, doc.buf.h)
    }

    /// Makes `shape` the selection; nothing left means nothing selected.
    pub(super) fn reshape(&mut self, shape: Option<lasso::Shape>) {
        self.sel_edit();
        self.pick.float = None;
        if shape.is_none() {
            self.status = "Nothing is left selected".into();
        }
        self.pick.sel = shape.as_ref().map(|s| s.area);
        self.pick.shape = shape;
    }

    /// Paints the selection with the main colour; a soft edge paints less towards its outside.
    pub(super) fn fill_selection(&mut self, doc: &mut Doc) {
        let Some(area) = self.pick.sel else { return };
        let shape = self.active_shape();
        self.fill_shape(doc, area, shape);
    }

    /// Lasso fill (QA-0190): paints the loop with the main colour, inside the selection when there is one, and leaves the selection as it was.
    pub(super) fn lasso_fill(&mut self, doc: &mut Doc, loop_shape: Option<lasso::Shape>) {
        let held = self.active_shape().or_else(|| self.pick.sel.and_then(lasso::Shape::from_rect));
        let Some(shape) = loop_shape.and_then(|s| s.kept_inside(held.as_ref())) else { return };
        let area = shape.area;
        let opacity = self.kit.brush().vals.num(key::OPACITY) / super::strokes::BRUSH_FULL;
        self.fill_shape_at(doc, area, Some(shape), opacity);
    }

    /// Edit > Stroke selection: paints the band `resize_by` pixels wide inside the selection's edge with the main colour.
    pub(super) fn stroke_selection(&mut self, doc: &mut Doc) {
        let Some(band) = self.sel_band(doc, self.pick.resize_by) else { return };
        self.fill_shape(doc, band.area, Some(band));
    }

    /// Paints `shape` (within `area`) with the main colour, one undo step.
    pub(super) fn fill_shape(&mut self, doc: &mut Doc, area: super::buf::Rect, shape: Option<lasso::Shape>) {
        self.fill_shape_at(doc, area, shape, 1.0);
    }

    /// `fill_shape` with the paint laid at `opacity` (0 to 1) of the colour's own: Lasso fill uses the brush's Opacity.
    fn fill_shape_at(&mut self, doc: &mut Doc, area: super::buf::Rect, shape: Option<lasso::Shape>, opacity: f32) {
        if self.refuse(doc, layers::Edit::Paint) {
            return;
        }
        let area = area.clip(doc.buf.w, doc.buf.h);
        if area.is_empty() {
            return;
        }
        let mut c = self.paint_colour(1);
        c[3] = (c[3] as f32 * opacity.clamp(0.0, 1.0)).round() as u8;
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
