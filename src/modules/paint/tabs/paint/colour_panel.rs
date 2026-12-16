//! Paint's Colour dock (QA-0006): a big colour wheel, the two colours and the hex under it, then the palette and the
//! folded sliders, as in the usual paint programs. Swatches and Sliders were tabs of their own; they are sections here.
//! The popover on the tool column's swatches stays; both edit the same two colours.

use super::{Doc, Paint, ops};
use crate::theme::colour_wheel::{self, Shape};
use crate::theme::size;
use crate::theme::{GROUP_2, GROUP_4};
use crate::ui::egui_util::rgb as c32;
use eframe::egui;

/// The colour row's swatches and buttons; the hex field takes the rest of the row.
const SWATCH: f32 = 28.0;
/// The least the wheel shrinks to.
const WHEEL_MIN: f32 = 80.0;
/// Room kept under the wheel when the dock is short: the colour row, the Palette header and one row of swatches, and
/// the Sliders header, so they stay in view without scrolling.
const BELOW_WHEEL: f32 = SWATCH + size::ROW * 3.0 + size::GAP_M * 3.0;
/// The palette's swatches are about this size; their size is worked out so a row fills the dock width.
const PALETTE_SWATCH: f32 = 24.0;
const PALETTE_GAP: f32 = 2.0;
/// The second swatch swaps it with the brush colour, as X does.
pub(super) const SECOND_COLOUR_TIP: &str = "Second colour (right mouse). Click to swap it with the brush colour (X)";
/// One square of the checkerboard that shows the transparent colour.
const CHECK: f32 = 5.0;
const SWATCH_ROUND: f32 = 3.0;

/// A colour swatch, or a checkerboard when the colour is set to transparent (QA-0045).
pub(super) fn swatch(p: &egui::Painter, rect: egui::Rect, colour: [u8; 3], clear: bool) {
    // Swatches never show the background picture (docs/design.md); only the swatch is backed, not the panel.
    if let Some(fill) = crate::wallpaper::solid_fill(crate::wallpaper::Solid::Swatches) {
        p.rect_filled(rect, SWATCH_ROUND, fill);
    }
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

/// The wheel's side: the whole width, smaller only when the dock is too short to show the rows under it.
pub(super) fn wheel_size(width: f32, height: f32) -> f32 {
    (height - BELOW_WHEEL).min(width).max(WHEEL_MIN).min(width)
}

/// The palette swatches' size so whole swatches fill `width` in each row, near PALETTE_SWATCH.
pub(super) fn palette_swatch_size(width: f32) -> f32 {
    let cols = ((width + PALETTE_GAP) / (PALETTE_SWATCH + PALETTE_GAP)).floor().max(1.0);
    // Floored, so rounding never pushes the last swatch of a row onto the next.
    ((width - PALETTE_GAP * (cols - 1.0)) / cols).floor().max(1.0)
}

/// A section header across the whole dock, edge to edge (Palette, Sliders): the header shade, `add` laid out from the
/// left with the panel inset. Returns the header's response, which `sense` decides.
pub(super) fn band(ui: &mut egui::Ui, sense: egui::Sense, add: impl FnOnce(&mut egui::Ui)) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), size::ROW), sense);
    let fill = if resp.hovered() && sense.senses_click() { crate::theme::HOVER } else { crate::theme::PANEL_HEADER };
    ui.painter().rect_filled(rect, 0.0, crate::theme::chrome(fill));
    let inner = rect.shrink2(egui::vec2(size::INSET, 0.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::left_to_right(egui::Align::Center)));
    add(&mut child);
    resp
}

/// The content under a section header, inset like the other docks' bodies.
fn inset<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::NONE.inner_margin(egui::Margin::same(size::INSET as i8)).show(ui, add).inner
}

impl Paint {
    /// The Colour dock: the wheel across the whole width, the colour row under it, then the Palette section and the
    /// folded Sliders section (the dock cleanup's colour_dock.png mockup). Nothing sits beside the wheel.
    pub(super) fn colour_dock(&mut self, ui: &mut egui::Ui, doc: &Doc) {
        let room = ui.available_height();
        egui::ScrollArea::vertical().id_salt("paint_colour_dock").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            inset(ui, |ui| self.colour_panel(ui, room - size::INSET * 2.0));
            self.palette_section(ui, Some(doc));
            let open_id = egui::Id::unique("paint_colour_sliders_open");
            let open = ui.data_mut(|d| *d.get_persisted_mut_or(open_id, false));
            let head = band(ui, egui::Sense::click(), |ui| {
                crate::theme::glyph(
                    ui.painter(),
                    if open { "down" } else { "right" },
                    ui.cursor().min + egui::vec2(size::ICON / 2.0, size::ROW / 2.0),
                    crate::theme::TEXT_SECONDARY,
                );
                ui.add_space(size::ICON + size::GAP_S);
                // Not selectable, so a click on the words reaches the header under them.
                let text = egui::RichText::new("Sliders").size(crate::theme::text::PANEL).color(crate::theme::TEXT_SECONDARY);
                ui.add(egui::Label::new(text).selectable(false));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let what = egui::RichText::new("HSV · RGB · Harmony").size(crate::theme::text::SMALL).color(crate::theme::TEXT_MUTED);
                    ui.add(egui::Label::new(what).selectable(false).truncate());
                });
            });
            let tip = if open { "Fold the sliders" } else { "Show the HSV and RGB sliders and the harmony colours" };
            if head.on_hover_text(tip).clicked() {
                ui.data_mut(|d| d.insert_persisted(open_id, !open));
            }
            if open {
                inset(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = size::GAP_S;
                    self.colour_details(ui);
                });
            }
        });
    }

    /// The wheel across the width (no taller than `room` leaves for the rows under it) and, under it, the brush and
    /// second colours, the hex, the wheel shape and transparent. Also the tool column's colour popover.
    pub(super) fn colour_panel(&mut self, ui: &mut egui::Ui, room: f32) {
        let n = 1;
        let cur = self.c1;
        // The colour changed elsewhere (picker, palette, popover): follow it, keeping the hue when it is a grey.
        if colour_wheel::rgb_from_hsv(self.wheel_hsv) != cur {
            let hsv = colour_wheel::hsv_from_rgb(cur);
            self.wheel_hsv = if hsv[1] == 0.0 || hsv[2] == 0.0 { [self.wheel_hsv[0], hsv[1], hsv[2]] } else { hsv };
        }
        let side = wheel_size(ui.available_width(), room);
        ui.vertical_centered(|ui| {
            if colour_wheel::wheel(ui, &mut self.wheel_hsv, self.wheel, side) {
                self.set_color(n, colour_wheel::rgb_from_hsv(self.wheel_hsv));
            }
        });
        ui.add_space(size::GAP_M);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = size::GAP_S;
            for (second, c, name) in [(false, self.c1, "Brush colour (left mouse): the wheel edits it"), (true, self.c2, SECOND_COLOUR_TIP)]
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
            // The hex takes what the two buttons at the right leave.
            let hex_w = (ui.available_width() - (SWATCH + size::GAP_S) * 2.0).max(SWATCH);
            let hex = &mut self.hex1;
            let r = ui
                .add_sized(
                    egui::vec2(hex_w, SWATCH),
                    egui::TextEdit::singleline(hex)
                        .font(egui::FontId::monospace(crate::theme::text::PANEL))
                        .align(egui::Align2::LEFT_CENTER)
                        .hint_text("#ff7a2e"),
                )
                .on_hover_text("The colour as hex");
            if r.lost_focus() {
                let h = hex.clone();
                self.set_color(n, ops::hex2rgb(&h).unwrap_or(cur));
            }
            self.wheel_shape(ui);
            self.clear_button(ui);
        });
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

    /// The colour wheel's inner shape (QA-0125): one button showing the shape in use; a click switches to the other.
    pub(super) fn wheel_shape(&mut self, ui: &mut egui::Ui) {
        let (rect, r) = ui.allocate_exact_size(egui::vec2(SWATCH, SWATCH), egui::Sense::click());
        let p = ui.painter();
        p.rect_filled(rect, size::GAP_S, if r.hovered() { crate::theme::HOVER } else { crate::theme::CONTROL });
        let mark = egui::Stroke::new(1.5, crate::theme::TEXT_SECONDARY);
        let c = rect.center();
        let half = size::ICON / 2.0 - 2.0;
        match self.wheel {
            Shape::Square => {
                p.rect_stroke(egui::Rect::from_center_size(c, egui::Vec2::splat(half * 2.0)), 0.0, mark, egui::StrokeKind::Inside);
            }
            Shape::Triangle => {
                // Pointing right, as the wheel's triangle does (pure hue to the right).
                let pts = vec![c + egui::vec2(half, 0.0), c + egui::vec2(-half, -half), c + egui::vec2(-half, half)];
                p.add(egui::Shape::closed_line(pts, mark));
            }
        }
        let tip = match self.wheel {
            Shape::Square => "Wheel shape: square inside the hue ring. Click for a triangle",
            Shape::Triangle => "Wheel shape: triangle inside the hue ring. Click for a square",
        };
        if r.on_hover_text(tip).clicked() {
            self.wheel = if self.wheel == Shape::Square { Shape::Triangle } else { Shape::Square };
        }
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

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/colour_panel/tests.rs"]
mod tests;
