use super::*;
use eframe::egui::{Align2, Margin, Stroke, vec2};

impl Engine {
    /// Ctrl+Space: the Library slides over the viewport. It hides while you drag an asset out of it and closes when you drop.
    pub(super) fn content_drawer(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        if !self.xf.x.drawer || self.playing || self.xf.station != forge::Station::Stage {
            return;
        }
        if egui::DragAndDrop::has_any_payload(ctx) {
            self.xf.x.drawer_dragged = true;
            return;
        }
        if self.xf.x.drawer_dragged {
            self.xf.x.drawer_dragged = false;
            self.xf.x.drawer = false;
            return;
        }
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.xf.x.drawer = false;
            return;
        }
        let screen = ctx.content_rect();
        let width: f32 = (screen.width() * 0.62).clamp(520.0, 1100.0);
        let height: f32 = (screen.height() * 0.42).clamp(300.0, 460.0);
        let mut close = false;
        egui::Area::new(egui::Id::new("kiln_content_drawer"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -14.0))
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(theme::INK1)
                    .stroke(Stroke::new(1.0, theme::EMBER_DIM))
                    .corner_radius(12)
                    .inner_margin(Margin::same(12))
                    .shadow(egui::epaint::Shadow { offset: [0, 6], blur: 24, spread: 2, color: egui::Color32::from_black_alpha(160) })
                    .show(ui, |ui| {
                        ui.set_width(width);
                        ui.set_height(height);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Content drawer").size(13.0).strong().color(theme::BONE));
                            ui.label(
                                egui::RichText::new("Drag an asset into the scene. Esc or Ctrl+Space closes.")
                                    .size(12.0)
                                    .color(theme::BONE3),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if theme::quiet_button(ui, "Close drawer", "Esc").clicked() {
                                    close = true;
                                }
                            });
                        });
                        ui.separator();
                        self.library_tab(ui, acts);
                    });
            });
        if close {
            self.xf.x.drawer = false;
        }
    }
}
