//! Paint's Colour panel (QA-0006): a colour wheel docked above the layers, as in the usual paint programs. The
//! popover on the tool column's swatches stays; both edit the same two colours.

use super::{Paint, ops};
use crate::theme::colour_wheel::{self, Shape};
use crate::ui::egui_util::rgb as c32;
use eframe::egui;

/// The wheel's largest size; it shrinks with a narrow panel.
const WHEEL_MAX: f32 = 220.0;
const SWATCH: f32 = 28.0;

impl Paint {
    pub(super) fn colour_panel(&mut self, ui: &mut egui::Ui) {
        crate::theme::section(ui, "Colour");
        let n = if self.edit2 { 2 } else { 1 };
        let cur = if self.edit2 { self.c2 } else { self.c1 };
        // The colour changed elsewhere (picker, palette, popover): follow it, keeping the hue when it is a grey.
        if colour_wheel::rgb_from_hsv(self.wheel_hsv) != cur {
            let hsv = colour_wheel::hsv_from_rgb(cur);
            self.wheel_hsv = if hsv[1] == 0.0 || hsv[2] == 0.0 { [self.wheel_hsv[0], hsv[1], hsv[2]] } else { hsv };
        }
        let size = ui.available_width().min(WHEEL_MAX);
        ui.vertical_centered(|ui| {
            if colour_wheel::wheel(ui, &mut self.wheel_hsv, self.wheel, size) {
                self.set_color(n, colour_wheel::rgb_from_hsv(self.wheel_hsv));
            }
        });
        ui.horizontal(|ui| {
            for (second, c, name) in [(false, self.c1, "Brush colour (left mouse)"), (true, self.c2, "Second colour (right mouse)")] {
                let (rect, r) = ui.allocate_exact_size(egui::vec2(SWATCH, SWATCH), egui::Sense::click());
                let on = self.edit2 == second;
                ui.painter().rect_filled(rect.shrink(3.0), 3.0, c32(c));
                let ring = if on { crate::theme::ACCENT } else { crate::theme::BORDER };
                ui.painter().rect_stroke(
                    rect.shrink(1.0),
                    4.0,
                    egui::Stroke::new(if on { 2.0 } else { 1.0 }, ring),
                    egui::StrokeKind::Inside,
                );
                if r.on_hover_text(format!("{name}: the wheel edits it")).clicked() {
                    self.edit2 = second;
                }
            }
            if crate::theme::icon_btn(ui, "mirror", "Swap the brush colour and the second colour (X)").clicked() {
                self.swap_colors();
            }
            let hex = if self.edit2 { &mut self.hex2 } else { &mut self.hex1 };
            let r = ui.add(egui::TextEdit::singleline(hex).desired_width(70.0).hint_text("#ff7a2e")).on_hover_text("The colour as hex");
            if r.lost_focus() {
                let h = hex.clone();
                self.set_color(n, ops::hex2rgb(&h).unwrap_or(cur));
            }
        });
        ui.horizontal(|ui| {
            let mut shape = self.wheel;
            crate::theme::segmented(
                ui,
                &mut shape,
                &[(Shape::Square, "▢", "Square inside the hue ring"), (Shape::Triangle, "△", "Triangle inside the hue ring")],
            );
            self.wheel = shape;
        });
        ui.add_space(4.0);
    }
}
