//! Paint's Colour panel (QA-0006): a colour wheel docked above the layers, as in the usual paint programs. The
//! popover on the tool column's swatches stays; both edit the same two colours.

use super::{Paint, ops};
use crate::theme::colour_wheel::{self, Shape};
use crate::theme::{GROUP_2, GROUP_4};
use crate::ui::egui_util::rgb as c32;
use eframe::egui;

/// The wheel's largest size, and its share of the dock's width (the colours and hex sit beside it).
const WHEEL_MAX: f32 = 160.0;
const WHEEL_SHARE: f32 = 0.42;
const HEX_W: f32 = 72.0;
const SWATCH: f32 = 28.0;
/// The least the wheel shrinks to.
const WHEEL_MIN: f32 = 80.0;
/// The second swatch swaps it with the brush colour, as the swap button and X do.
pub(super) const SECOND_COLOUR_TIP: &str = "Second colour (right mouse). Click to swap it with the brush colour (X)";
/// One square of the checkerboard that shows the transparent colour.
const CHECK: f32 = 5.0;
const SWATCH_ROUND: f32 = 3.0;

/// A colour swatch, or a checkerboard when the colour is set to transparent (QA-0045).
pub(super) fn swatch(p: &egui::Painter, rect: egui::Rect, colour: [u8; 3], clear: bool) {
    if clear {
        crate::ui::canvas2d::checker_with(p, rect, CHECK, crate::theme::TEXT_MUTED, crate::theme::CONTROL);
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
        let n = 1;
        let cur = self.c1;
        // The colour changed elsewhere (picker, palette, popover): follow it, keeping the hue when it is a grey.
        if colour_wheel::rgb_from_hsv(self.wheel_hsv) != cur {
            let hsv = colour_wheel::hsv_from_rgb(cur);
            self.wheel_hsv = if hsv[1] == 0.0 || hsv[2] == 0.0 { [self.wheel_hsv[0], hsv[1], hsv[2]] } else { hsv };
        }
        // The mockup's Colour tab: the wheel at the left, the two colours, hex and wheel shape beside it; the sliders
        // are the Sliders tab and the palette goes under it (docs/design/paint-ui/redesign/Main.png).
        let size = (ui.available_width() * WHEEL_SHARE).clamp(WHEEL_MIN, WHEEL_MAX);
        ui.horizontal_top(|ui| {
            if colour_wheel::wheel(ui, &mut self.wheel_hsv, self.wheel, size) {
                self.set_color(n, colour_wheel::rgb_from_hsv(self.wheel_hsv));
            }
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    for (second, c, name) in
                        [(false, self.c1, "Brush colour (left mouse): the wheel edits it"), (true, self.c2, SECOND_COLOUR_TIP)]
                    {
                        let (rect, r) = ui.allocate_exact_size(egui::vec2(SWATCH, SWATCH), egui::Sense::click());
                        // The wheel always edits the brush colour, the one the left mouse paints with; the second colour is swapped in.
                        let on = !second;
                        swatch(ui.painter(), rect.shrink(3.0), c, self.clear[usize::from(second)]);
                        let ring = if on { crate::theme::ACCENT } else { crate::theme::SEPARATOR };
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
                });
                let hex = &mut self.hex1;
                let r = ui
                    .add(
                        egui::TextEdit::singleline(hex)
                            .font(egui::FontId::monospace(crate::theme::text::SMALL))
                            .desired_width(ui.available_width().min(HEX_W))
                            .hint_text("#ff7a2e"),
                    )
                    .on_hover_text("The colour as hex");
                if r.lost_focus() {
                    let h = hex.clone();
                    self.set_color(n, ops::hex2rgb(&h).unwrap_or(cur));
                }
                ui.horizontal(|ui| self.wheel_shape(ui));
                ui.horizontal(|ui| {
                    if crate::theme::icon_btn(ui, "switch", "Swap the brush colour and the second colour (X)").clicked() {
                        self.swap_colors();
                    }
                    self.clear_button(ui);
                });
            });
        });
    }

    /// The Colour dock's Sliders tab: the sliders, the colours that go with the hue and the recent colours.
    pub(super) fn sliders_page(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().id_salt("paint_colour_details").auto_shrink([false, false]).show(ui, |ui| self.colour_details(ui));
    }

    /// Typed sliders for the brush colour in HSV and RGB (double-click a bar to type a value), the colours that go with
    /// its hue, and the recent colours (QA-0171, QA-0200).
    pub(super) fn colour_details(&mut self, ui: &mut egui::Ui) {
        let (h0, s0, v0) = (self.wheel_hsv[0] * 360.0, self.wheel_hsv[1] * 100.0, self.wheel_hsv[2] * 100.0);
        let (mut h, mut s, mut v) = (h0, s0, v0);
        ui.add(crate::theme::BarSlider::new(&mut h, 0.0..=360.0, "Hue").icon("sparkle", GROUP_2).suffix("°"));
        ui.add(crate::theme::BarSlider::new(&mut s, 0.0..=100.0, "Saturation").icon("fog", GROUP_2).suffix(" %"));
        ui.add(crate::theme::BarSlider::new(&mut v, 0.0..=100.0, "Value").icon("light", GROUP_2).suffix(" %"));
        if (h, s, v) != (h0, s0, v0) {
            self.wheel_hsv = [h / 360.0, s / 100.0, v / 100.0];
            let c = colour_wheel::rgb_from_hsv(self.wheel_hsv);
            self.set_color(1, c);
        }
        let cur = self.c1.map(f32::from);
        let [mut r, mut g, mut b] = cur;
        ui.add(crate::theme::BarSlider::new(&mut r, 0.0..=255.0, "Red").icon("paint", GROUP_4));
        ui.add(crate::theme::BarSlider::new(&mut g, 0.0..=255.0, "Green").icon("paint", GROUP_4));
        ui.add(crate::theme::BarSlider::new(&mut b, 0.0..=255.0, "Blue").icon("paint", GROUP_4));
        if [r, g, b] != cur {
            let to_byte = |x: f32| x.round().clamp(0.0, 255.0) as u8;
            self.set_color(1, [to_byte(r), to_byte(g), to_byte(b)]);
        }
        ui.label(egui::RichText::new("Harmony").small().color(crate::theme::TEXT_MUTED));
        let mut scheme = self.harmony;
        crate::theme::segmented(
            ui,
            &mut scheme,
            &[
                (0, "Pair", "Complement: the hue across the wheel"),
                (1, "Near", "Analogous: the hues either side"),
                (2, "Triad", "Triad: three hues evenly spaced"),
                (3, "Split", "Split complement: the two hues beside the opposite"),
            ],
        );
        self.harmony = scheme;
        let offsets: &[f32] = match self.harmony {
            0 => &[0.5],
            1 => &[-1.0 / 12.0, 1.0 / 12.0],
            2 => &[1.0 / 3.0, 2.0 / 3.0],
            _ => &[5.0 / 12.0, 7.0 / 12.0],
        };
        let [hue, sat, val] = self.wheel_hsv;
        let harmony: Vec<[u8; 3]> = offsets.iter().map(|o| colour_wheel::rgb_from_hsv([(hue + o).rem_euclid(1.0), sat, val])).collect();
        let (pick, _) = Self::swatches(ui, &harmony, false, true, 22.0);
        if let Some((n, c)) = pick {
            self.set_color(n, c);
        }
        if !self.recent.is_empty() {
            ui.label(egui::RichText::new("Recent").small().color(crate::theme::TEXT_MUTED));
            let (pick, _) = Self::swatches(ui, &self.recent.clone(), false, true, 16.0);
            if let Some((n, c)) = pick {
                self.set_color(n, c);
            }
        }
    }

    /// The colour wheel's inner shape, in the Colour dock (QA-0125).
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
        swatch(ui.painter(), rect.shrink(3.0), [0; 3], true);
        let ring = if on { crate::theme::ACCENT } else { crate::theme::SEPARATOR };
        ui.painter().rect_stroke(rect.shrink(1.0), SWATCH_ROUND, egui::Stroke::new(1.0, ring), egui::StrokeKind::Inside);
        let tip = "Make the brush colour transparent: every brush and tool erases with it";
        if r.on_hover_text(tip).clicked() {
            self.set_clear(n);
        }
    }
}
