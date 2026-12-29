//! The Filter panel: the settings of the adjustment or filter that is open, in Paint's dock tree while there is one. It
//! floats beside the picture when there is room there, or is a tab with the Layers, which wait meanwhile; from then on
//! it opens where the user last had it.
use super::adjust_ui::kind_tint;
use super::*;
use crate::theme::{self, size};
use crate::ui::dock::adaptive::Plan;
use crate::ui::dock::tree::{Drop, Side, Tree};

pub(super) const PANEL: &str = "filter";
/// How wide and tall it floats.
const FLOAT: egui::Vec2 = vec2(size::WINDOW_NARROW_W, size::CARD_H);
/// How many rows of settings stay in view.
const LEAST_ROWS: f32 = 4.0;

pub(super) fn least_body() -> f32 {
    size::HEADER + LEAST_ROWS * size::ROW + size::FOOTER
}

/// Where the panel floats without covering `picture`, both on screen: right of it, or left; None without room.
fn beside(canvas: ERect, picture: ERect) -> Option<[f32; 4]> {
    let need = FLOAT.x + 2.0 * size::INSET;
    let x = if canvas.right() - picture.right() >= need {
        canvas.right() - size::INSET - FLOAT.x
    } else if picture.left() - canvas.left() >= need + size::RULER {
        canvas.left() + size::RULER + size::INSET
    } else {
        return None;
    };
    let y = canvas.top() + size::RULER + size::INSET;
    Some([x, y, FLOAT.x, FLOAT.y.min(canvas.bottom() - size::INSET - y)])
}

/// Where the panel opens the first time.
fn home(tree: &Tree, free: Option<[f32; 4]>) -> Drop {
    match free {
        Some(at) => Drop::Float(at),
        None if tree.docked("layers") => Drop::Into("layers".into()),
        None => Drop::Edge(Side::Right),
    }
}

impl Paint {
    /// Keeps the docks in step with the open adjustment: brings its panel, cancels when the user closed the panel, and
    /// puts the panel away when nothing is open.
    pub(super) fn adjust_place(&mut self, ctx: &egui::Context, doc: &mut Option<Doc>) {
        let host = docks::host(ctx);
        let shown = docks::tree(ctx).shown(PANEL);
        match self.live.as_ref().map(|l| l.placed) {
            None if shown => host.put_away(ctx, docks::default_tree, PANEL),
            None => {}
            Some(true) if !shown => {
                if let Some(d) = doc {
                    self.adjust_cancel(d);
                }
            }
            Some(true) => {}
            Some(false) => {
                let free = beside(self.view.canvas_rect, self.picture_on_screen());
                host.bring(ctx, docks::default_tree, PANEL, |tree| home(tree, free));
                if let Some(live) = &mut self.live {
                    live.placed = true;
                }
            }
        }
    }

    /// The box around the picture on screen, turned as the view is.
    fn picture_on_screen(&self) -> ERect {
        let page = self.view.page_px;
        let corners = [(0.0, 0.0), (page.x, 0.0), (0.0, page.y), (page.x, page.y)].map(|(x, y)| self.to_screen(x, y));
        ERect::from_points(&corners)
    }

    /// The panel as a card over the canvas's corner while its dock is out of sight: hidden (Tab), or shut to an icon in
    /// a narrow window. The adjustment would hold the layer with nothing on screen to end it.
    pub(super) fn adjust_card(&mut self, ctx: &egui::Context, plan: &Plan) {
        if self.live.is_none() {
            return;
        }
        let canvas = self.view.canvas_rect;
        let at = pos2(canvas.right() - size::INSET - FLOAT.x, canvas.top() + size::RULER + size::INSET);
        docks::host(ctx).keep_in_sight(ctx, plan, PANEL, ERect::from_min_size(at, FLOAT), |ui| self.adjust_panel(ui));
    }

    /// The panel's body: the title row, the settings, and Reset, Cancel and Apply, which stay in view.
    pub(super) fn adjust_panel(&mut self, ui: &mut egui::Ui) {
        let Some((kind, target)) = self.live.as_ref().map(|l| (l.kind, l.target.clone())) else { return };
        ui.spacing_mut().item_spacing = vec2(size::GAP_S, size::GAP_M);
        // The switch is laid out first, from the right, so the title takes what is left and the layer's name shortens to
        // fit. Fixed height: a bare right_to_left layout takes all the height there is.
        let row = vec2(ui.available_width(), size::HEADER);
        ui.allocate_ui_with_layout(row, egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(l) = self.live.as_mut() {
                theme::kit::switch(ui, &mut l.preview, "Preview", "").on_hover_text("Show the change on the canvas");
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let (icon, _) = ui.allocate_exact_size(egui::Vec2::splat(size::ICON), Sense::hover());
                theme::glyph(ui.painter(), kind.icon(), icon.center(), kind_tint(kind));
                let name = egui::RichText::new(kind.name()).font(egui::FontId::new(theme::text::BODY, theme::semibold()));
                ui.add(egui::Label::new(name.color(theme::TEXT)).truncate());
                let on = egui::RichText::new(format!("on {target}")).color(theme::TEXT_MUTED);
                ui.add(egui::Label::new(on).truncate()).on_hover_text(&target);
            });
        });
        let rows = (ui.available_height() - size::FOOTER - size::GAP_M).max(size::ROW);
        egui::ScrollArea::vertical().id_salt("paint_filter_rows").auto_shrink([false, false]).max_height(rows).show(ui, |ui| {
            self.adjust_body(ui, kind);
        });
        let mut act = None;
        ui.horizontal(|ui| {
            if theme::icon_btn(ui, "reset", "Reset: put these settings back to how they started").clicked() {
                self.adjust.reset(kind);
            }
            if theme::btn_icon(ui, "close", "Cancel").on_hover_text("Close and put every pixel back (Esc)").clicked() {
                act = Some(false);
            }
            let on = if target.is_empty() { "the layer" } else { &target };
            if theme::primary_button(ui, "apply", "Apply", &format!("Bake the change into {on}, as one undo step (Enter)")).clicked() {
                act = Some(true);
            }
        });
        if let Some(live) = self.live.as_mut().filter(|_| act.is_some()) {
            live.act = act;
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/adjust_panel/tests.rs"]
mod tests;
