//! Paint's Colour panel (QA-0006): a colour wheel docked above the layers, as in the usual paint programs. The
//! popover on the tool column's swatches stays; both edit the same two colours.

use super::{Paint, ops};
use crate::theme::colour_wheel::{self, Shape};
use crate::ui::egui_util::rgb as c32;
use eframe::egui;

/// The wheel's largest size; it shrinks with a narrow or short dock.
const WHEEL_MAX: f32 = 220.0;
const SWATCH: f32 = 28.0;
/// The least the wheel shrinks to, and the height kept under it for the swatches, hex field and shape toggle.
const WHEEL_MIN: f32 = 80.0;
const BELOW_WHEEL: f32 = 80.0;
/// The second swatch swaps it with the brush colour, as the swap button and X do.
pub(super) const SECOND_COLOUR_TIP: &str = "Second colour (right mouse). Click to swap it with the brush colour (X)";
/// One square of the checkerboard that shows the transparent colour.
const CHECK: f32 = 5.0;
const SWATCH_ROUND: f32 = 3.0;

/// A colour swatch, or a checkerboard when the colour is set to transparent (QA-0045).
pub(super) fn swatch(p: &egui::Painter, rect: egui::Rect, colour: [u8; 3], clear: bool) {
    if clear {
        crate::ui::canvas2d::checker_with(p, rect, CHECK, crate::theme::TEXT_MUTED, crate::theme::SURFACE_RAISED);
    } else {
        p.rect_filled(rect, SWATCH_ROUND, c32(colour));
        // A thin light edge on dark colours and a dark one on light colours, so the swatch shows on the dark dock (QA-0159).
        let lum = (0.299 * f32::from(colour[0]) + 0.587 * f32::from(colour[1]) + 0.114 * f32::from(colour[2])) / 255.0;
        let edge = if lum < 0.5 { crate::theme::a(crate::theme::TEXT, 140) } else { crate::theme::a(crate::theme::BACKGROUND, 110) };
        p.rect_stroke(rect, SWATCH_ROUND, egui::Stroke::new(1.0, edge), egui::StrokeKind::Inside);
    }
}

impl Paint {
    pub(super) fn colour_panel(&mut self, ui: &mut egui::Ui) {
        crate::theme::section(ui, "Colour");
        let n = 1;
        let cur = self.c1;
        // The colour changed elsewhere (picker, palette, popover): follow it, keeping the hue when it is a grey.
        if colour_wheel::rgb_from_hsv(self.wheel_hsv) != cur {
            let hsv = colour_wheel::hsv_from_rgb(cur);
            self.wheel_hsv = if hsv[1] == 0.0 || hsv[2] == 0.0 { [self.wheel_hsv[0], hsv[1], hsv[2]] } else { hsv };
        }
        let size = ui.available_width().min(WHEEL_MAX).min((ui.available_height() - BELOW_WHEEL).max(WHEEL_MIN));
        ui.vertical_centered(|ui| {
            if colour_wheel::wheel(ui, &mut self.wheel_hsv, self.wheel, size) {
                self.set_color(n, colour_wheel::rgb_from_hsv(self.wheel_hsv));
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (second, c, name) in [(false, self.c1, "Brush colour (left mouse): the wheel edits it"), (true, self.c2, SECOND_COLOUR_TIP)]
            {
                let (rect, r) = ui.allocate_exact_size(egui::vec2(SWATCH, SWATCH), egui::Sense::click());
                // The wheel always edits the brush colour, the one the left mouse paints with; the second colour is swapped in.
                let on = !second;
                swatch(ui.painter(), rect.shrink(3.0), c, self.clear[usize::from(second)]);
                let ring = if on { crate::theme::ACCENT } else { crate::theme::BORDER };
                ui.painter().rect_stroke(
                    rect.shrink(1.0),
                    4.0,
                    egui::Stroke::new(if on { 2.0 } else { 1.0 }, ring),
                    egui::StrokeKind::Inside,
                );
                if r.on_hover_text(name).clicked() && second {
                    self.swap_colors();
                }
            }
            if crate::theme::icon_btn(ui, "switch", "Swap the brush colour and the second colour (X)").clicked() {
                self.swap_colors();
            }
            self.clear_button(ui);
            let hex = &mut self.hex1;
            let r = ui.add(egui::TextEdit::singleline(hex).desired_width(70.0).hint_text("#ff7a2e")).on_hover_text("The colour as hex");
            if r.lost_focus() {
                let h = hex.clone();
                self.set_color(n, ops::hex2rgb(&h).unwrap_or(cur));
            }
        });
        ui.horizontal(|ui| self.wheel_shape(ui));
        ui.add_space(4.0);
    }

    /// The colour wheel's inner shape, in the Colour dock and in its dock menu (QA-0125).
    pub(super) fn wheel_shape(&mut self, ui: &mut egui::Ui) {
        let mut shape = self.wheel;
        crate::theme::segmented(
            ui,
            &mut shape,
            &[(Shape::Square, "▢", "Square inside the hue ring"), (Shape::Triangle, "△", "Triangle inside the hue ring")],
        );
        self.wheel = shape;
    }

    /// A checkerboard swatch beside the two colours: it sets the brush colour to transparent, so every brush
    /// and tool erases with it (QA-0045).
    pub(super) fn clear_button(&mut self, ui: &mut egui::Ui) {
        let (n, on) = (1, self.clear[0]);
        let (rect, r) = ui.allocate_exact_size(egui::vec2(SWATCH, SWATCH), egui::Sense::click());
        swatch(ui.painter(), rect.shrink(6.0), [0; 3], true);
        let ring = if on { crate::theme::ACCENT } else { crate::theme::BORDER };
        ui.painter().rect_stroke(rect.shrink(5.0), SWATCH_ROUND, egui::Stroke::new(1.0, ring), egui::StrokeKind::Outside);
        let tip = "Make the brush colour transparent: every brush and tool erases with it";
        if r.on_hover_text(tip).clicked() {
            self.set_clear(n);
        }
    }
}
